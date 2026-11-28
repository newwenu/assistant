pub mod app_conf;
pub mod atomic_write;
pub mod ball_geometry;
pub mod conf_group;
pub mod constant;
pub mod json_config;
pub mod mascot_conf;
pub mod orb_conf;
pub mod shortcut;
pub mod window_spec;

pub use conf_group::{apply_patch, ConfGroup, LoadPolicy};
mod dto_bridge;
