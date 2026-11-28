use assistant_config::ball_geometry::{
    ball_from_window, derive_ball_size, keep_center, window_size, BallSize,
};
use assistant_config::constant::{ORB_BALL_LONG_EDGE, ORB_CHROME_INSET};

fn ball(width: u32, height: u32) -> BallSize {
    BallSize { width, height }
}

#[test]
fn builtin_riv_derives_rect() {
    let size = derive_ball_size(504.0, 624.0).expect("valid artboard");
    assert_eq!(size, ball(68, 84));
    assert_eq!(window_size(size, ORB_CHROME_INSET), (72, 88));
}

#[test]
fn square_artboard_stays_square() {
    let size = derive_ball_size(512.0, 512.0).expect("valid artboard");
    assert_eq!(size, ball(84, 84));
    assert_eq!(window_size(size, ORB_CHROME_INSET), (88, 88));
}

#[test]
fn wide_artboard_clamps_short_edge() {
    let size = derive_ball_size(1000.0, 200.0).expect("valid artboard");
    assert_eq!(size, ball(84, 24));
    assert_eq!(window_size(size, ORB_CHROME_INSET), (88, 28));
}

#[test]
fn tall_artboard_clamps_short_edge() {
    let size = derive_ball_size(200.0, 1000.0).expect("valid artboard");
    assert_eq!(size, ball(24, 84));
    assert_eq!(window_size(size, ORB_CHROME_INSET), (28, 88));
}

#[test]
fn extreme_artboard_uses_min_short_edge() {
    let size = derive_ball_size(3000.0, 100.0).expect("valid artboard");
    assert_eq!(size, ball(84, 24));
}

#[test]
fn rejects_invalid_artboard_edges() {
    assert_eq!(derive_ball_size(0.0, 624.0), None);
    assert_eq!(derive_ball_size(-1.0, 624.0), None);
    assert_eq!(derive_ball_size(f64::NAN, 624.0), None);
    assert_eq!(derive_ball_size(f64::INFINITY, 624.0), None);
    assert_eq!(derive_ball_size(9000.0, 624.0), None);
    assert_eq!(derive_ball_size(504.0, 0.0), None);
}

#[test]
fn ball_from_window_reverses_inset() {
    assert_eq!(ball_from_window(72, 88, ORB_CHROME_INSET), ball(68, 84));
    assert_eq!(ball_from_window(88, 88, ORB_CHROME_INSET), ball(84, 84));
}

#[test]
fn keep_center_preserves_ball_center() {
    let old = (100, 200, 88, 88);
    let (new_x, new_y) = keep_center(100, 200, 88, 88, 72, 88);
    let old_cx = old.0 as f64 + old.2 as f64 / 2.0;
    let old_cy = old.1 as f64 + old.3 as f64 / 2.0;
    let new_cx = new_x as f64 + 72.0 / 2.0;
    let new_cy = new_y as f64 + 88.0 / 2.0;
    assert!((old_cx - new_cx).abs() <= 1.0);
    assert!((old_cy - new_cy).abs() <= 1.0);
}

#[test]
fn window_size_adds_inset_on_both_axes() {
    let size = ball(ORB_BALL_LONG_EDGE, ORB_BALL_LONG_EDGE);
    assert_eq!(window_size(size, ORB_CHROME_INSET), (88, 88));
}
