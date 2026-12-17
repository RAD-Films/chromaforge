//! The owner's rules, checked on what the panel really draws.

use egui::{Pos2, Rect, vec2};
use egui_kittest::Harness;
use ui_kit_mockups::develop::{self, Model};
use ui_kit_mockups::kit::{self, Log};
use ui_kit_mockups::style::{self, State, Style, Thumb};
use ui_kit_mockups::{film, full, handles, icons, parts, render};

fn styles() -> Vec<Style> {
    style::ALL.into_iter().chain([style::with_rows(style::B, 21.0)]).collect()
}

fn drawn(s: &Style) -> Log {
    let (mut model, mut log) = (Model::default(), Log::default());
    render::picture(s, develop::SIZE, 1.0, |ui| {
        log = Log::default();
        develop::show(ui, s, &mut model, develop::SHOWN, &mut log);
    });
    log
}

fn row(log: &Log, name: &str) -> (f32, Rect) {
    let r = log.rows.iter().find(|(n, _, _)| n == name).unwrap_or_else(|| panic!("no row {name}"));
    (r.1, r.2)
}

#[test]
fn text_keeps_clear_of_every_border_and_is_never_cut_off() {
    for s in &styles() {
        let log = drawn(s);
        assert!(log.inks.len() > 80);
        for ink in &log.inks {
            assert!(!ink.elided, "{}: {:?} is cut off", s.name, ink.text);
            assert!(ink.inside.expand(0.5).contains_rect(ink.rect), "{}: {ink:?}", s.name);
        }
    }
}

#[test]
fn every_row_shares_the_same_columns() {
    for s in &styles() {
        let log = drawn(s);
        let tracks: Vec<Rect> = log.rows.iter().map(|r| r.2).filter(|r| r.height() == s.grid.track_h).collect();
        assert_eq!(tracks.len(), 32, "{}", s.name);
        for t in &tracks {
            assert_eq!((t.left(), t.width()), (tracks[0].left(), tracks[0].width()), "{}", s.name);
        }
        // keys of one row are whole pixels wide, so no key is a pixel wider than its neighbour
        let g = s.grid;
        for (width, parts) in [(g.control_w, 2.0), (g.control_w, 4.0), (g.control_w - 2.0 * g.step, 3.0), (g.panel_w() - 2.0 * g.margin, 6.0)] {
            assert_eq!((width / parts).fract(), 0.0);
        }
        assert_eq!(g.panel_w(), develop::SIZE[0]);
    }
}

#[test]
fn rows_and_gaps_meet_the_measured_targets() {
    for s in &styles() {
        let log = drawn(s);
        let gap = |a: &str, b: &str| row(&log, b).0 - row(&log, a).0;
        assert_eq!(gap("Exposure", "Contrast"), s.grid.slider_row);
        assert!((30.0..=33.0).contains(&gap("Contrast", "Highlights")));
        assert!((48.0..=53.0).contains(&gap("Tint", "Exposure")));
        assert!((48.0..=53.0).contains(&gap("Blacks", "Texture")));
        assert_eq!(s.grid.header_h, 32.0);
        assert!(s.grid.track_w() / s.grid.panel_w() >= 0.58, "{}", s.name);
    }
    for s in &style::ALL {
        // with 20 px rows the Retouch header is still in view, as on the owner's screen
        let (y, _) = row(&drawn(s), "Retouch");
        assert!(y + s.grid.header_h / 2.0 <= develop::SIZE[1] - s.grid.footer_h);
    }
}

#[test]
fn corners_text_sizes_and_spacing_follow_the_rules() {
    for s in &styles() {
        let g = s.grid;
        assert!(g.radius <= 3);
        if let Thumb::Cap { w, h } = s.thumb {
            assert!(w < h && h < g.slider_row);
        }
        assert_eq!([s.text.body, s.text.list, s.text.title, s.text.window], [10.5, 12.0, 13.0, 15.0]);
        for gap in [g.margin, g.gutter, g.pad, g.divide, g.caption, g.caption_first, g.control_h, g.header_h, g.footer_h, g.histogram_h] {
            assert_eq!(gap % g.step, 0.0, "{gap} is off the spacing step");
        }
    }
}

#[test]
fn the_parts_sheet_cuts_off_only_the_long_folder_name() {
    let mut log = Log::default();
    render::picture(&style::C, parts::SIZE, 1.0, |ui| {
        log = Log::default();
        parts::show(ui, &style::C, &mut log);
    });
    let cut: Vec<&str> = log.inks.iter().filter(|i| i.elided).map(|i| i.text.as_str()).collect();
    assert_eq!(cut, ["Nora and Finn, the long weekend by the lake"]);
}

struct Live {
    ready: bool,
    model: Model,
    log: Log,
}

fn live(s: Style) -> Harness<'static, Live> {
    Harness::builder().with_step_dt(1.0 / 60.0).with_size(vec2(develop::SIZE[0], develop::SIZE[1])).build_ui_state(
        move |ui, live: &mut Live| {
            if !live.ready {
                kit::install(ui.ctx(), &s);
                live.ready = true;
                ui.ctx().request_repaint();
                return;
            }
            live.log = Log::default();
            develop::show(ui, &s, &mut live.model, &[], &mut live.log);
        },
        Live { ready: false, model: Model::default(), log: Log::default() },
    )
}

fn click(h: &mut Harness<'_, Live>, at: Pos2) {
    h.drag_at(at);
    h.step();
    h.drop_at(at);
    h.step();
}

#[test]
fn a_slider_drags_and_a_double_click_resets_it() {
    let mut h = live(style::C);
    h.run();
    let track = row(&h.state().log, "Whites").1;
    h.hover_at(track.center());
    h.step();
    h.drag_at(track.center());
    h.step();
    h.hover_at(track.right_center());
    h.step();
    h.drop_at(track.right_center());
    h.run();
    assert_eq!(h.state().model.values["whites"], 100.0);
    h.run_steps(60);
    click(&mut h, track.center());
    click(&mut h, track.center());
    h.run();
    assert_eq!(h.state().model.values["whites"], 0.0);
}

#[test]
fn a_header_opens_and_closes_its_section() {
    let mut h = live(style::C);
    h.run();
    let before = row(&h.state().log, "Retouch").0;
    let bar = row(&h.state().log, "Detail").1;
    click(&mut h, bar.center());
    h.run();
    assert!(row(&h.state().log, "Retouch").0 < before);
}

#[test]
fn pictures_are_whole_at_both_scales() {
    for (scale, size) in [(1.0, [450, 1444]), (2.0, [900, 2888])] {
        let mut model = Model::default();
        let image = render::picture(&style::A, develop::SIZE, scale, |ui| {
            develop::show(ui, &style::A, &mut model, develop::SHOWN, &mut Log::default());
        });
        assert_eq!(image.size, size);
        assert!(image.pixels.iter().all(|p| p.a() == 255));
        // the panel's own colour reaches the last row
        assert_ne!(image.pixels[image.pixels.len() - 1], egui::Color32::BLACK);
    }
}

#[test]
fn every_handle_fits_its_row_and_its_recess() {
    let g = style::C.grid;
    for (name, thumb) in style::HANDLES {
        let [w, h] = thumb.size();
        // two rows' handles keep at least 3 px apart, shadow included
        assert!(h + 1.0 + 3.0 <= g.slider_row, "{name}");
        // at either end of the track the handle stays inside the recess
        assert!(w / 2.0 <= g.track_inset - g.line, "{name}");
    }
}

/// The pixels round the middle of a Contrast slider, with the handle at its default or moved.
fn close(s: &Style, value: f32) -> Vec<egui::Color32> {
    let mut model = Model::default();
    model.values.insert("contrast", value);
    let mut log = Log::default();
    let image = render::picture(s, develop::SIZE, 1.0, |ui| {
        log = Log::default();
        develop::show(ui, s, &mut model, &[], &mut log);
    });
    let (y, track) = row(&log, "Contrast");
    let (x, y) = (track.center().x as usize, y as usize);
    (y - 9..y + 9).flat_map(|y| image.pixels[y * image.size[0] + x - 9..y * image.size[0] + x + 9].to_vec()).collect()
}

#[test]
fn every_handle_is_its_own_and_works_in_all_three_styles() {
    let mut seen: Vec<Vec<egui::Color32>> = Vec::new();
    for s in style::ALL {
        for look in std::iter::once(s).chain(style::HANDLES.map(|(_, t)| style::with_handle(s, t))) {
            let picture = close(&look, 0.0);
            assert!(!seen.contains(&picture));
            seen.push(picture);
        }
    }
}

#[test]
fn a_new_handle_is_quieter_at_its_default() {
    let light = |v: &[egui::Color32]| v.iter().map(|c| u32::from(c.r())).max();
    for (name, thumb) in style::HANDLES {
        let s = style::with_handle(style::C, thumb);
        // one unit moves the value and leaves the handle on the same pixels, give or take one
        assert!(light(&close(&s, 0.0)) < light(&close(&s, 1.0)), "{name}");
    }
}

#[test]
fn the_handle_sheets_cut_off_no_text() {
    for sheet in std::iter::once(handles::first()).chain(style::FAMILIES.iter().map(handles::family)) {
        for closeup in [false, true] {
            let mut log = Log::default();
            let size = if closeup { handles::closeup_size(&sheet) } else { sheet.size() };
            render::picture(&style::C, size, if closeup { handles::CLOSE } else { 1.0 }, |ui| {
                log = Log::default();
                if closeup { handles::closeup(ui, &sheet, handles::PLAIN_TRACK, &mut log) } else { sheet.show(ui, &mut log) }
            });
            assert!(!log.inks.is_empty() && log.inks.iter().all(|i| !i.elided));
        }
    }
}

#[test]
fn every_variation_fits_stands_apart_and_rests() {
    let look = style::trial();
    let light = |v: &[egui::Color32]| v.iter().map(|c| u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b())).sum::<u32>();
    let mut seen: Vec<Vec<egui::Color32>> = Vec::new();
    for (name, thumb) in style::FAMILIES.iter().flat_map(|f| f.variations) {
        let [w, h] = thumb.size();
        assert!(h + 1.0 + 3.0 <= look.grid.slider_row && w <= look.grid.gutter + 1.0, "{name}");
        let s = style::with_handle(look, thumb);
        let (rest, moved) = (close(&s, 0.0), close(&s, 1.0));
        assert!(light(&rest) < light(&moved), "{name} looks the same at its default");
        assert!(!seen.contains(&moved), "{name}");
        // hover and drag each show on the handle
        let shown = |state| {
            let mut model = Model::default();
            let image = render::picture(&s, develop::SIZE, 1.0, |ui| develop::show(ui, &s, &mut model, &[("green", state)], &mut Log::default()));
            let track = row(&drawn(&s), "Green").1;
            let (x, y) = ((track.left() + track.width() * 0.4) as usize, track.center().y as usize);
            light(&(y - 8..y + 8).flat_map(|y| image.pixels[y * image.size[0] + x - 6..y * image.size[0] + x + 7].to_vec()).collect::<Vec<_>>())
        };
        let [normal, hover, drag] = [State::Normal, State::Hover, State::Pressed].map(shown);
        assert!(normal < hover && hover < drag, "{name}: {normal} {hover} {drag}");
        seen.push(moved);
    }
}

#[test]
fn the_trial_panel_is_b_at_21_px_but_for_handle_and_trail() {
    let panel = |s: &Style| {
        let mut log = Log::default();
        let image = render::picture(s, develop::SIZE, 1.0, |ui| {
            log = Log::default();
            develop::show(ui, s, &mut Model::default(), develop::SHOWN, &mut log);
        });
        (image, log)
    };
    let (seen, log) = panel(&style::with_rows(style::B, 21.0));
    for f in &style::FAMILIES {
        let (name, thumb) = f.variations[f.pick];
        let (image, _) = panel(&style::with_handle(style::trial(), thumb));
        for (i, (a, b)) in seen.pixels.iter().zip(&image.pixels).enumerate() {
            let at = egui::pos2((i % seen.size[0]) as f32 + 0.5, (i / seen.size[0]) as f32 + 0.5);
            // a handle reaches 8 px past the track's ends and 10 px above and below it
            let near = log.rows.iter().any(|(_, _, track)| track.expand2(egui::vec2(8.0, 10.0)).contains(at));
            assert!(a == b || near, "{name} changes the panel at {at:?}");
        }
    }
}

#[test]
fn round_2_has_taller_buttons_and_keeps_its_rows() {
    for s in style::ROUND_2.iter().chain([&style::ROUND_3]) {
        let log = drawn(s);
        let height = |name: &str| log.inks.iter().rfind(|i| i.text == name).map(|i| i.inside.height());
        for name in ["Auto", "B&W", "HDR", "Mixer", "Point Color", "HSL", "Hue", "Saturation", "Luminance", "All"] {
            let tall = log.inks.iter().any(|i| i.text == name && i.inside.height() == 22.0);
            assert!(tall, "{}: {name}", s.name);
        }
        assert_eq!((height("Auto Sync"), height("Reset")), (Some(26.0), Some(26.0)));
        assert!(log.inks.iter().all(|i| !i.elided && i.inside.expand(0.5).contains_rect(i.rect)));
        assert_eq!(row(&log, "Contrast").0 - row(&log, "Exposure").0, 21.0);
        // the hot pixel tick boxes are whole and clear of the bottom row
        let (y, _) = row(&log, "Remove Hot Pixels, Fix Hot and Dead Pixels");
        assert!(y + s.grid.tick / 2.0 + s.grid.step <= develop::SIZE[1] - s.grid.footer_h, "{}", s.name);
    }
}

#[test]
fn a_trail_shows_only_once_a_value_has_moved() {
    let panel = |s: &Style, values: &[(&'static str, f32)]| {
        let mut model = Model { values: values.iter().copied().collect(), ..Model::default() };
        render::picture(s, develop::SIZE, 1.0, |ui| develop::show(ui, s, &mut model, &[], &mut Log::default())).pixels
    };
    for s in style::ROUND_2.iter().chain([&style::ROUND_3]) {
        let plain = Style { track_lit: s.track_rest, track_lit_colour: s.track_rest, ..*s };
        assert!(panel(s, &[]) == panel(&plain, &[]), "{}: a trail at the default", s.name);
        for moved in [("temp", 9000.0), ("tint", 15.0), ("contrast", 20.0), ("green", -20.0), ("sharpen", 80.0), ("masking", 30.0)] {
            assert!(panel(s, &[moved]) != panel(&plain, &[moved]), "{}: no trail on {}", s.name, moved.0);
        }
    }
}

#[test]
fn round_3_lines_its_tabs_up_with_the_card_and_its_switches_with_the_tracks() {
    let s = style::ROUND_3;
    let g = s.grid;
    let log = drawn(&s);
    // the part a word sits in, its padding included; the mixer's own words are the 22 px high ones
    let part = |name: &str| {
        let ink = log.inks.iter().find(|i| i.text == name && i.inside.height() == 22.0);
        ink.unwrap_or_else(|| panic!("no {name}")).inside.expand2(vec2(g.pad, 0.0))
    };
    let (mixer, point) = (part("Mixer"), part("Point Color"));
    assert_eq!((mixer.left(), mixer.right(), point.left(), point.right()), (4.0, 225.0, 225.0, 446.0));
    let track = row(&log, "Red").1;
    for (first, last, w) in [("HSL", "Color", 144.0), ("Hue", "All", 72.0)] {
        assert_eq!((part(first).left(), part(last).right()), (track.left(), track.right()));
        assert_eq!((part(first).width(), part(last).width()), (w, w));
    }
    // both tabs work, and the open one has no line between it and the card
    let mut h = live(s);
    h.run();
    for (tab, i) in [(point, 1), (mixer, 0)] {
        click(&mut h, tab.center());
        h.run();
        assert_eq!(h.state().model.chosen.get("mixer"), Some(&i));
        let mut model = Model { chosen: h.state().model.chosen.clone(), ..Model::default() };
        let image = render::picture(&s, develop::SIZE, 1.0, |ui| develop::show(ui, &s, &mut model, &[], &mut Log::default()));
        let at = |x: f32, y: f32| image.pixels[y as usize * image.size[0] + x as usize];
        let other = if i == 0 { point } else { mixer };
        assert_eq!(at(tab.center().x, tab.bottom()), at(tab.center().x, tab.bottom() + 1.0));
        assert_eq!(at(tab.center().x, tab.bottom()), at(tab.center().x, tab.bottom() - 1.0));
        assert_ne!(at(other.center().x, other.bottom()), at(other.center().x, other.bottom() + 1.0));
    }
}

#[test]
fn round_3_changes_only_the_handle_and_the_head_of_the_mixer() {
    let panel =
        |s: &Style| render::picture(s, develop::SIZE, 1.0, |ui| develop::show(ui, s, &mut Model::default(), develop::SHOWN, &mut Log::default()));
    let (before, after) = (panel(&style::with_handle(style::ROUND_2[1], style::ROUND_3.thumb)), panel(&style::ROUND_3));
    let log = drawn(&style::ROUND_3);
    let g = style::ROUND_3.grid;
    let head = row(&log, "Color Mixer").0 + g.header_h / 2.0..=row(&log, "Red").0 - g.slider_row / 2.0;
    for (i, (a, b)) in before.pixels.iter().zip(&after.pixels).enumerate() {
        let (x, y) = (i % before.size[0], i / before.size[0]);
        // squarer corners cut the card's shading into other triangles, which rounds it by one step in places
        let step = a.r().abs_diff(b.r()).max(a.g().abs_diff(b.g())).max(a.b().abs_diff(b.b()));
        assert!(step <= 1 || head.contains(&(y as f32)), "changed by {step} at {x}, {y}");
    }
}

#[test]
fn the_whole_design_keeps_its_words_inside_and_whole() {
    for screen in full::ALL {
        let size = screen.size();
        assert!(size[1] >= screen.style.grid.footer_h && size[1] <= 1800.0, "{}: {size:?}", screen.file);
        let log = screen.picture(size, 1.0).1;
        let page = Rect::from_min_size(Pos2::ZERO, size.into());
        assert!(!log.inks.is_empty());
        for ink in &log.inks {
            assert!(!ink.elided, "{}: {:?} is cut off", screen.file, ink.text);
            assert!(ink.inside.expand(0.5).contains_rect(ink.rect), "{}: {ink:?}", screen.file);
            assert!(page.contains_rect(ink.rect), "{}: {ink:?}", screen.file);
        }
    }
}

#[test]
fn every_screen_shares_one_set_of_rows_and_columns() {
    for screen in full::ALL {
        let g = screen.style.grid;
        let log = screen.picture(screen.size(), 1.0).1;
        let rows: Vec<&(String, f32, Rect)> = log.rows.iter().collect();
        for pair in rows.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            // neighbours in one card: list rows touch, and tracks are one slider row apart
            if a.2.height() == g.list_row && b.2.height() == g.list_row && a.2.left() == b.2.left() && b.1 > a.1 && b.1 - a.1 < 1.5 * g.list_row {
                assert_eq!(b.1 - a.1, g.list_row, "{}: {} and {}", screen.file, a.0, b.0);
            }
            if a.2.height() == g.track_h && b.2.height() == g.track_h && a.2.left() == b.2.left() && b.1 > a.1 && b.1 - a.1 < 1.5 * g.slider_row {
                assert_eq!(b.1 - a.1, g.slider_row, "{}: {} and {}", screen.file, a.0, b.0);
            }
        }
        for (name, _, r) in rows {
            assert_eq!((r.left().fract(), r.right().fract()), (0.0, 0.0), "{}: {name}", screen.file);
        }
    }
}

#[test]
fn remove_shows_no_mask_controls_and_only_one_picture_has_the_overlay() {
    let words = |file: &str| -> Vec<String> {
        let screen = full::ALL.iter().find(|s| s.file == file).unwrap();
        screen.picture(screen.size(), 1.0).1.inks.into_iter().map(|i| i.text).collect()
    };
    assert!(!words("8-remove-panel").iter().any(|w| w.to_lowercase().contains("mask") || w.contains("Overlay")));
    let photo = |file: &str| {
        let screen = full::ALL.iter().find(|s| s.file == file).unwrap();
        screen.picture(screen.size(), 1.0).0
    };
    let (off, on) = (photo("7-masks-on-photo-overlay-off"), photo("7-masks-on-photo-overlay-on"));
    let redder = |y: usize| {
        let at = |i: &egui::ColorImage| i.pixels[y * i.size[0] + 40];
        i32::from(at(&on).r()) - i32::from(at(&on).g()) - i32::from(at(&off).r()) + i32::from(at(&off).g())
    };
    assert!(redder(20) > 40, "the gradient is covered");
    assert_eq!(redder(700), 0, "the rest of the photo is untouched");
}

#[test]
fn the_target_sits_on_whole_pixels() {
    let image = full::icon_target();
    // below the words every pixel of a key is a block of 8 by 8
    let top = image.size[1] - 30 * 8;
    for y in (top..image.size[1]).step_by(8) {
        for x in (0..image.size[0]).step_by(8) {
            let at = |dx: usize, dy: usize| image.pixels[(y + dy) * image.size[0] + x + dx];
            assert!((0..64).all(|i| at(i % 8, i / 8) == at(0, 0)));
        }
    }
    // the icon has one flat colour: no line of it is spread over two pixels
    let white = image.pixels[top * image.size[0]..].iter().filter(|c| **c == egui::Color32::WHITE).count() / 64;
    // a frame of 11 by 9 is 36 pixels round; the four arms of 5 each cross it once; one point in the middle
    assert_eq!(white, 2 * (36 - 4 + 4 * 5 + 1), "two keys have the target in white");
}

/// The fill of a thumbnail cell, just inside its left edge.
fn cell_fill(image: &egui::ColorImage, log: &Log, name: &str, pad: f32) -> i32 {
    let ink = log.inks.iter().find(|i| i.text == name).unwrap();
    let (x, y) = ((ink.inside.left() - pad / 2.0) as usize, ink.rect.center().y as usize);
    i32::from(image.pixels[y * image.size[0] + x].r())
}

#[test]
fn plain_selected_and_active_photos_are_three_clear_greys() {
    for file in ["9-library-grid", "12-window-frame"] {
        let screen = full::ALL.iter().find(|s| s.file == file).unwrap();
        let (image, log) = screen.picture(screen.size(), 1.0);
        let at = |name| cell_fill(&image, &log, name, screen.style.grid.pad);
        let (plain, hover, selected, active) = (at("HW_0412"), at("HW_0417"), at("HW_0414"), at("HW_0415"));
        assert!(plain < hover && hover < selected, "{file}: {plain} {hover} {selected}");
        assert!(selected - plain >= 24 && active - selected >= 24, "{file}: {plain} {selected} {active}");
    }
}

#[test]
fn the_window_shows_the_library_with_one_auto_sync_switch() {
    let screen = full::ALL.iter().find(|s| s.file == "12-window-frame").unwrap();
    let log = screen.picture(screen.size(), 1.0).1;
    let count = |word: &str| log.inks.iter().filter(|i| i.text == word).count();
    assert_eq!(count("Auto Sync"), 1);
    assert_eq!(count(lcc_brand::DISPLAY_NAME), 1);
}

/// The pixel at `x`, `y`.
fn pixel(image: &egui::ColorImage, x: f32, y: f32) -> egui::Color32 {
    image.pixels[y as usize * image.size[0] + x as usize]
}

#[test]
fn flag_selection_and_active_photo_each_have_their_own_place() {
    let s = &style::APPROVED;
    let g = s.grid;
    let size = film::Size::of(s, film::DEFAULT);
    let at = Rect::from_min_size(Pos2::ZERO, size.cell);
    let shot = |flag, is: kit::Is, active, label| {
        let f = film::Film { flag, is, active, label, ..film::wide(5, "HW_0001") };
        render::picture(s, size.cell.into(), 1.0, |ui| {
            kit::Kit { s, ui, log: &mut Log::default(), shown: &[] }.film(at, "cell", &f, &size);
        })
    };
    let (pick, reject) = (Some(icons::Icon::FlagPickFilled), Some(icons::Icon::FlagReject));
    let ways = [(kit::PLAIN, false, s.cell[0]), (kit::CHOSEN, false, s.cell[2]), (kit::CHOSEN, true, s.cell[3])];
    let photo = |image: &egui::ColorImage| pixel(image, at.center().x, size.top + size.photo.y / 2.0);
    let plain = photo(&shot(None, kit::PLAIN, false, None));
    for label in [None, Some(0), Some(1), Some(2), Some(3), Some(4)] {
        for (is, active, grey) in ways {
            for (flag, foot) in [(None, grey), (pick, s.picked), (reject, s.rejected)] {
                let image = shot(flag, is, active, label);
                assert_eq!(pixel(&image, g.film_pad / 2.0 - 1.0, size.top + 9.0), grey, "the grey is the selection alone");
                assert_eq!(pixel(&image, at.center().x, at.bottom() - 1.0), foot, "the foot is the flag alone");
                let border = pixel(&image, at.center().x, size.top - 1.0);
                assert_eq!(border == s.active, active, "only the active photo has the border");
                assert_eq!(photo(&image) == plain, flag != reject, "only a rejected photo is darkened");
            }
        }
    }
}

#[test]
fn a_strip_keeps_its_height_and_gives_the_photo_most_of_it() {
    let s = &style::APPROVED;
    let mut last = 0.0;
    for height in film::HEIGHTS {
        let size = film::Size::of(s, height);
        assert!((size.cell.y + s.grid.film_head + s.grid.film_foot - height).abs() < 0.01);
        assert!(size.photo.y > last && size.photo.y >= size.cell.y * 0.55, "{height}: {size:?}");
        last = size.photo.y;
    }
    assert!(!film::Size::of(s, film::HEIGHTS[0]).named && film::Size::of(s, film::DEFAULT).named);
}

fn words_on(file: &str) -> Log {
    let screen = full::ALL.iter().find(|s| s.file == file).unwrap();
    screen.picture(screen.size(), 1.0).1
}

/// Where the words `text` stand, and the room of the part they are in. One for each time they are drawn.
fn places(log: &Log, text: &str) -> Vec<(Rect, Rect)> {
    log.inks.iter().filter(|i| i.text == text).map(|i| (i.rect, i.inside)).collect()
}

#[test]
fn groups_in_the_presets_manager_stay_on_one_level() {
    let log = words_on("15-presets-manager");
    let first = places(&log, "Portrait Clients")[0].0.left();
    for group in ["Film Scans", "Color", "Film", "Landscape", "Portrait", "Style", "Urban"] {
        assert!((places(&log, group)[0].0.left() - first).abs() < 1.0, "{group}");
    }
    // the group being dragged is still in its old place, and under the pointer
    assert_eq!(places(&log, "B&W").len(), 2);
}

#[test]
fn export_offers_the_update_because_the_loaded_preset_changed() {
    let log = words_on("16-export-popup");
    for word in ["Changed", "Update Preset", "Export 412 × 2"] {
        assert_eq!(places(&log, word).len(), 1, "{word}");
    }
    // in the list, and over its settings
    assert_eq!(places(&log, "Client full size").len(), 2);
}

#[test]
fn the_keys_of_a_window_are_one_size_in_one_line() {
    for (file, keys) in [
        ("16-export-popup", &["Cancel", "Export 412 × 2"][..]),
        ("17-rename-photos", &["Cancel", "Rename 842"]),
        ("20-create-preset", &["Cancel", "Create"]),
        ("20-copy-settings", &["Cancel", "Copy"]),
        ("20-delete-photos", &["Delete from Disk", "Cancel", "Remove from Catalog"]),
    ] {
        let log = words_on(file);
        let rooms: Vec<Rect> = keys.iter().map(|k| places(&log, k).last().unwrap().1).collect();
        for r in &rooms {
            assert!((r.width() - rooms[0].width()).abs() <= 1.0, "{file}: {rooms:?}");
            assert_eq!((r.top(), r.bottom()), (rooms[0].top(), rooms[0].bottom()), "{file}");
        }
    }
}

#[test]
fn a_chosen_profile_is_marked_wherever_it_is_listed() {
    let log = words_on("19-profile-list");
    // under Favorites and in its group
    assert_eq!(places(&log, "Craft Colour").len(), 2);
}
