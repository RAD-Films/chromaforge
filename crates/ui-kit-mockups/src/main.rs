//! Draws every picture of the mockups into `mockups/out/` and prints the density table.
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::path::PathBuf;

use ui_kit_mockups::develop::{self, Model};
use ui_kit_mockups::kit::Log;
use ui_kit_mockups::style::{self, Style};
use ui_kit_mockups::{full, handles, parts, render};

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

    let round = out.join("round3");
    std::fs::create_dir_all(&round)?;
    for (name, scale) in [("2.png", 1.0), ("2-2x.png", 2.0)] {
        let (image, log) = develop_panel(&style::ROUND_3, scale);
        render::save(&round.join(name), &image)?;
        density(&format!("round 3, {name}"), &style::ROUND_3, &log);
    }

    let more = out.join("handles2");
    std::fs::create_dir_all(&more)?;
    let base = style::trial();
    for f in &style::FAMILIES {
        let sheet = handles::family(f);
        for (end, scale) in [("", 1.0), ("-2x", 2.0)] {
            let image = render::picture(&base, sheet.size(), scale, |ui| sheet.show(ui, &mut Log::default()));
            render::save(&more.join(format!("{}{end}.png", f.file)), &image)?;
        }
        let colour = if f.file == "window" { egui::Color32::from_rgb(0xbb, 0x66, 0x00) } else { handles::PLAIN_TRACK };
        let size = handles::closeup_size(&sheet);
        let image = render::picture(&base, size, handles::CLOSE, |ui| handles::closeup(ui, &sheet, colour, &mut Log::default()));
        render::save(&more.join(format!("{}-closeup.png", f.file)), &image)?;
        if let Some((_, thumb)) = f.variations.get(f.pick) {
            let (image, _) = develop_panel(&style::with_handle(base, *thumb), 1.0);
            render::save(&more.join(format!("panel-{}.png", f.file)), &image)?;
        }
    }

    let full = out.join("full");
    std::fs::create_dir_all(&full)?;
    render::save(&full.join("icon-target.png"), &full::icon_target())?;
    for screen in full::ALL {
        let size = screen.size();
        println!("{}: {} x {}", screen.file, size[0], size[1]);
        for (end, scale) in [("", 1.0), ("-2x", 2.0)] {
            render::save(&full.join(format!("{}{end}.png", screen.file)), &screen.picture(size, scale).0)?;
        }
    }

    let out = out.join("handles");
    let sheet = handles::first();
    std::fs::create_dir_all(&out)?;
    for (name, scale) in [("handles.png", 1.0), ("handles-2x.png", 2.0)] {
        let image = render::picture(&style::C, sheet.size(), scale, |ui| sheet.show(ui, &mut Log::default()));
        render::save(&out.join(name), &image)?;
    }
    let image = render::picture(&style::C, handles::closeup_size(&sheet), handles::CLOSE, |ui| {
        handles::closeup(ui, &sheet, handles::PLAIN_TRACK, &mut Log::default());
    });
    render::save(&out.join("handles-closeup.png"), &image)?;
    for (i, (_, thumb)) in style::HANDLES.iter().enumerate() {
        let (image, _) = develop_panel(&style::with_handle(style::C, *thumb), 1.0);
        render::save(&out.join(format!("panel-{}.png", i + 1)), &image)?;
    }
    Ok(())
}
