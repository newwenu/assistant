use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use log::error;
use mouse_position::mouse_position::Mouse;
use tauri::{command, AppHandle, LogicalSize, PhysicalPosition};

use crate::protocol::{MousePositionDto, OrbBallGeometryDto, ScreenRectDto, ScreenSizeDto};
use assistant_config::{
    ball_geometry::{self, BallSize},
    constant::{
        ORB_BALL_LONG_EDGE, ORB_CHROME_INSET, ORB_EXPANDED_WINDOW_HEIGHT,
        ORB_EXPANDED_WINDOW_WIDTH, ORB_SNAP_ANIMATION_MS, WINDOW_EDGE_BUFFER, WINDOW_ORB,
    },
    orb_conf::OrbConf,
    update_group,
};
use assistant_orb::placement;

pub(crate) static ORB_CLICK_THROUGH: AtomicBool = AtomicBool::new(false);
static ORB_SNAP_CANCEL: AtomicBool = AtomicBool::new(false);

#[command]
pub fn get_mouse_position() -> Option<MousePositionDto> {
    let position = Mouse::get_mouse_position();
    match position {
        Mouse::Position { x, y } => Some(MousePositionDto {
            client_x: x,
            client_y: y,
        }),
        Mouse::Error => {
            error!("Error getting mouse position");
            None
        }
    }
}

#[command]
pub fn toggle_orb_visibility(app: AppHandle) -> Result<(), String> {
    let dirs = crate::boot::dirs(&app).map_err(|e| e.to_string())?;
    crate::window::toggle(&app, WINDOW_ORB, &dirs)
}

#[command]
pub fn set_orb_click_through(app: AppHandle, enabled: bool) -> Result<(), String> {
    if ORB_CLICK_THROUGH.load(Ordering::Acquire) == enabled {
        return Ok(());
    }
    let window = crate::window::get_or_error(&app, WINDOW_ORB)?;
    window
        .set_ignore_cursor_events(enabled)
        .map_err(|e| e.to_string())?;
    ORB_CLICK_THROUGH.store(enabled, Ordering::Release);
    log::debug!("Orb click-through set to {}", enabled);
    Ok(())
}

/// 穿透镜像的只读视图：截图会话快照/恢复必须与窗口 API 保持同步（F45）。
pub(crate) fn orb_click_through() -> bool {
    ORB_CLICK_THROUGH.load(Ordering::Acquire)
}

pub(crate) fn apply_orb_click_through(app: &AppHandle, enabled: bool) -> Result<(), String> {
    if ORB_CLICK_THROUGH.load(Ordering::Acquire) == enabled {
        return Ok(());
    }
    let window = crate::window::get_or_error(app, WINDOW_ORB)?;
    window
        .set_ignore_cursor_events(enabled)
        .map_err(|e| e.to_string())?;
    ORB_CLICK_THROUGH.store(enabled, Ordering::Release);
    Ok(())
}

#[command]
pub fn get_screen_size(
    app: AppHandle,
    center_x: f64,
    center_y: f64,
    scale_factor: f64,
) -> ScreenSizeDto {
    let cx_phys = center_x * scale_factor;
    let cy_phys = center_y * scale_factor;
    let screens = placement::get_available_screens(&app);
    let point = placement::WindowBounds::new(cx_phys as i32, cy_phys as i32, 0, 0);
    let rect = match placement::nearest_screen(&screens, point) {
        Some(s) => ScreenRectDto {
            x: s.x,
            y: s.y,
            width: s.width,
            height: s.height,
        },
        None => ScreenRectDto {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        },
    };
    ScreenSizeDto { screen: rect }
}

#[command]
pub fn snap_orb_to_screen(app: AppHandle) -> Result<(), String> {
    if crate::screenshot::is_active() {
        return Ok(());
    }
    let window = crate::window::get_or_error(&app, WINDOW_ORB)?;
    let pos = window.outer_position().map_err(|e| e.to_string())?;
    let size = window.outer_size().map_err(|e| e.to_string())?;

    let screens = placement::get_available_screens(&app);
    let Some(target) = placement::ensure_orb_on_screen(
        &screens,
        placement::OrbWindowBox::uniform(pos.x, pos.y, size.width, size.height),
        ORB_CHROME_INSET,
    ) else {
        if let Err(e) = save_orb_position_sync(&app) {
            log::warn!("save orb position (off-screen) failed: {e}");
        }
        return Ok(());
    };

    if target.x == pos.x && target.y == pos.y {
        if let Err(e) = save_orb_position_sync(&app) {
            log::warn!("save orb position (unchanged) failed: {e}");
        }
        return Ok(());
    }

    if let Err(e) = window.set_position(PhysicalPosition::new(target.x, target.y)) {
        log::warn!("set orb position failed: {e}");
    }
    if let Err(e) = save_orb_position_sync(&app) {
        log::warn!("save orb position failed: {e}");
    }
    Ok(())
}

const ORB_MAX_COLLAPSED_ENVELOPE: u32 = ORB_BALL_LONG_EDGE + 2 * ORB_CHROME_INSET;

fn derive_orb_geometry(artboard_w: f64, artboard_h: f64) -> Result<(BallSize, (u32, u32)), String> {
    let ball = ball_geometry::derive_ball_size(artboard_w, artboard_h)
        .ok_or_else(|| format!("invalid orb artboard size: {artboard_w}x{artboard_h}"))?;
    Ok((ball, ball_geometry::window_size(ball, ORB_CHROME_INSET)))
}

fn is_orb_expanded(inner_w: u32, inner_h: u32, scale: f64) -> bool {
    let limit = (ORB_MAX_COLLAPSED_ENVELOPE as f64 * scale).round() as u32;
    inner_w > limit || inner_h > limit
}

fn size_matches_window(
    inner_w: u32,
    inner_h: u32,
    logical_w: u32,
    logical_h: u32,
    scale: f64,
) -> bool {
    inner_w == (logical_w as f64 * scale).round() as u32
        && inner_h == (logical_h as f64 * scale).round() as u32
}

fn geometry_dto(ball: BallSize, window: (u32, u32), applied: bool) -> OrbBallGeometryDto {
    OrbBallGeometryDto {
        ball_width: ball.width,
        ball_height: ball.height,
        window_width: window.0,
        window_height: window.1,
        applied,
    }
}

fn conf_geometry(conf: &OrbConf) -> OrbBallGeometryDto {
    let window = conf.ball_window_logical();
    let ball = ball_geometry::ball_from_window(window.0, window.1, ORB_CHROME_INSET);
    geometry_dto(ball, window, false)
}

#[command]
pub fn apply_orb_artboard_size(
    app: AppHandle,
    artboard_width: f64,
    artboard_height: f64,
) -> Result<OrbBallGeometryDto, String> {
    let (ball, window) = derive_orb_geometry(artboard_width, artboard_height)?;

    if crate::screenshot::is_active() {
        let conf = OrbConf::load().map_err(|e| e.to_string())?;
        return Ok(conf_geometry(&conf));
    }

    let orb = crate::window::get_or_error(&app, WINDOW_ORB)?;
    let scale = orb.scale_factor().map_err(|e| e.to_string())?;
    if scale <= 0.0 {
        return Err("orb window scale factor is non-positive".to_string());
    }
    let inner = orb.inner_size().map_err(|e| e.to_string())?;

    if is_orb_expanded(inner.width, inner.height, scale) {
        update_group::<OrbConf, ()>(|conf| {
            if conf.ball_width == Some(ball.width) && conf.ball_height == Some(ball.height) {
                return Ok(((), false));
            }
            conf.ball_width = Some(ball.width);
            conf.ball_height = Some(ball.height);
            Ok(((), true))
        })
        .map_err(|e| e.to_string())?;
        return Ok(geometry_dto(ball, window, false));
    }

    if size_matches_window(inner.width, inner.height, window.0, window.1, scale) {
        return Ok(geometry_dto(ball, window, false));
    }

    let pos = orb.outer_position().map_err(|e| e.to_string())?;
    let size = orb.outer_size().map_err(|e| e.to_string())?;
    let phys_w = (window.0 as f64 * scale).round() as u32;
    let phys_h = (window.1 as f64 * scale).round() as u32;
    let (new_x, new_y) =
        ball_geometry::keep_center(pos.x, pos.y, size.width, size.height, phys_w, phys_h);

    orb.set_position(PhysicalPosition::new(new_x, new_y))
        .map_err(|e| e.to_string())?;
    orb.set_size(LogicalSize::new(window.0 as f64, window.1 as f64))
        .map_err(|e| e.to_string())?;

    let screens = placement::get_available_screens(&app);
    if let Some(target) = placement::ensure_orb_on_screen(
        &screens,
        placement::OrbWindowBox::uniform(new_x, new_y, phys_w, phys_h),
        ORB_CHROME_INSET,
    ) {
        orb.set_position(PhysicalPosition::new(target.x, target.y))
            .map_err(|e| e.to_string())?;
    }

    let final_pos = orb.outer_position().map_err(|e| e.to_string())?;
    update_group::<OrbConf, ()>(|conf| {
        conf.ball_width = Some(ball.width);
        conf.ball_height = Some(ball.height);
        conf.position_x = Some(final_pos.x);
        conf.position_y = Some(final_pos.y);
        Ok(((), true))
    })
    .map_err(|e| e.to_string())?;

    Ok(geometry_dto(ball, window, true))
}

#[command]
pub fn cancel_orb_snap() {
    ORB_SNAP_CANCEL.store(true, Ordering::Release);
}

#[command]
pub fn snap_orb_to_edge(app: AppHandle) -> Result<(), String> {
    ORB_SNAP_CANCEL.store(true, Ordering::Release);

    if crate::screenshot::is_active() {
        return Ok(());
    }

    let window = crate::window::get_or_error(&app, WINDOW_ORB)?;
    let size = window.outer_size().map_err(|e| e.to_string())?;

    if size.width >= ORB_EXPANDED_WINDOW_WIDTH || size.height >= ORB_EXPANDED_WINDOW_HEIGHT {
        return Ok(());
    }

    let pos = window.outer_position().map_err(|e| e.to_string())?;

    let screens = placement::get_available_screens(&app);
    let bounds = placement::WindowBounds::new(pos.x, pos.y, size.width, size.height);
    let target = placement::snap_orb_to_edge(&screens, bounds, WINDOW_EDGE_BUFFER as i32);

    if target.x == bounds.x && target.y == bounds.y {
        if let Err(e) = save_orb_position_sync(&app) {
            log::warn!("snap_orb_to_edge: save orb position (unchanged) failed: {e}");
        }
        return Ok(());
    }

    ORB_SNAP_CANCEL.store(false, Ordering::Release);

    let start_x = bounds.x as f64;
    let start_y = bounds.y as f64;
    let end_x = target.x as f64;
    let end_y = target.y as f64;
    let duration = Duration::from_millis(ORB_SNAP_ANIMATION_MS);
    let step = Duration::from_millis(16);

    std::thread::spawn(move || {
        let start = Instant::now();
        let mut cancelled = false;
        let mut position_error: Option<String> = None;
        loop {
            if ORB_SNAP_CANCEL.load(Ordering::Acquire) {
                cancelled = true;
                break;
            }
            std::thread::sleep(step);
            let elapsed = start.elapsed();
            if elapsed >= duration {
                if let Err(e) = window.set_position(PhysicalPosition::new(target.x, target.y)) {
                    position_error = Some(e.to_string());
                }
                break;
            }
            let dur_secs = duration.as_secs_f64();
            let t = if dur_secs > 0.0 {
                elapsed.as_secs_f64() / dur_secs
            } else {
                1.0
            };
            let t = 1.0 - (1.0 - t).powi(3);
            let x = (start_x + (end_x - start_x) * t).round() as i32;
            let y = (start_y + (end_y - start_y) * t).round() as i32;
            if let Err(e) = window.set_position(PhysicalPosition::new(x, y)) {
                position_error = Some(e.to_string());
            }
        }
        if let Some(e) = position_error {
            log::warn!("snap_orb_to_edge: set position failed: {e}");
        }
        if !cancelled && !crate::screenshot::is_active() {
            if let Ok(pos) = window.outer_position() {
                if let Err(e) = update_group::<OrbConf, ()>(|conf| {
                    if conf.position_x == Some(pos.x) && conf.position_y == Some(pos.y) {
                        return Ok(((), false));
                    }
                    conf.position_x = Some(pos.x);
                    conf.position_y = Some(pos.y);
                    Ok(((), true))
                }) {
                    log::warn!("snap_orb_to_edge: save orb position failed: {e}");
                }
            }
        }
    });

    Ok(())
}

fn save_orb_position_sync(app: &AppHandle) -> Result<(), String> {
    if crate::screenshot::is_active() {
        return Ok(());
    }
    let window = crate::window::get_or_error(app, WINDOW_ORB)?;
    let pos = window.outer_position().map_err(|e| e.to_string())?;
    update_group::<OrbConf, ()>(|conf| {
        if conf.position_x == Some(pos.x) && conf.position_y == Some(pos.y) {
            return Ok(((), false));
        }
        conf.position_x = Some(pos.x);
        conf.position_y = Some(pos.y);
        Ok(((), true))
    })
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derive_geometry_widens_long_edge() {
        let (ball, window) = derive_orb_geometry(100.0, 50.0).expect("valid artboard");
        assert_eq!(
            ball,
            BallSize {
                width: 84,
                height: 42
            }
        );
        assert_eq!(window, (88, 46));
    }

    #[test]
    fn derive_geometry_keeps_tall_edge() {
        let (ball, window) = derive_orb_geometry(50.0, 100.0).expect("valid artboard");
        assert_eq!(
            ball,
            BallSize {
                width: 42,
                height: 84
            }
        );
        assert_eq!(window, (46, 88));
    }

    #[test]
    fn derive_geometry_clamps_short_edge() {
        let (ball, window) = derive_orb_geometry(10.0, 100.0).expect("valid artboard");
        assert_eq!(
            ball,
            BallSize {
                width: 24,
                height: 84
            }
        );
        assert_eq!(window, (28, 88));
    }

    #[test]
    fn derive_geometry_rejects_invalid_artboard() {
        assert!(derive_orb_geometry(0.0, 100.0).is_err());
        assert!(derive_orb_geometry(100.0, f64::NAN).is_err());
        assert!(derive_orb_geometry(9000.0, 100.0).is_err());
    }

    #[test]
    fn expanded_detection_uses_collapsed_envelope() {
        assert!(!is_orb_expanded(88, 88, 1.0));
        assert!(!is_orb_expanded(28, 88, 1.0));
        assert!(is_orb_expanded(89, 88, 1.0));
        assert!(is_orb_expanded(88, 89, 1.0));
        assert!(is_orb_expanded(2520, 1680, 1.0));
        assert!(!is_orb_expanded(132, 132, 1.5));
        assert!(is_orb_expanded(2520, 1680, 1.5));
    }

    #[test]
    fn size_match_rounds_physical_size() {
        assert!(size_matches_window(88, 88, 88, 88, 1.0));
        assert!(size_matches_window(132, 132, 88, 88, 1.5));
        assert!(!size_matches_window(89, 88, 88, 88, 1.0));
        assert!(!size_matches_window(88, 88, 72, 88, 1.0));
    }

    #[test]
    fn conf_geometry_falls_back_to_square() {
        let dto = conf_geometry(&OrbConf::default());
        assert_eq!(dto.ball_width, 84);
        assert_eq!(dto.ball_height, 84);
        assert_eq!(dto.window_width, 88);
        assert_eq!(dto.window_height, 88);
        assert!(!dto.applied);
    }
}
