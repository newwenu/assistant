// 参考: docs/store/I86-orb-engine-driven-geometry-spec.md §4.2 / §5.1 — 球尺寸派生单点

use crate::constant::{ORB_BALL_LONG_EDGE, ORB_BALL_MIN_SHORT_EDGE};

const MAX_ARTBOARD_EDGE: f64 = 8192.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BallSize {
    pub width: u32,
    pub height: u32,
}

fn valid_artboard_edge(value: f64) -> bool {
    value.is_finite() && value > 0.0 && value <= MAX_ARTBOARD_EDGE
}

pub fn derive_ball_size(artboard_w: f64, artboard_h: f64) -> Option<BallSize> {
    if !valid_artboard_edge(artboard_w) || !valid_artboard_edge(artboard_h) {
        return None;
    }

    let long = ORB_BALL_LONG_EDGE as f64;
    let ratio = artboard_w / artboard_h;
    let (mut ball_w, mut ball_h) = if ratio >= 1.0 {
        (ORB_BALL_LONG_EDGE, (long / ratio).round() as u32)
    } else {
        ((long * ratio).round() as u32, ORB_BALL_LONG_EDGE)
    };

    if ball_w.min(ball_h) < ORB_BALL_MIN_SHORT_EDGE {
        if ball_w < ball_h {
            ball_w = ORB_BALL_MIN_SHORT_EDGE;
        } else {
            ball_h = ORB_BALL_MIN_SHORT_EDGE;
        }
    }

    Some(BallSize {
        width: ball_w,
        height: ball_h,
    })
}

pub fn window_size(ball: BallSize, inset: u32) -> (u32, u32) {
    (ball.width + 2 * inset, ball.height + 2 * inset)
}

pub fn keep_center(
    old_x: i32,
    old_y: i32,
    old_w: u32,
    old_h: u32,
    new_w: u32,
    new_h: u32,
) -> (i32, i32) {
    let delta_w = new_w as i64 - old_w as i64;
    let delta_h = new_h as i64 - old_h as i64;
    let new_x = old_x as i64 - (delta_w as f64 / 2.0).round() as i64;
    let new_y = old_y as i64 - (delta_h as f64 / 2.0).round() as i64;
    (new_x as i32, new_y as i32)
}

pub fn ball_from_window(window_w: u32, window_h: u32, inset: u32) -> BallSize {
    let chrome = 2 * inset;
    BallSize {
        width: window_w.saturating_sub(chrome),
        height: window_h.saturating_sub(chrome),
    }
}
