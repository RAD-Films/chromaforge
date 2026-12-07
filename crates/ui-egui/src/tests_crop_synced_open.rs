//! A crop made with Auto Sync on reaches every selected photo; opening the Crop tool on one of them
//! shows that crop from the first frame and nothing changes after (the user, 6 Dec: "cropping with
//! autosync, then landing on one of the cropped images and enabling crop again, start flicking
//! between crops 3-5 times"). The test follows what the photo holds and how the loupe lays the
//! picture out frame by frame.

use std::time::Duration;

use serde_json::json;

use crate::headless::Headless;
use crate::{LccApp, Services};

const T: Duration = Duration::from_secs(30);
const SETTLE: Duration = Duration::from_secs(120);

fn exec(h: &mut Headless, command: &str, params: serde_json::Value) {
    let r = h.request("engine.execute", json!({"command": command, "params": params}), T);
    assert_eq!(r["ok"], true, "{command}: {r}");
}

#[test]
fn opening_the_crop_tool_on_a_synced_photo_shows_its_crop_from_the_first_frame() {
    let app = LccApp::new(lcc_engine::Session::with_demo(), Services { png: None, ..Default::default() });
    let mut h = Headless::new(app, [1200.0, 800.0], 1.0);
    let r = h.request("ui.set", json!({"view": "detail"}), T);
    assert_eq!(r["ok"], true, "{r}");
    let ids: Vec<u64> = h.app.session.visible_cloned().iter().take(3).map(|p| p.0).collect();
    let (a, b) = (ids[0], ids[1]);
    exec(&mut h, "library.select", json!({"ids": ids, "active": a}));
    exec(&mut h, "develop.autoSync", json!({"on": true}));
    exec(&mut h, "panel.crop", json!({}));
    h.settle(SETTLE);
    exec(&mut h, "crop.set", json!({"rect": [0.1, 0.15, 0.85, 0.8]}));
    h.settle(SETTLE);
    // land on another of the synced photos, the tool closed and the selection kept
    exec(&mut h, "panel.edit", json!({}));
    exec(&mut h, "library.select", json!({"ids": ids, "active": b}));
    h.settle(SETTLE);
    let crop_of = |h: &Headless, id: u64| h.app.session.develop_of(lcc_catalog::PhotoId(id)).map(|d| d.crop).unwrap_or_default();
    let stored = crop_of(&h, b);
    assert_eq!(stored, crop_of(&h, a), "the sync gave photo b the crop of photo a");
    assert_ne!(stored, lcc_develop::Crop::default(), "and it is a real crop");
    // open the tool: from the first frame on, the crop is the stored one and never changes
    exec(&mut h, "panel.crop", json!({}));
    let mut seen = Vec::new();
    for frame in 0..60 {
        h.step();
        let crop = crop_of(&h, b);
        assert_eq!(crop, stored, "frame {frame}: the crop changed");
        seen.push(h.app.image_rect);
    }
    let first = seen.iter().flatten().next().copied().expect("the loupe laid the photo out");
    for (frame, r) in seen.iter().enumerate().skip(10) {
        let r = r.expect("laid out");
        let moved = (r.min - first.min).abs().max_elem().max((r.max - first.max).abs().max_elem());
        assert!(moved < 1.0, "frame {frame}: the crop view moved by {moved} points ({first:?} → {r:?})");
    }
    h.settle(SETTLE);
}

/// A photo of white posts on a dark wall, the camera rolled by `roll` degrees (Upright finds the roll).
fn posts(s: &mut lcc_engine::Session, id: lcc_catalog::PhotoId, roll: f64) {
    use lcc_engine::media::SourceLevel;
    let (sn, cs) = roll.to_radians().sin_cos();
    let img = std::sync::Arc::new(lcc_raster::Rgb32f::from_fn(600, 400, |x, y| {
        let (dx, dy) = (x as f64 - 300.0, y as f64 - 200.0);
        let on = (dx * cs + dy * sn + 1000.0).rem_euclid(110.0) < 22.0;
        if on { [0.9; 3] } else { [0.08; 3] }
    }));
    s.media.insert(id, SourceLevel::Thumb, img.clone());
    s.media.insert(id, SourceLevel::Preview, img);
}

/// Does photo `id`'s stored crop already fit its own Upright and lens (the box the tool draws is the
/// stored one)? The tool shows the crop shrunk into the warped photo's valid area.
fn shown_equals_stored(h: &Headless, id: u64) -> Result<(), String> {
    let p = h.app.session.catalog.photo(lcc_catalog::PhotoId(id)).ok_or("no photo")?;
    let d = (*p.develop).clone();
    let f = lcc_pipeline::geometry::Frame::with_lens(p.width as usize, p.height as usize, &d, false, p.embedded_lens.as_deref());
    let (shown, stored) = (f.constrained_crop(d.crop.geometry, d.geometry.constrain_crop).rect, d.crop.geometry.rect);
    let off = [shown.x0 - stored.x0, shown.y0 - stored.y0, shown.x1 - stored.x1, shown.y1 - stored.y1];
    if off.iter().all(|d| d.abs() < 1e-6) { Ok(()) } else { Err(format!("the tool would draw {shown:?}, the photo holds {stored:?}")) }
}

/// Upright and a crop synced to several photos: each photo holds a crop that fits its own Upright, so
/// the box the Crop tool draws on one of them is the one it holds, from the first frame, and no
/// photo's Upright arriving later changes what the tool shows.
#[test]
fn opening_the_crop_tool_after_a_synced_upright_and_crop_shows_the_photos_own_crop() {
    let mut s = lcc_engine::Session::with_demo();
    let ids: Vec<lcc_catalog::PhotoId> = s.visible_cloned().into_iter().take(3).collect();
    for (id, roll) in ids.iter().zip([2.0, -3.0, 1.0]) {
        posts(&mut s, *id, roll);
    }
    let app = LccApp::new(s, Services { png: None, ..Default::default() });
    let mut h = Headless::new(app, [1200.0, 800.0], 1.0);
    let r = h.request("ui.set", json!({"view": "detail"}), T);
    assert_eq!(r["ok"], true, "{r}");
    let raw: Vec<u64> = ids.iter().map(|p| p.0).collect();
    let (a, b) = (raw[0], raw[1]);
    exec(&mut h, "library.select", json!({"ids": raw, "active": a}));
    exec(&mut h, "develop.autoSync", json!({"on": true}));
    exec(&mut h, "develop.merge", json!({"settings": {"geometry": {"constrain_crop": true}}, "label": "Constrain Crop"}));
    exec(&mut h, "geometry.upright", json!({"mode": "vertical"}));
    let landed =
        |h: &Headless| raw.iter().all(|i| h.app.session.develop_of(lcc_catalog::PhotoId(*i)).is_some_and(|d| d.geometry.upright_transform.is_some()));
    assert!(h.step_until(SETTLE, landed), "Upright reached every photo");
    h.settle(SETTLE);
    exec(&mut h, "panel.crop", json!({}));
    h.settle(SETTLE);
    exec(&mut h, "crop.set", json!({"rect": [0.1, 0.15, 0.85, 0.8]}));
    h.settle(SETTLE);
    exec(&mut h, "panel.edit", json!({}));
    exec(&mut h, "library.select", json!({"ids": raw, "active": b}));
    h.settle(SETTLE);
    for &i in &raw {
        if let Err(e) = shown_equals_stored(&h, i) {
            panic!("photo {i} before the tool opens: {e}");
        }
    }
    let before = h.app.session.develop_of(lcc_catalog::PhotoId(b)).map(|d| (d.crop, d.geometry.upright_transform));
    exec(&mut h, "panel.crop", json!({}));
    for frame in 0..60 {
        h.step();
        let now = h.app.session.develop_of(lcc_catalog::PhotoId(b)).map(|d| (d.crop, d.geometry.upright_transform));
        assert_eq!(now, before, "frame {frame}: the photo's crop or Upright changed under the open tool");
        if let Err(e) = shown_equals_stored(&h, b) {
            panic!("frame {frame}: {e}");
        }
    }
    h.settle(SETTLE);
}
