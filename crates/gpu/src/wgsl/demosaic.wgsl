// Adaptive Homogeneity-Directed demosaicing on a Bayer mosaic: the twin of `lcc_raw::demosaic::ahd` (the CPU path is
// the reference, `demosaic.rs` is the host side). One band of output rows at a time, in six kernels:
//   row_flags  clipped samples within 3 and 6 px along a row
//   col_flags  ... and along a column: which pixels are near a clipped sample (bit 0: 3 px, bit 1: 6 px)
//   greens     the two directional greens
//   cand       the two candidate pictures (colour differences) and their Lab
//   hom        homogeneity of each candidate around each pixel
//   pick       the more homogeneous candidate, or a blend of the two
// Every stage is computed over the band plus the rows and columns the next stage reads (virtual positions past the
// picture's edge are the mirror image, as in the CPU tiles), so the result of a pixel does not depend on the band.
// Buffers are indexed with `SW` = w + 6 columns (3 virtual columns each side).

struct P {
    w: u32,
    h: u32,
    y0: u32,
    rows: u32,
    cfa: vec4<u32>,
    blend: u32,
    clip_aware: u32,
    pad0: u32,
    pad1: u32,
}

@group(0) @binding(0) var<uniform> p: P;
@group(0) @binding(1) var<storage, read_write> mos: array<f32>;
@group(0) @binding(2) var<storage, read_write> rowf: array<u32>;
@group(0) @binding(3) var<storage, read_write> flags: array<u32>;
@group(0) @binding(4) var<storage, read_write> gr: array<f32>;
@group(0) @binding(5) var<storage, read_write> cand: array<f32>;
@group(0) @binding(6) var<storage, read_write> hom: array<u32>;
@group(0) @binding(7) var<storage, read_write> outp: array<f32>;

const CLIP: f32 = 0.99;
const BLEND: f32 = 12.0;
const GUIDE_DARK0: f32 = 0.03;
const GUIDE_DARK1: f32 = 0.12;
const GUIDE_BRIGHT0: f32 = 0.7;
const GUIDE_BRIGHT1: f32 = 0.95;
const RATIO_FLOOR: f32 = 1e-3;
const BIG: f32 = 3.0e38;

fn refl(i: i32, n: i32) -> i32 {
    if (i >= 0 && i < n) {
        return i;
    }
    if (n == 1) {
        return 0;
    }
    let period = 2 * (n - 1);
    var k = i % period;
    if (k < 0) {
        k = k + period;
    }
    if (k >= n) {
        k = period - k;
    }
    return k;
}

fn mosv(x: i32, y: i32) -> f32 {
    let rx = refl(x, i32(p.w));
    let ry = refl(y, i32(p.h));
    return mos[u32(ry) * p.w + u32(rx)];
}

fn colr(x: i32, y: i32) -> u32 {
    let rx = u32(refl(x, i32(p.w)));
    let ry = u32(refl(y, i32(p.h)));
    return p.cfa[(ry & 1u) * 2u + (rx & 1u)];
}

fn sw() -> u32 {
    return p.w + 6u;
}

// band-relative index of virtual position (x, y) in a buffer whose first row is `base`
fn ix(x: i32, y: i32, base: i32) -> u32 {
    return u32(y - base) * sw() + u32(x + 3);
}

fn clamp_between(v: f32, a: f32, b: f32) -> f32 {
    let lo = min(a, b);
    let hi = max(a, b);
    if (lo <= hi) {
        return clamp(v, lo, hi);
    }
    return v;
}

fn smooth01(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

fn cube_root(t: f32) -> f32 {
    let bias: u32 = 0x3f800000u / 3u * 2u;
    var y = bitcast<f32>(bitcast<u32>(t) / 3u + bias);
    for (var i = 0; i < 2; i = i + 1) {
        let y3 = y * y * y;
        y = y * ((y3 + 2.0 * t) / (2.0 * y3 + t));
    }
    return y;
}

fn lab_f(t: f32) -> f32 {
    let root = cube_root(clamp(t, 0.008856, 1.0e30));
    if (t > 0.008856) {
        return root;
    }
    return 7.787 * t + 16.0 / 116.0;
}

fn lab(c: vec3<f32>) -> vec3<f32> {
    let x = (0.4124 * c.x + 0.3576 * c.y + 0.1805 * c.z) / 0.95047;
    let y = 0.2126 * c.x + 0.7152 * c.y + 0.0722 * c.z;
    let z = (0.0193 * c.x + 0.1192 * c.y + 0.9505 * c.z) / 1.08883;
    let fx = lab_f(x);
    let fy = lab_f(y);
    let fz = lab_f(z);
    return vec3<f32>(116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz));
}

// ---------------------------------------------------------------------------------------------------------------------

// rows y0-8 .. y0+rows+8, columns -2 .. w+2
@compute @workgroup_size(16, 16)
fn row_flags(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = i32(gid.x) - 3;
    if (x < -2 || x >= i32(p.w) + 2 || gid.y >= p.rows + 16u) {
        return;
    }
    let y = i32(p.y0) - 8 + i32(gid.y);
    let ry = refl(y, i32(p.h));
    var bits = 0u;
    for (var d = -6; d <= 6; d = d + 1) {
        let rx = refl(x + d, i32(p.w));
        if (mos[u32(ry) * p.w + u32(rx)] >= CLIP) {
            bits = bits | 2u;
            if (d >= -3 && d <= 3) {
                bits = bits | 1u;
            }
        }
    }
    rowf[ix(x, y, i32(p.y0) - 8)] = bits;
}

// rows y0-2 .. y0+rows+2, columns -2 .. w+2
@compute @workgroup_size(16, 16)
fn col_flags(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = i32(gid.x) - 3;
    if (x < -2 || x >= i32(p.w) + 2 || gid.y >= p.rows + 4u) {
        return;
    }
    let y = i32(p.y0) - 2 + i32(gid.y);
    var bits = 0u;
    for (var d = -6; d <= 6; d = d + 1) {
        let r = rowf[ix(x, y + d, i32(p.y0) - 8)];
        bits = bits | (r & 2u);
        if (d >= -3 && d <= 3) {
            bits = bits | (r & 1u);
        }
    }
    flags[ix(x, y, i32(p.y0) - 2)] = bits;
}

// the directional greens: rows y0-3 .. y0+rows+3, columns -3 .. w+3
@compute @workgroup_size(16, 16)
fn greens(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = i32(gid.x) - 3;
    if (x >= i32(p.w) + 3 || gid.y >= p.rows + 6u) {
        return;
    }
    let y = i32(p.y0) - 3 + i32(gid.y);
    let c = mosv(x, y);
    let i = ix(x, y, i32(p.y0) - 3) * 2u;
    if (colr(x, y) == 1u) {
        gr[i] = c;
        gr[i + 1u] = c;
        return;
    }
    let l = mosv(x - 1, y);
    let r = mosv(x + 1, y);
    let eh = (l + r) * 0.5 + (2.0 * c - mosv(x - 2, y) - mosv(x + 2, y)) * 0.25;
    gr[i] = clamp_between(eh, l, r);
    let u = mosv(x, y - 1);
    let d = mosv(x, y + 1);
    let ev = (u + d) * 0.5 + (2.0 * c - mosv(x, y - 2) - mosv(x, y + 2)) * 0.25;
    gr[i + 1u] = clamp_between(ev, u, d);
}

fn green_at(x: i32, y: i32, k: u32) -> f32 {
    return gr[ix(x, y, i32(p.y0) - 3) * 2u + k];
}

// sample minus green at a position, for candidate k
fn dif(x: i32, y: i32, k: u32) -> f32 {
    return mosv(x, y) - green_at(x, y, k);
}

fn set_ch(q: ptr<function, array<f32, 3>>, c: u32, v: f32) {
    if (c == 0u) {
        (*q)[0] = v;
    } else if (c == 1u) {
        (*q)[1] = v;
    } else {
        (*q)[2] = v;
    }
}

// one of by_ratio's `follow`s: colour `c` of `q` from the ratio of the samples at `sites` to the candidate's green there
fn follow(q: ptr<function, array<f32, 3>>, c: u32, green: f32, k: u32, sx: array<i32, 4>, sy: array<i32, 4>, n: u32) {
    var xs = sx;
    var ys = sy;
    var own_sum = 0.0;
    var green_sum = 0.0;
    for (var j = 0u; j < n; j = j + 1u) {
        own_sum = own_sum + mosv(xs[j], ys[j]);
        green_sum = green_sum + green_at(xs[j], ys[j], k);
    }
    let v = green * (own_sum + RATIO_FLOOR) / (max(green_sum, 0.0) + RATIO_FLOOR);
    let t = smooth01(GUIDE_DARK0, GUIDE_DARK1, green_sum / f32(max(n, 1u))) * (1.0 - smooth01(GUIDE_BRIGHT0, GUIDE_BRIGHT1, green));
    var cur = 0.0;
    if (c == 0u) {
        cur = (*q)[0];
    } else if (c == 1u) {
        cur = (*q)[1];
    } else {
        cur = (*q)[2];
    }
    // (a ratio that is not finite is left out: a finite one never exceeds this bound)
    if (abs(v) < BIG) {
        set_ch(q, c, cur + (v - cur) * t);
    }
}

// the candidates: rows y0-2 .. y0+rows+2, columns -2 .. w+2; per pixel and candidate: rgb, then Lab
@compute @workgroup_size(16, 16)
fn cands(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = i32(gid.x) - 3;
    if (x < -2 || x >= i32(p.w) + 2 || gid.y >= p.rows + 4u) {
        return;
    }
    let y = i32(p.y0) - 2 + i32(gid.y);
    let own = colr(x, y);
    let near_bits = flags[ix(x, y, i32(p.y0) - 2)];
    for (var k = 0u; k < 2u; k = k + 1u) {
        let green = green_at(x, y, k);
        var q = array<f32, 3>(0.0, green, 0.0);
        if (own == 1u) {
            set_ch(&q, colr(x + 1, y), green + (dif(x - 1, y, k) + dif(x + 1, y, k)) * 0.5);
            set_ch(&q, colr(x, y + 1), green + (dif(x, y - 1, k) + dif(x, y + 1, k)) * 0.5);
        } else {
            set_ch(&q, own, mosv(x, y));
            set_ch(&q, 2u - own, green + (dif(x - 1, y - 1, k) + dif(x + 1, y - 1, k) + dif(x - 1, y + 1, k) + dif(x + 1, y + 1, k)) * 0.25);
        }
        if (p.clip_aware != 0u && (near_bits & 2u) != 0u) {
            // red and blue follow green's shape near a clipped sample
            if (own == 1u) {
                follow(&q, colr(x + 1, y), green, k, array<i32, 4>(x - 1, x + 1, 0, 0), array<i32, 4>(y, y, 0, 0), 2u);
                follow(&q, colr(x, y + 1), green, k, array<i32, 4>(x, x, 0, 0), array<i32, 4>(y - 1, y + 1, 0, 0), 2u);
            } else {
                follow(&q, 2u - own, green, k, array<i32, 4>(x - 1, x + 1, x - 1, x + 1), array<i32, 4>(y - 1, y - 1, y + 1, y + 1), 4u);
            }
        }
        if (p.clip_aware != 0u && (near_bits & 1u) != 0u) {
            // every interpolated channel stays within the range of its colour's samples around the pixel
            for (var c = 0u; c < 3u; c = c + 1u) {
                if (c == own) {
                    continue;
                }
                var lo = BIG;
                var hi = -BIG;
                for (var dy = -1; dy <= 1; dy = dy + 1) {
                    for (var dx = -1; dx <= 1; dx = dx + 1) {
                        if (dx == 0 && dy == 0) {
                            continue;
                        }
                        if (colr(x + dx, y + dy) == c) {
                            let v = mosv(x + dx, y + dy);
                            lo = min(lo, v);
                            hi = max(hi, v);
                        }
                    }
                }
                var cur = 0.0;
                if (c == 0u) {
                    cur = q[0];
                } else if (c == 1u) {
                    cur = q[1];
                } else {
                    cur = q[2];
                }
                set_ch(&q, c, clamp_between(cur, lo, hi));
            }
        }
        let rgb = vec3<f32>(q[0], q[1], q[2]);
        let l = lab(rgb);
        let o = (ix(x, y, i32(p.y0) - 2) * 2u + k) * 6u;
        cand[o] = rgb.x;
        cand[o + 1u] = rgb.y;
        cand[o + 2u] = rgb.z;
        cand[o + 3u] = l.x;
        cand[o + 4u] = l.y;
        cand[o + 5u] = l.z;
    }
}

fn lab_of(x: i32, y: i32, k: u32) -> vec3<f32> {
    let o = (ix(x, y, i32(p.y0) - 2) * 2u + k) * 6u;
    return vec3<f32>(cand[o + 3u], cand[o + 4u], cand[o + 5u]);
}

fn dl(a: vec3<f32>, b: vec3<f32>) -> f32 {
    return abs(a.x - b.x);
}

fn dc(a: vec3<f32>, b: vec3<f32>) -> f32 {
    let u = a.y - b.y;
    let v = a.z - b.z;
    return u * u + v * v;
}

// homogeneity: rows y0-1 .. y0+rows+1, columns -1 .. w+1; the horizontal candidate's count in bits 0..7, the vertical's in 8..15
@compute @workgroup_size(16, 16)
fn homog(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = i32(gid.x) - 3;
    if (x < -1 || x >= i32(p.w) + 1 || gid.y >= p.rows + 2u) {
        return;
    }
    let y = i32(p.y0) - 1 + i32(gid.y);
    let a = lab_of(x, y, 0u);
    let b = lab_of(x, y, 1u);
    let dlh = vec4<f32>(dl(a, lab_of(x - 1, y, 0u)), dl(a, lab_of(x + 1, y, 0u)), dl(a, lab_of(x, y - 1, 0u)), dl(a, lab_of(x, y + 1, 0u)));
    let dch = vec4<f32>(dc(a, lab_of(x - 1, y, 0u)), dc(a, lab_of(x + 1, y, 0u)), dc(a, lab_of(x, y - 1, 0u)), dc(a, lab_of(x, y + 1, 0u)));
    let dlv = vec4<f32>(dl(b, lab_of(x - 1, y, 1u)), dl(b, lab_of(x + 1, y, 1u)), dl(b, lab_of(x, y - 1, 1u)), dl(b, lab_of(x, y + 1, 1u)));
    let dcv = vec4<f32>(dc(b, lab_of(x - 1, y, 1u)), dc(b, lab_of(x + 1, y, 1u)), dc(b, lab_of(x, y - 1, 1u)), dc(b, lab_of(x, y + 1, 1u)));
    let eps_l = min(max(dlh.x, dlh.y), max(dlv.z, dlv.w));
    let eps_c = min(max(dch.x, dch.y), max(dcv.z, dcv.w));
    var nh = 0u;
    var nv = 0u;
    for (var j = 0; j < 4; j = j + 1) {
        if (dlh[j] <= eps_l && dch[j] <= eps_c) {
            nh = nh + 1u;
        }
        if (dlv[j] <= eps_l && dcv[j] <= eps_c) {
            nv = nv + 1u;
        }
    }
    hom[ix(x, y, i32(p.y0) - 1)] = nh | (nv << 8u);
}

fn cand_rgb(x: i32, y: i32, k: u32) -> vec3<f32> {
    let o = (ix(x, y, i32(p.y0) - 2) * 2u + k) * 6u;
    return vec3<f32>(cand[o], cand[o + 1u], cand[o + 2u]);
}

@compute @workgroup_size(16, 16)
fn pick(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = i32(gid.x) - 3;
    if (x < 0 || x >= i32(p.w) || gid.y >= p.rows) {
        return;
    }
    let y = i32(p.y0) + i32(gid.y);
    var sh = 0u;
    var sv = 0u;
    for (var dy = -1; dy <= 1; dy = dy + 1) {
        for (var dx = -1; dx <= 1; dx = dx + 1) {
            let v = hom[ix(x + dx, y + dy, i32(p.y0) - 1)];
            sh = sh + (v & 255u);
            sv = sv + (v >> 8u);
        }
    }
    let rh = cand_rgb(x, y, 0u);
    let rv = cand_rgb(x, y, 1u);
    var res: vec3<f32>;
    if (p.blend == 0u) {
        if (sh > sv) {
            res = rh;
        } else if (sv > sh) {
            res = rv;
        } else {
            res = (rh + rv) * 0.5;
        }
    } else {
        let wh = clamp(0.5 + (f32(sh) - f32(sv)) / (2.0 * BLEND), 0.0, 1.0);
        if (wh >= 1.0) {
            res = rh;
        } else if (wh <= 0.0) {
            res = rv;
        } else {
            res = vec3<f32>(rh.x * wh + rv.x * (1.0 - wh), rh.y * wh + rv.y * (1.0 - wh), rh.z * wh + rv.z * (1.0 - wh));
        }
    }
    let oi = (gid.y * p.w + u32(x)) * 3u;
    outp[oi] = res.x;
    outp[oi + 1u] = res.y;
    outp[oi + 2u] = res.z;
}
