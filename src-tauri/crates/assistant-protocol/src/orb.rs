use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MousePositionDto {
    pub client_x: i32,
    pub client_y: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenSizeDto {
    pub screen: ScreenRectDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenRectDto {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// 收起态球体与窗口的实际几何（逻辑像素）。字段即后端认可后的结果。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrbBallGeometryDto {
    pub ball_width: u32,
    pub ball_height: u32,
    pub window_width: u32,
    pub window_height: u32,
    /// 是否已真实应用到窗口。`false` 表示几何已认可/落盘，但当前无法改窗（展开态 / 截图态）。
    pub applied: bool,
}
