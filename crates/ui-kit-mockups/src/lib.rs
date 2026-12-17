//! Stage 1 interface mockups: the Develop right panel in three looks, drawn by egui.
//!
//! [`style`] holds every number and colour, [`kit`] the parts, [`develop`] the screen and [`parts`]
//! the sheet of states. A, B and C differ only in their [`style::Style`] value.
//!
//! The whole design in the approved style: [`full`] lists its pictures, [`sheets`] shows every part in
//! every condition, and [`left`], [`masks`] and [`remove`] hold the screens, built on [`panel`].
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod bars;
pub mod develop;
pub mod dialogs;
pub mod export;
pub mod film;
pub mod film_sheets;
pub mod forms;
pub mod frame;
pub mod full;
pub mod grips;
pub mod handles;
pub mod icons;
pub mod incoming;
pub mod kit;
pub mod left;
pub mod library;
pub mod manager;
pub mod masks;
pub mod paint;
pub mod panel;
pub mod parts;
pub mod photo;
pub mod pieces;
pub mod popups;
pub mod remove;
pub mod rename;
pub mod render;
pub mod settings;
pub mod sheets;
pub mod softpaint;
pub mod style;
pub mod window_sheet;
