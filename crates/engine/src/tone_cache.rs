//! The camera-tone fit kept per photo.
//!
//! A raw whose camera profile has no tone curve of its own keeps the tone the photo has without the profile, fitted to
//! the camera's JPEG ([`crate::camera_preview::tone_without_profile`]): 5.5 core-seconds on a 45 MP raw. A preview, a
//! 1:1 view and an export of the same photo each fitted it again, to the same curve. The fit's inputs are all in the
//! key ([`key`]): what the file holds (its bytes), the mosaic as the fit reads it (after the pixel repair), the colour
//! tags, lens geometry, the photo's Profile option, the pooled camera profile, the fit generation and the fit code's
//! version. A change to any of them is another key, so the photo is fitted again.
//!
//! The curves are kept in memory for the session and, with a library open, one small file each in
//! `<library>/tone-fits/` (written to a `.part` file and renamed). A file that doesn't read back as a camera tone is
//! ignored (the photo is fitted, and the file is written again).
//!
//! `CHROMAFORGE_TONE_CACHE`: `off` fits every time, `verify` fits every time too and compares the result with what
//! was kept (a difference is logged and counted in [`stats`]; the fresh fit is used).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use lcc_develop::CameraColour;
use lcc_pipeline::tone::CameraTone;
use lcc_preview::{Hash128, Hasher128};
use lcc_raw::{ColorData, RawData, RawImage};
use rayon::prelude::*;

use crate::camera_preview::{FitGen, LensGeometry};

/// The fit code's version. Raise it with any change to what [`crate::camera_preview::tone_without_profile`] returns for
/// the same inputs (the fit itself, the proxies it reads, the curve smoothing): every kept curve is then fitted again.
const FIT_CODE: u32 = 1;
/// The folder in the library.
pub const DIR: &str = "tone-fits";
/// Most curves kept in memory (about 1 KB each); past it the memory copy starts again, the disk copy stays.
const MEMORY_MAX: usize = 20_000;
/// Samples hashed per task.
const CHUNK: usize = 1 << 20;

static MODE_OVERRIDE: AtomicU8 = AtomicU8::new(0);

/// How the cache is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    On,
    Off,
    Verify,
}

impl Mode {
    fn code(self) -> u8 {
        match self {
            Mode::On => 1,
            Mode::Off => 2,
            Mode::Verify => 3,
        }
    }
}

/// The mode: set by [`set_mode`] (tests), else `CHROMAFORGE_TONE_CACHE`, else on.
pub fn mode() -> Mode {
    match MODE_OVERRIDE.load(Ordering::Relaxed) {
        1 => return Mode::On,
        2 => return Mode::Off,
        3 => return Mode::Verify,
        _ => {}
    }
    static ENV: std::sync::OnceLock<Mode> = std::sync::OnceLock::new();
    *ENV.get_or_init(|| match lcc_brand::env("TONE_CACHE").as_deref().map(str::trim) {
        Some(s) if s.eq_ignore_ascii_case("off") || s == "0" => Mode::Off,
        Some(s) if s.eq_ignore_ascii_case("verify") => Mode::Verify,
        _ => Mode::On,
    })
}

/// Fix the mode (tests; `None` goes back to the environment's).
#[cfg(test)]
pub(crate) fn set_mode(mode: Option<Mode>) {
    MODE_OVERRIDE.store(mode.map_or(0, Mode::code), Ordering::Relaxed);
}

static MEMORY: Mutex<Option<HashMap<u128, Option<CameraTone>>>> = Mutex::new(None);
static DISK: Mutex<Option<PathBuf>> = Mutex::new(None);
static MEMORY_HITS: AtomicU64 = AtomicU64::new(0);
static DISK_HITS: AtomicU64 = AtomicU64::new(0);
static MISSES: AtomicU64 = AtomicU64::new(0);
static MISMATCHES: AtomicU64 = AtomicU64::new(0);

/// What the cache has done since the process started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub memory_hits: u64,
    pub disk_hits: u64,
    pub misses: u64,
    /// In [`Mode::Verify`]: kept curves that differed from a fresh fit (always 0 when the key is complete).
    pub mismatches: u64,
}

/// The counts so far.
pub fn stats() -> Stats {
    Stats {
        memory_hits: MEMORY_HITS.load(Ordering::Relaxed),
        disk_hits: DISK_HITS.load(Ordering::Relaxed),
        misses: MISSES.load(Ordering::Relaxed),
        mismatches: MISMATCHES.load(Ordering::Relaxed),
    }
}

/// Keep the curves with the library at `dir` (`None`: a library not on disk, memory only).
/// Not in the engine's unit tests, where libraries come and go side by side and the store is one for the process.
pub fn install(dir: Option<&Path>) {
    if cfg!(test) {
        return;
    }
    set_dir(dir);
}

fn set_dir(dir: Option<&Path>) {
    *DISK.lock().unwrap_or_else(PoisonError::into_inner) = dir.map(|d| d.join(DIR));
}

/// Hash `samples` as the same bytes whatever the threads do: fixed-size chunks, each hashed alone, then the hashes.
fn hash_chunks<T: Sync>(h: &mut Hasher128, samples: &[T], size_of_chunk: usize, bytes_of: impl Fn(&[T], &mut Vec<u8>) + Sync) {
    let parts: Vec<Hash128> = samples
        .par_chunks(size_of_chunk.max(1))
        .map(|chunk| {
            let mut buf = Vec::new();
            bytes_of(chunk, &mut buf);
            lcc_preview::hash_bytes(&buf)
        })
        .collect();
    h.u64(samples.len() as u64);
    for p in parts {
        h.update(&p.0.to_le_bytes());
    }
}

/// The key of a fit: everything [`crate::camera_preview::tone_without_profile`] reads. `raw` as the fit gets it (the
/// mosaic after the pixel repair, the profile's colour tags), `own` the colour tags the fit uses instead.
pub(crate) fn key(
    raw: &RawImage,
    own: &ColorData,
    bytes: &[u8],
    lens: Option<&LensGeometry>,
    embedded: Option<&lcc_develop::EmbeddedLens>,
    colour: CameraColour,
    fit: FitGen,
) -> Hash128 {
    let mut h = Hasher128::new();
    h.u64(u64::from(FIT_CODE))
        .u64(u64::from(crate::camera_preview::LOOK_VERSION))
        .u64(u64::from(crate::camera_preview::LOOK_VERSION_V8))
        .str(env!("CARGO_PKG_VERSION"))
        .str(&format!("{fit:?} {colour:?}"));
    // the file: the camera JPEG and the lens data are read from its bytes
    hash_chunks(&mut h, bytes, CHUNK, |c, out| out.extend_from_slice(c));
    // the mosaic the fit reads, as the repair left it
    match &raw.data {
        RawData::U16(v) => {
            h.str("u16");
            hash_chunks(&mut h, v, CHUNK / 2, |c, out| {
                out.reserve(c.len() * 2);
                for s in c {
                    out.extend_from_slice(&s.to_le_bytes());
                }
            });
        }
        RawData::F32(v) => {
            h.str("f32");
            hash_chunks(&mut h, v, CHUNK / 4, |c, out| {
                out.reserve(c.len() * 4);
                for s in c {
                    out.extend_from_slice(&s.to_bits().to_le_bytes());
                }
            });
        }
    }
    // everything else the fit reads from the raw (all of its fields but the samples and the colour tags)
    h.str(&format!(
        "{:?}|{}x{}|{}|{:?}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{}|{}|{:?}|{:?}|{:?}",
        raw.format,
        raw.width,
        raw.height,
        raw.cpp,
        raw.cfa,
        raw.bits,
        raw.black,
        raw.white,
        raw.active_area,
        raw.crop,
        raw.orientation,
        raw.wb_multipliers,
        raw.linearized,
        raw.pixel_aspect,
        raw.opcodes,
        raw.metadata,
        raw.lens_metadata,
    ));
    h.str(&format!("{:?}|{:?}", raw.color, own));
    h.str(&format!("{lens:?}|{embedded:?}"));
    // the camera profile pooled from many photos feeds the fit
    let pooled = raw.metadata.model.as_deref().and_then(crate::camera_profiles::get);
    h.str(&format!("{pooled:?}"));
    h.finish()
}

fn memory_get(key: Hash128) -> Option<Option<CameraTone>> {
    MEMORY.lock().unwrap_or_else(PoisonError::into_inner).as_ref().and_then(|m| m.get(&key.0).copied())
}

fn memory_put(key: Hash128, tone: Option<CameraTone>) {
    let mut guard = MEMORY.lock().unwrap_or_else(PoisonError::into_inner);
    let map = guard.get_or_insert_with(HashMap::new);
    if map.len() >= MEMORY_MAX {
        map.clear();
    }
    map.insert(key.0, tone);
}

fn file_of(dir: &Path, key: Hash128) -> PathBuf {
    dir.join(format!("{key}.json"))
}

fn disk_dir() -> Option<PathBuf> {
    DISK.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// The wire form of a fit: `tone` is `None` for a photo whose fit found none (kept too: finding none costs the same).
#[derive(serde::Serialize, serde::Deserialize)]
struct Entry {
    fit_code: u32,
    tone: Option<CameraTone>,
}

fn encode(tone: &Option<CameraTone>) -> Option<Vec<u8>> {
    serde_json::to_vec(&Entry { fit_code: FIT_CODE, tone: *tone }).ok()
}

fn decode(bytes: &[u8]) -> Option<Option<CameraTone>> {
    let e: Entry = serde_json::from_slice(bytes).ok()?;
    (e.fit_code == FIT_CODE).then_some(e.tone)
}

fn disk_get(key: Hash128) -> Option<Option<CameraTone>> {
    let dir = disk_dir()?;
    let bytes = std::fs::read(file_of(&dir, key)).ok()?;
    decode(&bytes)
}

fn disk_put(key: Hash128, tone: &Option<CameraTone>) {
    let Some(dir) = disk_dir() else { return };
    // a curve that doesn't read back exactly is not kept (a non-finite knot, say)
    let Some(bytes) = encode(tone) else { return };
    if decode(&bytes) != Some(*tone) {
        return;
    }
    let path = file_of(&dir, key);
    let tmp = path.with_extension("json.part");
    let written = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&tmp, bytes)).and_then(|()| std::fs::rename(&tmp, &path));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        log::info!("tone fits: could not keep {}: {e}", path.display());
    }
}

/// The kept fit for `key`: in memory, else in the library's folder (then kept in memory too). `Some(None)` is a kept
/// fit that found no tone. Always `None` when the cache is off.
pub(crate) fn get(key: Hash128) -> Option<Option<CameraTone>> {
    if mode() == Mode::Off {
        return None;
    }
    if let Some(hit) = memory_get(key) {
        MEMORY_HITS.fetch_add(1, Ordering::Relaxed);
        return Some(hit);
    }
    let hit = disk_get(key)?;
    DISK_HITS.fetch_add(1, Ordering::Relaxed);
    memory_put(key, hit);
    Some(hit)
}

/// Keep a fresh fit.
pub(crate) fn put(key: Hash128, tone: &Option<CameraTone>) {
    MISSES.fetch_add(1, Ordering::Relaxed);
    if mode() == Mode::Off {
        return;
    }
    memory_put(key, *tone);
    disk_put(key, tone);
}

/// In [`Mode::Verify`]: whether the kept curve is exactly the fresh one (counted and logged when it isn't).
pub(crate) fn verify(key: Hash128, kept: &Option<CameraTone>, fresh: &Option<CameraTone>) {
    if bits_of(kept) != bits_of(fresh) {
        MISMATCHES.fetch_add(1, Ordering::Relaxed);
        log::error!("tone fits: the kept fit {key} differs from a fresh one");
        eprintln!("[tone-cache] MISMATCH for {key}: kept {kept:?}, fresh {fresh:?}");
    }
}

/// A curve's knots and chroma as bit patterns, so a comparison is exact (and `NaN`-proof).
fn bits_of(tone: &Option<CameraTone>) -> Option<(Vec<u32>, Vec<u32>, bool)> {
    tone.as_ref().map(|t| {
        (
            t.knots().iter().flatten().map(|v| v.to_bits()).collect(),
            t.chroma().iter().map(|v| v.to_bits()).collect(),
            t.has_default_curve(),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tests share the process's cache and mode.
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn tone(seed: f32) -> CameraTone {
        let knots: [[f32; 2]; 32] = std::array::from_fn(|i| {
            let x = 0.001 * 1.4f32.powi(i as i32);
            [x, (0.5 * (i as f32 + 1.0) / 33.0 + seed * 0.001).min(0.99)]
        });
        CameraTone::new(knots).expect("a valid curve")
    }

    #[test]
    fn a_curve_reads_back_bit_for_bit() {
        let t = tone(0.37).under_default_curve();
        let bytes = encode(&Some(t)).expect("encodes");
        let back = decode(&bytes).expect("reads back").expect("a curve");
        assert_eq!(bits_of(&Some(back)), bits_of(&Some(t)));
        assert_eq!(decode(&encode(&None).expect("encodes")), Some(None), "a fit that found no tone is kept as that");
        assert!(decode(b"{}").is_none() && decode(b"garbage").is_none() && decode(b"").is_none());
        let other_code = format!(r#"{{"fit_code":{},"tone":null}}"#, FIT_CODE + 1);
        assert!(decode(other_code.as_bytes()).is_none(), "a curve of another fit code is ignored");
    }

    #[test]
    fn the_disk_copy_serves_a_fresh_process() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        set_mode(Some(Mode::On));
        let dir = std::env::temp_dir().join(format!("lcc-tone-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        set_dir(Some(&dir));
        let key = Hash128(0xfeed_0001_u128);
        assert!(get(key).is_none(), "nothing kept yet");
        let t = Some(tone(1.0));
        put(key, &t);
        // the memory copy goes (a new process), the file stays
        *MEMORY.lock().unwrap_or_else(PoisonError::into_inner) = None;
        let hit = get(key).expect("served from the library's folder");
        assert_eq!(bits_of(&hit), bits_of(&t));
        // a damaged file is a miss, never a wrong curve
        *MEMORY.lock().unwrap_or_else(PoisonError::into_inner) = None;
        std::fs::write(file_of(&dir.join(DIR), key), b"{\"fit_code\":1,\"tone\":{\"knots\":[]}}").expect("writes");
        let damaged = get(key);
        assert!(damaged.is_none(), "a damaged file gave {damaged:?}");
        set_dir(None);
        let _ = std::fs::remove_dir_all(&dir);
        set_mode(None);
    }

    #[test]
    fn off_keeps_nothing() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        set_mode(Some(Mode::Off));
        let key = Hash128(0xfeed_0002_u128);
        put(key, &Some(tone(2.0)));
        assert!(get(key).is_none());
        set_mode(None);
    }

    #[test]
    fn the_samples_hash_the_same_whatever_the_threads_do() {
        let samples: Vec<u16> = (0..3_000_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 12) as u16).collect();
        let hash = |s: &[u16]| {
            let mut h = Hasher128::new();
            hash_chunks(&mut h, s, CHUNK / 2, |c, out| {
                for v in c {
                    out.extend_from_slice(&v.to_le_bytes());
                }
            });
            h.finish()
        };
        let a = hash(&samples);
        let pool = rayon::ThreadPoolBuilder::new().num_threads(1).build().expect("a pool");
        assert_eq!(pool.install(|| hash(&samples)), a);
        let mut changed = samples.clone();
        changed[2_999_999] ^= 1;
        assert_ne!(hash(&changed), a, "one flipped bit in the last sample");
    }
}
