use serde::{Deserialize, Serialize};

use super::ball_geometry::{self, BallSize};
use super::conf_group::{ConfGroup, LoadPolicy};
use super::constant::{ORB_BALL_LONG_EDGE, ORB_BALL_MIN_SHORT_EDGE, ORB_CHROME_INSET};

fn default_idle_opacity() -> u8 {
    85
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct OrbConf {
    pub click_through: bool,
    pub always_on_top: bool,
    pub opacity_percent: u8,
    pub hide_on_pointer_hover: bool,
    pub hover_delay_ms: u64,
    #[serde(default = "default_idle_opacity")]
    pub idle_opacity_percent: u8,
    #[serde(default)]
    pub position_x: Option<i32>,
    #[serde(default)]
    pub position_y: Option<i32>,
    #[serde(default)]
    pub ball_width: Option<u32>,
    #[serde(default)]
    pub ball_height: Option<u32>,
}

impl OrbConf {
    pub fn new() -> Self {
        Self {
            click_through: false,
            always_on_top: true,
            opacity_percent: 100,
            hide_on_pointer_hover: false,
            hover_delay_ms: 0,
            idle_opacity_percent: 85,
            position_x: None,
            position_y: None,
            ball_width: None,
            ball_height: None,
        }
    }

    /// 建窗 / 复位用的窗口逻辑尺寸：conf 有效则用，否则正方形兜底。
    pub fn ball_window_logical(&self) -> (u32, u32) {
        let fallback = (
            ORB_BALL_LONG_EDGE + 2 * ORB_CHROME_INSET,
            ORB_BALL_LONG_EDGE + 2 * ORB_CHROME_INSET,
        );
        match (self.ball_width, self.ball_height) {
            (Some(w), Some(h))
                if (ORB_BALL_MIN_SHORT_EDGE..=ORB_BALL_LONG_EDGE).contains(&w)
                    && (ORB_BALL_MIN_SHORT_EDGE..=ORB_BALL_LONG_EDGE).contains(&h) =>
            {
                ball_geometry::window_size(
                    BallSize {
                        width: w,
                        height: h,
                    },
                    ORB_CHROME_INSET,
                )
            }
            _ => fallback,
        }
    }
}

impl ConfGroup for OrbConf {
    const GROUP: &'static str = "orb";
    const LOG_TAG: &'static str = "OrbConf";
    const FILE_NAME: &'static str = "orb-config.json";
    const LOAD_POLICY: LoadPolicy = LoadPolicy::Lenient;

    /// 球体尺寸由 `apply_orb_artboard_size` 从画板派生，不接受设置页补丁。
    const COMMAND_ONLY_KEYS: &'static [&'static str] = &["ball_width", "ball_height"];

    fn validate(&self) -> Result<(), String> {
        if self.opacity_percent < 10 || self.opacity_percent > 100 {
            return Err(format!(
                "opacity_percent must be 10-100, got {}",
                self.opacity_percent
            ));
        }
        if self.idle_opacity_percent < 10 || self.idle_opacity_percent > 100 {
            return Err(format!(
                "idle_opacity_percent must be 10-100, got {}",
                self.idle_opacity_percent
            ));
        }
        if self.hover_delay_ms > 5000 {
            return Err(format!(
                "hover_delay_ms must be 0-5000, got {}",
                self.hover_delay_ms
            ));
        }
        Ok(())
    }
}

crate::conf_group_shims!(OrbConf);

impl Default for OrbConf {
    fn default() -> Self {
        Self::new()
    }
}
