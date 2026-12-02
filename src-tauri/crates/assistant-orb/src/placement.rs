use std::time::Duration;

use log::error;
use tauri::AppHandle;

use super::hover::ScreenBounds;

pub use super::geometry::{
    bounds_inside_screens, correction_for_screens, nearest_screen, snap_orb_to_edge,
    snap_to_nearest_screen, WindowBounds,
};

pub const PLACEMENT_SETTLE_DELAY: Duration = Duration::from_millis(1000);
pub const PLACEMENT_INSPECTION_INTERVAL: Duration = Duration::from_millis(800);

pub fn get_available_screens(app: &AppHandle) -> Vec<ScreenBounds> {
    let mut screens = Vec::new();
    match app.available_monitors() {
        Ok(monitors) => {
            for monitor in monitors {
                let pos = monitor.position();
                let size = monitor.size();
                screens.push(ScreenBounds {
                    x: pos.x,
                    y: pos.y,
                    width: size.width,
                    height: size.height,
                });
            }
        }
        Err(e) => {
            error!("Failed to get available monitors: {}", e);
        }
    }
    if screens.is_empty() {
        #[allow(clippy::collapsible_match)]
        if let Ok(primary) = app.primary_monitor() {
            if let Some(monitor) = primary {
                let pos = monitor.position();
                let size = monitor.size();
                screens.push(ScreenBounds {
                    x: pos.x,
                    y: pos.y,
                    width: size.width,
                    height: size.height,
                });
            }
        }
    }
    screens
}

/// 可用区右下角锚点（I47 §7.2）：在 `area` 内按 `margin` 内缩放置宽高为 `w` / `h` 的窗口。
pub fn anchor_bottom_right(area: &ScreenBounds, w: u32, h: u32, margin: i32) -> (i32, i32) {
    let x = area.x + area.width as i32 - w as i32 - margin;
    let y = area.y + area.height as i32 - h as i32 - margin;
    (x, y)
}

/// 主显示器可用区（I47 §7.2）：排除任务栏/程序坞。
///
/// 冷启动锚点用它而非整屏，否则边距小于任务栏高度时球会落进任务栏。
pub fn get_primary_work_area(app: &AppHandle) -> Option<ScreenBounds> {
    let monitor = app.primary_monitor().ok().flatten()?;
    let area = monitor.work_area();
    Some(ScreenBounds {
        x: area.position.x,
        y: area.position.y,
        width: area.size.width,
        height: area.size.height,
    })
}

/// 窗口与命中区几何（物理像素）：`w` / `h` 是 outer bounds，`hitbox_w` / `hitbox_h`
/// 是命中区（铺满窗口）。球体在命中区内居中，四周各留 `chrome_inset`，
/// 因此「是否在屏内」按命中区四周内缩 `chrome_inset` 后的视觉框判定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrbWindowBox {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub hitbox_w: u32,
    pub hitbox_h: u32,
}

impl OrbWindowBox {
    /// 命中区与窗口同尺寸的常见情形（球体无透明边距差异）。
    pub fn uniform(x: i32, y: i32, w: u32, h: u32) -> Self {
        Self {
            x,
            y,
            w,
            h,
            hitbox_w: w,
            hitbox_h: h,
        }
    }
}

pub fn ensure_orb_on_screen(
    screens: &[ScreenBounds],
    window: OrbWindowBox,
    chrome_inset: u32,
) -> Option<WindowBounds> {
    let visual_x = window.x + chrome_inset as i32;
    let visual_y = window.y + chrome_inset as i32;
    let visual_w = window.hitbox_w.saturating_sub(2 * chrome_inset);
    let visual_h = window.hitbox_h.saturating_sub(2 * chrome_inset);
    let visual_bounds = WindowBounds::new(visual_x, visual_y, visual_w, visual_h);
    if bounds_inside_screens(screens, visual_bounds) {
        return None;
    }
    let bounds = WindowBounds::new(window.x, window.y, window.w, window.h);
    Some(snap_to_nearest_screen(screens, bounds))
}
