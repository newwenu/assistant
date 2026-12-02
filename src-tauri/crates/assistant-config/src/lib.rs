pub mod app_conf;
pub mod atomic_write;
pub mod ball_geometry;
pub mod conf_group;
pub mod conf_lock;
pub mod constant;
pub mod ext_conf;
pub mod json_config;
pub mod mascot_conf;
pub mod orb_conf;
pub mod shortcut;
pub mod window_spec;

pub use conf_group::{
    apply_patch, apply_patch_at, update_group, update_group_at, ConfGroup, LoadPolicy, UpdateError,
};
pub use conf_lock::lock_group;
mod dto_bridge;
