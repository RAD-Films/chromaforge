//! Stage 1 interface mockups: the Develop right panel in three looks, drawn by egui.
//!
//! [`style`] holds every number and colour, [`kit`] the parts, [`develop`] the screen and [`parts`]
//! the sheet of states. A, B and C differ only in their [`style::Style`] value.
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod develop;
pub mod grips;
pub mod handles;
pub mod icons;
pub mod kit;
pub mod paint;
pub mod parts;
pub mod render;
pub mod softpaint;
pub mod style;
