//! The filmstrip never shows an empty cell while the photos are stepped through (FILM-NO-DOTS): a cell with no
//! thumbnail yet shows the photo's tiny copy at once, and a cell in view asks for its thumbnail before the loupe's
//! look-ahead does. Both strips: the new look's (Compact) and the Classic one.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use lcc_catalog::PhotoId;
use serde_json::json;

use crate::headless::Headless;
use crate::panels::grid::FILM_ON_SCREEN;
use crate::render::Slot;
use crate::state::ViewMode;
use crate::{LccApp, Services};

const T: Duration = Duration::from_secs(60);

/// A strip of 300 photos whose thumbnails render from a loader (no files), the loupe on photo 150, the strip's
/// thumbnails all shown once (so every photo has a tiny copy).
fn strip(compact: bool) -> Headless {
    let mut s = crate::tests_grid::library_of(300);
    s.media.file_loader = Some(Arc::new(|_, _, _| {
        let mut img = lcc_raster::Rgb32f::new(300, 200);
        img.data.fill([0.18, 0.18, 0.18]);
        Ok((img, Default::default()))
    }));
    let app = LccApp::new(s, Services { png: None, ..Default::default() });
    let mut h = Headless::new(app, [1600.0, 900.0], 1.0);
    let r = h.request("engine.execute", json!({"command": "view.compactLayout", "params": {"on": compact}}), T);
    assert_eq!(r["ok"], true, "{r}");
    h.app.ui.view = ViewMode::Detail;
    h.app.ui.filmstrip = true;
    h.settle(T);
    let mid = h.app.session.visible_cloned()[150];
    let r = h.request("engine.execute", json!({"command": "library.select", "params": {"ids": [mid.0]}}), T);
    assert_eq!(r["ok"], true, "{r}");
    h.settle(T);
    h
}

/// The photos whose strip cell was drawn in the last frame: (id, rect).
fn cells(h: &Headless) -> Vec<(PhotoId, egui::Rect)> {
    h.app.widgets.iter().filter_map(|(w, r)| w.strip_prefix("film:").and_then(|n| n.parse::<u64>().ok()).map(|n| (PhotoId(n), *r))).collect()
}

fn strip_rect(h: &Headless) -> egui::Rect {
    h.app.widgets.iter().find(|(w, _)| w == "filmstrip").map(|(_, r)| *r).expect("the strip is drawn")
}

/// Every thumbnail texture let go (the tiny copies stay), then one frame.
fn forget_and_step(h: &mut Headless) {
    h.app.renderer.evict_thumbs(&HashSet::new(), 0);
    h.step();
}

fn loading_cues(h: &Headless) -> Vec<String> {
    h.app.widgets.iter().filter(|(w, _)| w.starts_with("film:badge:loading")).map(|(w, _)| w.clone()).collect()
}

fn a_cell_with_a_tiny_copy_and_no_thumbnail_draws_the_tiny_copy(compact: bool) {
    let mut h = strip(compact);
    assert!(h.app.renderer.tiny.len() > 5, "the strip kept tiny copies: {}", h.app.renderer.tiny.len());
    forget_and_step(&mut h);
    let view = strip_rect(&h);
    let seen: Vec<_> = cells(&h).into_iter().filter(|(_, r)| r.intersects(view)).collect();
    assert!(seen.len() >= 5, "cells in view: {}", seen.len());
    let bare = seen.iter().filter(|(id, _)| h.app.renderer.thumb(*id).is_none()).count();
    assert!(bare >= 5, "the thumbnails are not back yet in this frame ({bare} cells without one)");
    assert!(seen.iter().all(|(id, _)| h.app.renderer.thumb_or_tiny(*id).is_some()), "every cell in view has a picture");
    assert_eq!(loading_cues(&h), Vec::<String>::new(), "no cell shows loading dots");
}

#[test]
fn compact_strip_draws_the_tiny_copy_of_a_cell_with_no_thumbnail() {
    a_cell_with_a_tiny_copy_and_no_thumbnail_draws_the_tiny_copy(true);
}

#[test]
fn classic_strip_draws_the_tiny_copy_of_a_cell_with_no_thumbnail() {
    a_cell_with_a_tiny_copy_and_no_thumbnail_draws_the_tiny_copy(false);
}

/// The priority a cell's thumbnail request went in at (its stand-in's is one above).
fn asked_at(h: &Headless, id: PhotoId) -> Option<u32> {
    h.app.renderer.pending_priority(Slot::Thumb(id)).or_else(|| h.app.renderer.pending_priority(Slot::ThumbQuick(id)).map(|p| p.saturating_sub(1)))
}

fn cells_in_view_ask_first(compact: bool) {
    let mut h = strip(compact);
    forget_and_step(&mut h);
    let view = strip_rect(&h);
    // (a cell at the strip's edge is neither: the test looks at whole cells in view and cells wholly off it)
    let drawn = cells(&h);
    let inside: Vec<_> = drawn.iter().filter(|(_, r)| view.contains_rect(*r)).copied().collect();
    let ahead: Vec<_> = drawn.iter().filter(|(_, r)| !r.intersects(view)).copied().collect();
    assert!(inside.len() >= 5 && !ahead.is_empty(), "cells in view {} and drawn ahead {}", inside.len(), ahead.len());
    let asked: Vec<_> = inside.iter().filter_map(|(id, _)| asked_at(&h, *id)).collect();
    assert!(asked.len() >= 5, "the cells in view asked for thumbnails: {asked:?}");
    assert!(asked.iter().all(|p| *p == FILM_ON_SCREEN), "cells in view ask at {FILM_ON_SCREEN}: {asked:?}");
    let ahead_asked: Vec<_> = ahead.iter().filter_map(|(id, _)| asked_at(&h, *id)).collect();
    assert!(!ahead_asked.is_empty(), "the cells drawn ahead asked too");
    assert!(ahead_asked.iter().all(|p| *p == 8), "cells drawn ahead ask at 8: {ahead_asked:?}");
}

#[test]
fn compact_strip_cells_in_view_ask_for_their_thumbnails_before_the_look_ahead() {
    cells_in_view_ask_first(true);
}

#[test]
fn classic_strip_cells_in_view_ask_for_their_thumbnails_before_the_look_ahead() {
    cells_in_view_ask_first(false);
}

/// Every ordinary worker busy (raw decodes for the loupe's look-ahead hold them for seconds): a cell whose thumbnail
/// is stored still gets it, from a worker of the fast lane.
fn a_stored_strip_thumbnail_runs_while_every_worker_decodes_in(compact: bool) {
    let mut h = strip(compact);
    h.app.renderer = crate::render::Renderer::with_worker_threads(2);
    h.settle(T);
    let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
    h.app.renderer.hold_ordinary_workers(2, release.clone());
    std::thread::sleep(Duration::from_millis(100));
    forget_and_step(&mut h);
    let view = strip_rect(&h);
    let inside: Vec<_> = cells(&h).into_iter().filter(|(_, r)| view.contains_rect(*r)).map(|(id, _)| id).collect();
    assert!(inside.len() >= 5, "cells in view: {}", inside.len());
    let t0 = std::time::Instant::now();
    let mut back = false;
    while t0.elapsed() < Duration::from_secs(2) && !back {
        h.step();
        std::thread::sleep(Duration::from_millis(5));
        back = inside.iter().all(|id| h.app.renderer.thumb(*id).is_some() && !h.app.renderer.is_pending(Slot::Thumb(*id)));
    }
    let missing: Vec<_> = inside.iter().filter(|id| h.app.renderer.thumb(**id).is_none() || h.app.renderer.is_pending(Slot::Thumb(**id))).collect();
    release.store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(back, "stored thumbnails arrive while the ordinary workers are held; still waiting: {missing:?}");
}

#[test]
fn a_stored_strip_thumbnail_runs_while_every_worker_decodes() {
    a_stored_strip_thumbnail_runs_while_every_worker_decodes_in(true);
}
