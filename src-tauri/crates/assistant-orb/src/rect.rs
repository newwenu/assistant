#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn clamp_to(self, screen: Rect) -> Self {
        let s_right = screen.x + screen.width as i32;
        let s_bottom = screen.y + screen.height as i32;
        let x = self
            .x
            .max(screen.x)
            .min(s_right.saturating_sub(self.width as i32))
            .max(0);
        let y = self
            .y
            .max(screen.y)
            .min(s_bottom.saturating_sub(self.height as i32))
            .max(0);
        Self { x, y, ..self }
    }
}

pub(crate) fn edges(rect: Rect) -> (i64, i64, i64, i64) {
    let left = i64::from(rect.x);
    let top = i64::from(rect.y);
    (
        left,
        top,
        left + i64::from(rect.width),
        top + i64::from(rect.height),
    )
}
