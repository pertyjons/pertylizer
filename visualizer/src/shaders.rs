//! Embeds WESL and WGSL shaders into the binary via Bevy's `embedded_asset!`.
//!
//! Each shader is exposed at `embedded://pertylizer_visualizer/shaders/<filename>`.

use bevy::asset::embedded_asset;
use bevy::prelude::*;

pub struct EmbeddedShadersPlugin;

impl Plugin for EmbeddedShadersPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/cyber_wireframe.wesl");
        embedded_asset!(app, "shaders/ferrofluid_tendrils.wesl");
        embedded_asset!(app, "shaders/fft_terrain.wesl");
        embedded_asset!(app, "shaders/pulse_terrain.wesl");
        embedded_asset!(app, "shaders/reaction_diffusion_compute.wgsl");
        embedded_asset!(app, "shaders/reaction_diffusion_display.wesl");
        embedded_asset!(app, "shaders/spectral_aurora.wesl");
        embedded_asset!(app, "shaders/spectral_waterfall.wesl");
        embedded_asset!(app, "shaders/voronoi_shatter.wesl");
    }
}
