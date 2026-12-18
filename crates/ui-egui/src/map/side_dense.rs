//! The map's filter bar and side panel in the new look (Compact - Dense). The commands, ids and rules are those of
//! `side.rs`; Classic and Modern keep drawing that one.

use egui::{Rect, Ui, vec2};
use serde_json::json;

use lcc_engine::cmd::map::LocationFilter;

use super::Job;
use crate::LccApp;
use crate::i18n::tr;
use crate::look::{Mark, Style};
use crate::module_form::{self as mf, BarKey, Key, Strip};
use crate::panels::lib_form;
use crate::text_field::TextField;
use crate::widgets::register;

/// The bar above the map: the location filter at the left, the search at the right, in the frame's toolbar style.
pub fn bar(app: &mut LccApp, ui: &mut Ui, r: Rect, s: &'static Style) {
    let mut strip = Strip::new(ui, r);
    strip.text(ui, true, tr("Location Filter:"), true);
    let current = app.map.filter.clone();
    let filters = [("visible", "Visible on Map"), ("tagged", "Tagged"), ("untagged", "Untagged"), ("all", "None")];
    let keys: Vec<BarKey<'_>> = filters
        .iter()
        .map(|(key, label)| BarKey { id: format!("map:filter:{key}"), mark: Mark::Text(tr(label)), tip: "", on: current.key() == *key })
        .collect();
    if let Some(i) = strip.keys(ui, true, &keys, true)
        && let Some((key, _)) = filters.get(i)
    {
        let _ = app.run("map.filter", json!({"filter": key}));
    }
    let names: Vec<String> = app.session.catalog.saved_locations().map(|l| l.name.clone()).collect();
    let shown = match &current {
        LocationFilter::Location(n) => n.clone(),
        _ => tr("Saved Location").to_string(),
    };
    strip.dropdown(ui, true, "map-filter-location", &shown, |ui| {
        for n in &names {
            if ui.selectable_label(current == LocationFilter::Location(n.clone()), n).clicked() {
                let _ = app.run("map.filter", json!({"filter": format!("location:{n}")}));
            }
        }
        if names.is_empty() {
            ui.label(egui::RichText::new(tr("No saved locations")).weak());
        }
    });
    // the search takes the right end; the counts stay between the two while they fit
    let search = strip.take(false, 220.0f32.min(strip.room() * 0.4));
    let field = Rect::from_center_size(search.center(), vec2(search.width(), s.grid.control_h));
    let counts = {
        let all = lcc_engine::cmd::map::filtered(&mut app.session, &LocationFilter::All);
        let tagged = all.iter().filter(|(_, g)| g.is_some()).count();
        (tagged, all.len() - tagged)
    };
    let text = crate::i18n::tr_format!("{a} on map · {b} untagged", a = counts.0, b = counts.1);
    if crate::look::Draw::of(ui).wide(&text) <= strip.room() {
        strip.text(ui, true, &text, true);
    }
    let out = lib_form::text_in(
        ui,
        field,
        TextField::singleline("map:search", &mut app.map.search).hint(tr("Search place or lat, lon")).label("Find Place"),
        "map:search",
        1,
    );
    let committed = out.committed();
    let resp = out.response;
    register(ui.ctx(), "map:search", resp.rect);
    if std::mem::take(&mut app.map.focus_search) {
        resp.request_focus();
    }
    if resp.has_focus() {
        app.text_focus = true;
    }
    if committed && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        let q = app.map.search.clone();
        if let Err(e) = super::side::search(app, &q) {
            app.toast_error(ui.ctx(), e);
        }
    }
}

/// The side panel's sections across the whole of `r`.
pub fn panel(app: &mut LccApp, ui: &mut Ui, r: Rect) {
    mf::column(ui, r, "map-side-scroll", |ui| {
        style_section(app, ui);
        selected_section(app, ui);
        locations_section(app, ui);
        track_section(app, ui);
        geocode_section(app, ui);
        let results = app.map.results.clone();
        if !results.is_empty() {
            mf::section(ui, "map:Search Results", "Search Results", true, |ui| {
                for (i, (name, p)) in results.into_iter().enumerate() {
                    if mf::list_row(ui, &format!("map:result:{i}"), &name, "", false).clicked() {
                        let z = app.map.prefs.zoom.max(11.0);
                        app.map.set_view(p, z);
                    }
                }
            });
        }
    });
}

fn style_section(app: &mut LccApp, ui: &mut Ui) {
    mf::section(ui, "map:Map Style", "Map Style", true, |ui| {
        mf::card(ui, None, |ui| {
            let servers = app.map.servers();
            let cur = app.map.server();
            mf::dropdown(ui, "map-style", "Style", &cur.name, |ui| {
                for s in &servers {
                    if ui.selectable_label(s.id == cur.id, &s.name).clicked() {
                        let _ = app.run("map.style", json!({"id": s.id}));
                    }
                }
            });
            if let Some((bytes, files)) = app.map.tiles.cache_usage() {
                mf::note(ui, &crate::i18n::tr_format!("Tile cache: {mb} MB, {n} tiles", mb = bytes / (1024 * 1024), n = files));
                if mf::keys(ui, "", &[Key::new("Clear", "button:map:clearTileCache")]).is_some() {
                    let _ = app.run("map.tileCache", json!({"clear": true}));
                }
            }
        });
        // Add Tile Server folds like a list row
        let key = egui::Id::new("map-add-server-open");
        let open = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
        if mf::list_row_full(ui, "map:addServer", tr("Add Tile Server"), "", false, 0, Some(open)).clicked() {
            ui.data_mut(|d| d.insert_temp(key, !open));
        }
        if open {
            mf::card(ui, None, |ui| {
                let (n, u, a) = &mut app.map.new_server;
                mf::text(ui, "field:map:serverName", "Name", n, "");
                mf::text(ui, "field:map:serverUrl", "Tile URL", u, "https://…/{z}/{x}/{y}.png");
                mf::text(ui, "field:map:serverAttribution", "Attribution", a, tr("Attribution (shown on the map)"));
            });
            if mf::keys(ui, "", &[Key::new("Add", "button:map:addServer")]).is_some() {
                let (n, u, a) = app.map.new_server.clone();
                match app.run("map.addServer", json!({"name": n, "url": u, "attribution": a})) {
                    Ok(_) => app.map.new_server = Default::default(),
                    Err(e) => app.toast_error(ui.ctx(), e),
                }
            }
        }
    });
}

/// One of the selected photos' text fields (`photo.setMeta`): its shared value, or the mixed hint; Return or leaving saves.
fn meta_field(app: &mut LccApp, ui: &mut Ui, photos: &[std::sync::Arc<lcc_catalog::Photo>], ids: &[u64], label: &str, key: &str, lines: usize) {
    use crate::panels::metadata::{MIXED, common};
    let shared = common(photos, key);
    let shown = shared.clone().unwrap_or_default();
    let id = egui::Id::new(("info-field", key));
    let mut text: String = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| shown.clone());
    let widget = format!("field:{key}");
    let hint = if shared.is_none() { MIXED } else { "" };
    let height = if lines > 1 { crate::look::Draw::of(ui).prompt_h(lines as f32) } else { crate::look::style_of(ui).grid.control_h };
    let out = lib_form::row(ui, label, height, |ui, rect| {
        let field = if lines > 1 { TextField::multiline(&widget, &mut text) } else { TextField::singleline(&widget, &mut text) };
        lib_form::text_in(ui, rect, field.hint(hint).label(tr(label)), &widget, lines)
    });
    let targets_id = id.with("targets");
    let targets: Vec<u64> = ui.data(|d| d.get_temp(targets_id)).unwrap_or_else(|| ids.to_vec());
    if out.editing {
        ui.data_mut(|d| {
            d.insert_temp(id, text.clone());
            d.insert_temp(targets_id, targets.clone());
        });
    } else {
        ui.data_mut(|d| {
            d.remove::<String>(id);
            d.remove::<Vec<u64>>(targets_id);
        });
    }
    if out.committed() && text != shown && !(shared.is_none() && text.is_empty()) {
        let _ = app.run("photo.setMeta", json!({"ids": targets, key: text}));
    }
}

/// GPS as "lat, lon", with Show on Map and Fill Location when one photo is shown.
fn gps_field(app: &mut LccApp, ui: &mut Ui, photos: &[std::sync::Arc<lcc_catalog::Photo>], ids: &[u64]) {
    use crate::panels::metadata::{MIXED, common};
    let shared = common(photos, "gps");
    let gps = shared.clone().unwrap_or_default();
    let gid = egui::Id::new("info-gps");
    let mut text: String = ui.data(|d| d.get_temp(gid)).unwrap_or_else(|| gps.clone());
    let hint = if shared.is_none() { MIXED } else { tr("latitude, longitude") };
    let h = crate::look::style_of(ui).grid.control_h;
    let out = lib_form::row(ui, "GPS", h, |ui, rect| {
        lib_form::text_in(ui, rect, TextField::singleline("field:gps", &mut text).hint(hint).label("GPS"), "field:gps", 1)
    });
    register(ui.ctx(), "field:gps", out.response.rect);
    if out.editing {
        ui.data_mut(|d| d.insert_temp(gid, text.clone()));
    } else {
        ui.data_mut(|d| d.remove::<String>(gid));
    }
    if out.committed()
        && text.trim() != gps
        && !(shared.is_none() && text.trim().is_empty())
        && let Err(e) = app.run("photo.setMeta", json!({"ids": ids, "gps": text.trim()}))
    {
        app.toast(ui.ctx(), e);
    }
    if let [p] = photos
        && let Some((la, lo)) = p.meta.gps
    {
        let pretty = format!("{:.5}° {}, {:.5}° {}", la.abs(), if la >= 0.0 { "N" } else { "S" }, lo.abs(), if lo >= 0.0 { "E" } else { "W" });
        mf::note(ui, &pretty);
        let tip = format!(
            "{}\n{}",
            tr("Fill empty City, State and Country from GPS (offline GeoNames place names)"),
            tr("The place names list towns of 15,000 people or more: in a smaller one, City gets the nearest larger town.")
        );
        let keys = [Key::new("Show on Map", "showOnMap").tip("Open the place in OpenStreetMap"), Key::new("Fill Location", "fillLocation").tip(&tip)];
        match mf::keys(ui, "", &keys) {
            Some(0) => {
                let url = format!("https://www.openstreetmap.org/?mlat={la:.6}&mlon={lo:.6}#map=15/{la:.6}/{lo:.6}");
                if let Err(e) = crate::links::open(app, &url) {
                    app.toast(ui.ctx(), e);
                }
            }
            Some(_) => {
                if let Err(e) = app.run("metadata.reverseGeocode", json!({})) {
                    app.toast_error(ui.ctx(), e);
                }
            }
            None => {}
        }
    }
}

fn selected_section(app: &mut LccApp, ui: &mut Ui) {
    let photos: Vec<std::sync::Arc<lcc_catalog::Photo>> =
        app.session.selected().iter().filter_map(|i| app.session.catalog.photo(*i).cloned()).collect();
    mf::section(ui, "map:Metadata", "Metadata", true, |ui| {
        if photos.is_empty() {
            mf::card(ui, None, |ui| mf::note(ui, "Select a photo on the map or in the filmstrip to see and edit its location and metadata."));
            return;
        }
        let ids: Vec<u64> = photos.iter().map(|p| p.id.0).collect();
        mf::card(ui, Some(&format!("{} {}", photos.len(), tr("selected photos"))), |ui| {
            if photos.len() > 1 {
                mf::note(ui, &format!("{} {}", tr("differing values show"), crate::panels::metadata::MIXED));
            }
            gps_field(app, ui, &photos, &ids);
            for (key, label) in
                [("location", "Sublocation"), ("city", "City"), ("state", "State / Region"), ("country", "Country"), ("countryCode", "Country Code")]
            {
                meta_field(app, ui, &photos, &ids, label, key, 1);
            }
        });
        mf::card(ui, None, |ui| {
            for (key, label, lines) in
                [("title", "Title", 1usize), ("headline", "Headline", 1), ("caption", "Caption", 3), ("keywords", "Keywords", 2)]
            {
                meta_field(app, ui, &photos, &ids, label, key, lines);
            }
        });
    });
}

fn locations_section(app: &mut LccApp, ui: &mut Ui) {
    mf::section(ui, "map:Saved Locations", "Saved Locations", true, |ui| {
        let list = app.run("map.locations", json!({})).ok().and_then(|v| v["locations"].as_array().cloned()).unwrap_or_default();
        for l in &list {
            let name = l["name"].as_str().unwrap_or("").to_string();
            let private = l["private"].as_bool().unwrap_or(false);
            let label = format!("{}  ({})", name, l["photos"].as_u64().unwrap_or(0));
            let tails = [crate::look::Tail { icon: crate::icons::Icon::Close, name: tr("Delete this saved location"), on_hover: false }];
            let (row, tail, ticked) = mf::list_row_tail(ui, &format!("map:location:{name}"), &label, false, Some(private), &tails);
            let row = row.on_hover_text(tr("Private: photos here are exported without their location"));
            if ticked {
                let _ = app.run("map.saveLocation", json!({"name": name, "private": !private}));
            } else if tail.is_some() {
                let _ = app.run("map.deleteLocation", json!({"name": name}));
            } else if row.clicked() {
                let _ = app.run("map.search", json!({"query": name}));
            }
        }
        if list.is_empty() {
            mf::card(ui, None, |ui| mf::note(ui, "Name a place, set its radius and save it at the map's centre (or right-click the map)."));
        }
        mf::card(ui, None, |ui| {
            let r = mf::text(ui, "field:map:newLocation", "Name", &mut app.map.new_name, tr("New location name"));
            if r.has_focus() {
                app.text_focus = true;
            }
            mf::number_field(ui, "field:map:radius", "Radius", &mut app.map.new_radius, 10.0..=100_000.0, " m");
            mf::check(ui, &mut app.map.new_private, "Private");
        });
        if mf::keys(ui, "", &[Key::new("Save at Map Centre", "button:map:saveLocation")]).is_some() {
            let c = app.map.centre();
            let name = app.map.new_name.clone();
            match app.run(
                "map.saveLocation",
                json!({"name": name, "lat": c.lat, "lon": c.lon, "radius": app.map.new_radius, "private": app.map.new_private}),
            ) {
                Ok(_) => app.map.new_name.clear(),
                Err(e) => app.toast_error(ui.ctx(), e),
            }
        }
    });
}

fn track_section(app: &mut LccApp, ui: &mut Ui) {
    mf::section(ui, "map:Tracklog", "Tracklog", true, |ui| {
        if mf::keys(ui, "", &[Key::new("Load Tracklog…", "button:map:loadTrack")]).is_some()
            && let Err(e) = app.run("map.loadTrack", json!({}))
        {
            app.toast_error(ui.ctx(), e);
        }
        let mut remove = None;
        for (i, tr_) in app.map.tracks.iter_mut().enumerate() {
            let label = format!("{} ({})", tr_.track.name, tr_.track.points());
            let tails = [crate::look::Tail { icon: crate::icons::Icon::Close, name: tr("Remove"), on_hover: false }];
            let (_, tail, ticked) = mf::list_row_tail(ui, &format!("map:track:{i}"), &label, false, Some(tr_.shown), &tails);
            if ticked {
                tr_.shown = !tr_.shown;
            }
            if tail.is_some() {
                remove = Some(i);
            }
        }
        if let Some(i) = remove
            && i < app.map.tracks.len()
        {
            app.map.tracks.remove(i);
        }
        if app.map.tracks.iter().any(|t| t.track.timed) {
            mf::card(ui, None, |ui| {
                let r = mf::text(ui, "field:map:offset", "Camera time zone", &mut app.map.offset, "+02:00");
                if r.has_focus() {
                    app.text_focus = true;
                }
            });
            let has_sel = !app.session.selection.ids.is_empty();
            let keys = [
                Key::new("Set Offset from Active Photo", "button:map:trackOffset")
                    .tip("The active photo was taken where it is geotagged (or at the map's centre): match it to the track"),
                Key::new("Auto-Tag Selected Photos", "button:map:autoTag").when(has_sel),
            ];
            match mf::keys(ui, "", &keys) {
                Some(0) => {
                    let path = app.map.tracks.iter().rev().find(|t| t.track.timed).map(|t| t.path.clone()).unwrap_or_default();
                    let mut p = json!({"path": path});
                    if let Some(id) = app.session.active() {
                        let has_gps = app.session.catalog.photo(id).is_some_and(|ph| ph.meta.gps.is_some());
                        p["id"] = json!(id.0);
                        if !has_gps {
                            let c = app.map.centre();
                            p["lat"] = json!(c.lat);
                            p["lon"] = json!(c.lon);
                        }
                    }
                    match app.run("map.trackOffset", p) {
                        Ok(v) => app.map.offset = v["offset"].as_str().unwrap_or("").to_string(),
                        Err(e) => app.toast_error(ui.ctx(), e),
                    }
                }
                Some(_) => match app.run("map.autoTag", json!({})) {
                    Ok(v) => {
                        app.toast(ui.ctx(), crate::i18n::tr_format!("Tagged {n} photos from the tracklog", n = v["tagged"].as_u64().unwrap_or(0)))
                    }
                    Err(e) => app.toast_error(ui.ctx(), e),
                },
                None => {}
            }
        }
    });
}

fn geocode_section(app: &mut LccApp, ui: &mut Ui) {
    mf::section(ui, "map:Reverse Geocoding", "Reverse Geocoding", false, |ui| {
        mf::card(ui, None, |ui| {
            mf::note(ui, "Fills Sublocation, City, State and Country from GPS. Off until you choose a provider.");
            let cur = app.map.prefs.geocoder.clone();
            let providers = [("off", "Off"), ("offline", "Offline places"), ("online", "Online (Nominatim)")];
            let names: Vec<&str> = providers.iter().map(|(_, l)| *l).collect();
            let chosen = providers.iter().position(|(k, _)| *k == cur).unwrap_or(0);
            if let Some(i) = mf::radios(ui, "map-geocoder", "", &names, &[], chosen)
                && let Some((key, _)) = providers.get(i)
            {
                let _ = app.run("map.geocoder", json!({"provider": key}));
            }
            mf::note(ui, "Offline uses the GeoNames place list. Online asks a Nominatim-compatible server.");
            match cur.as_str() {
                "offline" => {
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        let st = app.run("map.geocodeStatus", json!({})).unwrap_or_default();
                        let have = st["offline"]["downloaded"].as_bool().unwrap_or(false);
                        mf::note(ui, lcc_geo::geocode::GEONAMES_ATTRIBUTION);
                        let busy = app.map.jobs.iter().any(|j| matches!(j, Job::Download(_)));
                        let label = if have { "Update Place Names" } else { "Download Place Names" };
                        if mf::keys(ui, "", &[Key::new(label, "button:map:downloadPlaces").when(!busy).tip("From geonames.org (about 3 MB)")])
                            .is_some()
                        {
                            super::side::start_download(app);
                        }
                    }
                }
                "online" => {
                    let r = mf::text(ui, "field:map:endpoint", "Server", &mut app.map.prefs.endpoint, "");
                    if r.has_focus() {
                        app.text_focus = true;
                    }
                    if r.lost_focus() {
                        app.map.save();
                    }
                    let mut consent = app.map.prefs.online_consent;
                    if mf::check(ui, &mut consent, "Allow sending photo positions and searches to this server").changed() {
                        let _ = app.run("map.geocoder", json!({"consent": consent}));
                    }
                    mf::note(ui, &format!("{} {}", tr("At most one request per second."), lcc_geo::geocode::NOMINATIM_ATTRIBUTION));
                }
                _ => {}
            }
        });
        let busy = app.map.jobs.iter().any(|j| matches!(j, Job::Geocode(_)));
        let can = app.map.prefs.geocoder != "off" && !app.session.selection.ids.is_empty() && !busy;
        if mf::keys(ui, "", &[Key::new("Look Up Selected Photos", "button:map:lookUp").when(can)]).is_some() {
            match app.run("map.lookup", json!({})) {
                Ok(v) if v.get("pending").is_some() => app.toast(ui.ctx(), tr("Looking up locations…")),
                Ok(v) => app.toast(ui.ctx(), crate::i18n::tr_format!("Filled the location of {n} photos", n = v["found"].as_u64().unwrap_or(0))),
                Err(e) => app.toast_error(ui.ctx(), e),
            }
        }
    });
}
