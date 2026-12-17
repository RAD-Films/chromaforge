//! Draws every picture of stage 1 into `mockups/out/` and prints the density table.
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::path::PathBuf;

use ui_kit_mockups::develop::{self, Model};
use ui_kit_mockups::kit::Log;
use ui_kit_mockups::style::{self, Style};
use ui_kit_mockups::{handles, parts, render};

fn develop_panel(s: &Style, scale: f32) -> (egui::ColorImage, Log) {
    let mut model = Model::default();
    let mut log = Log::default();
    let image = render::picture(s, develop::SIZE, scale, |ui| {
        log = Log::default();
        develop::show(ui, s, &mut model, develop::SHOWN, &mut log);
    });
    (image, log)
}

fn density(name: &str, s: &Style, log: &Log) {
    let row = |name: &str| log.rows.iter().find(|(n, _, _)| n == name).map_or(0.0, |r| r.1);
    let bottom = develop::SIZE[1] - s.grid.footer_h;
    let last = log.rows.iter().rfind(|(_, y, _)| *y < bottom).map_or("", |r| r.0.as_str());
    println!(
        "{name}: row {} px, Contrast to Highlights {}, Tint to Exposure {}, Blacks to Texture {}, track {:.0} %, last row \"{last}\"",
        row("Contrast") - row("Exposure"),
        row("Highlights") - row("Contrast"),
        row("Exposure") - row("Tint"),
        row("Texture") - row("Blacks"),
        100.0 * s.grid.track_w() / s.grid.panel_w(),
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "mockups/out".into()));
    std::fs::create_dir_all(&out)?;
    for s in &style::ALL {
        let (image, log) = develop_panel(s, 1.0);
        render::save(&out.join(format!("{}.png", s.name)), &image)?;
        density(s.name, s, &log);
        let (image, _) = develop_panel(s, 2.0);
        render::save(&out.join(format!("{}-2x.png", s.name)), &image)?;
    }
    let roomy = style::with_rows(style::B, 21.0);
    let (image, log) = develop_panel(&roomy, 1.0);
    render::save(&out.join("B-21px.png"), &image)?;
    density("B-21px", &roomy, &log);
    let best = style::C;
    let mut log = Log::default();
    let sheet = render::picture(&best, parts::SIZE, 1.0, |ui| {
        log = Log::default();
        parts::show(ui, &best, &mut log);
    });
    render::save(&out.join("parts.png"), &sheet)?;

    let round = out.join("round2");
    std::fs::create_dir_all(&round)?;
    for s in &style::ROUND_2 {
        let (image, log) = develop_panel(s, 1.0);
        render::save(&round.join(format!("{}.png", s.name)), &image)?;
        density(&format!("round 2, {}", s.name), s, &log);
        let (image, _) = develop_panel(s, 2.0);
        render::save(&round.join(format!("{}-2x.png", s.name)), &image)?;
    }

    let out = out.join("handles");
    std::fs::create_dir_all(&out)?;
    for (name, scale) in [("handles.png", 1.0), ("handles-2x.png", 2.0)] {
        let image = render::picture(&style::C, handles::sheet_size(), scale, |ui| handles::sheet(ui, &mut Log::default()));
        render::save(&out.join(name), &image)?;
    }
    let image = render::picture(&style::C, handles::closeup_size(), handles::CLOSE, |ui| handles::closeup(ui, &mut Log::default()));
    render::save(&out.join("handles-closeup.png"), &image)?;
    for (i, (_, thumb)) in style::HANDLES.iter().enumerate() {
        let (image, _) = develop_panel(&style::with_handle(style::C, *thumb), 1.0);
        render::save(&out.join(format!("panel-{}.png", i + 1)), &image)?;
    }
    Ok(())
}
