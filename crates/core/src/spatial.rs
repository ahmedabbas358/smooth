//! Spatial desktop control: futuristic window snap zones, multi-window tiling layouts,
//! and one-click workspace scenes. Pure geometry with zero Win32 dependencies.
use crate::{rect, Rect};
use serde::{Deserialize, Serialize};

/// Persistent configuration for the 2050 Spatial Desktop Control Deck:
/// includes a master collective toggle (`enabled`) and granular per-feature toggles.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpatialCfg {
    /// Master collective switch for the entire 2050 Spatial Control Deck suite.
    pub enabled: bool,
    /// Allow pinning any Windows app above all other windows (`WS_EX_TOPMOST`).
    pub window_pin: bool,
    /// Allow setting live glass opacity on any Windows app (`WS_EX_LAYERED`).
    pub window_opacity: bool,
    /// Show precision snap zones (halves, thirds, quarters, center focus).
    pub snap_zones: bool,
    /// Enable multi-window spatial tiling (Master-Stack, Grid, Columns, Focus Stage) & Undo.
    pub tiling: bool,
    /// Enable one-click workspace scenes (Coding, Deep Focus, Cinema, Presentation, Balanced).
    pub scenes: bool,
    /// Enable instant desktop icons show/hide toggle.
    pub desktop_icons: bool,
    /// Enable one-click Zen Focus Mode.
    pub zen_mode: bool,
    /// Enable instant Turn Off Display (monitor sleep).
    pub display_sleep: bool,
    /// Inject quick 2050 window controls into taskbar right-click window menus.
    pub window_menu_tools: bool,
    /// Uniform breathing gap (in physical pixels) between snapped/tiled windows (`0..=24`).
    pub gap: f32,
    /// Default quick glass opacity percentage (`50..=95`) used by window context menus.
    pub default_opacity: u8,
}

impl Default for SpatialCfg {
    fn default() -> Self {
        Self {
            enabled: true,
            window_pin: true,
            window_opacity: true,
            snap_zones: true,
            tiling: true,
            scenes: true,
            desktop_icons: true,
            zen_mode: true,
            display_sleep: true,
            window_menu_tools: true,
            gap: 8.0,
            default_opacity: 80,
        }
    }
}

impl SpatialCfg {
    pub fn repair(&mut self) {
        self.gap = if self.gap.is_finite() { self.gap.clamp(0.0, 24.0).round() } else { 8.0 };
        self.default_opacity = self.default_opacity.clamp(50, 95);
    }

    /// Collective control: enables or disables every individual 2050 feature together.
    pub fn set_all_features(&mut self, on: bool) {
        self.enabled = on;
        self.window_pin = on;
        self.window_opacity = on;
        self.snap_zones = on;
        self.tiling = on;
        self.scenes = on;
        self.desktop_icons = on;
        self.zen_mode = on;
        self.display_sleep = on;
        self.window_menu_tools = on;
    }

    /// Number of enabled individual features (out of 9).
    pub fn enabled_feature_count(&self) -> usize {
        if !self.enabled {
            return 0;
        }
        [self.window_pin, self.window_opacity, self.snap_zones, self.tiling, self.scenes, self.desktop_icons, self.zen_mode, self.display_sleep, self.window_menu_tools]
            .into_iter()
            .filter(|&b| b)
            .count()
    }
}

/// Precision snap zones for the active window on the current monitor's work area.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SnapZone {
    LeftHalf,
    RightHalf,
    TopHalf,
    BottomHalf,
    /// Iconic centered focus stage (74% × 84% of the monitor).
    CenterFocus,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    LeftTwoThirds,
    RightThird,
    Maximize,
}

impl SnapZone {
    pub const fn label(self) -> &'static str {
        match self {
            SnapZone::LeftHalf => "Left half",
            SnapZone::RightHalf => "Right half",
            SnapZone::TopHalf => "Top half",
            SnapZone::BottomHalf => "Bottom half",
            SnapZone::CenterFocus => "Center focus",
            SnapZone::TopLeft => "Top left",
            SnapZone::TopRight => "Top right",
            SnapZone::BottomLeft => "Bottom left",
            SnapZone::BottomRight => "Bottom right",
            SnapZone::LeftTwoThirds => "Left 2/3",
            SnapZone::RightThird => "Right 1/3",
            SnapZone::Maximize => "Fill screen",
        }
    }
}

/// Multi-window spatial tiling algorithms for all visible windows on a monitor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TileLayout {
    /// Master window (60%) on the leading side + stacked secondary windows on the trailing side.
    MasterStack,
    /// Balanced rows × columns grid with crisp uniform gaps.
    Grid,
    /// Equal side-by-side vertical columns.
    Columns,
    /// Centers the active window (78% × 86%) and minimizes background distractions.
    FocusStage,
}

impl TileLayout {
    pub const ALL: [TileLayout; 4] = [TileLayout::MasterStack, TileLayout::Grid, TileLayout::Columns, TileLayout::FocusStage];

    pub const fn label(self) -> &'static str {
        match self {
            TileLayout::MasterStack => "Master & Stack",
            TileLayout::Grid => "Smart Grid",
            TileLayout::Columns => "Columns",
            TileLayout::FocusStage => "Focus Stage",
        }
    }
}

/// One-click desktop environment scenes that coordinate widgets, Quiet/DND, icons, and focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WorkspaceScene {
    Coding,
    Focus,
    Cinema,
    Presentation,
    Balanced,
}

impl WorkspaceScene {
    pub const ALL: [WorkspaceScene; 5] = [WorkspaceScene::Coding, WorkspaceScene::Focus, WorkspaceScene::Cinema, WorkspaceScene::Presentation, WorkspaceScene::Balanced];

    pub const fn label(self) -> &'static str {
        match self {
            WorkspaceScene::Coding => "Coding",
            WorkspaceScene::Focus => "Deep Focus",
            WorkspaceScene::Cinema => "Cinema",
            WorkspaceScene::Presentation => "Presentation",
            WorkspaceScene::Balanced => "Balanced",
        }
    }

    pub const fn subtitle(self) -> &'static str {
        match self {
            WorkspaceScene::Coding => "Dev & AI widgets · Master-Stack tiling",
            WorkspaceScene::Focus => "Quiet on · Center focus · Minimal widgets",
            WorkspaceScene::Cinema => "Clean desktop · Icons & widgets hidden",
            WorkspaceScene::Presentation => "Quiet on · Icons hidden · Keep awake",
            WorkspaceScene::Balanced => "Windows Pro widgets · Icons shown",
        }
    }

    pub const fn widget_preset(self) -> crate::widgets::WidgetPreset {
        use crate::widgets::WidgetPreset;
        match self {
            WorkspaceScene::Coding => WidgetPreset::DeveloperAi,
            WorkspaceScene::Focus => WidgetPreset::Minimal,
            WorkspaceScene::Cinema => WidgetPreset::Off,
            WorkspaceScene::Presentation => WidgetPreset::Off,
            WorkspaceScene::Balanced => WidgetPreset::WindowsPro,
        }
    }
}

/// Clamps user-facing window opacity percentage to a safe visible range (`35..=100`).
pub fn clamp_opacity_pct(pct: u8) -> u8 {
    pct.clamp(35, 100)
}

/// Converts a percentage (`35..=100`) to a Win32 `SetLayeredWindowAttributes` byte alpha (`89..=255`).
pub fn opacity_to_alpha(pct: u8) -> u8 {
    let clamped = clamp_opacity_pct(pct);
    ((clamped as f32 / 100.0) * 255.0).round().clamp(89.0, 255.0) as u8
}

/// Computes the target pixel rectangle for snapping one window inside `work` with outer/inner `gap`.
pub fn snap_rect(work: Rect, zone: SnapZone, gap: f32) -> Rect {
    let g = gap.clamp(0.0, 24.0);
    let inner = rect(work.x + g, work.y + g, (work.w - g * 2.0).max(200.0), (work.h - g * 2.0).max(160.0));
    let half_w = ((inner.w - g) / 2.0).floor();
    let half_h = ((inner.h - g) / 2.0).floor();
    let right_x = inner.x + half_w + g;
    let right_w = (inner.right() - right_x).max(160.0);
    let bot_y = inner.y + half_h + g;
    let bot_h = (inner.bottom() - bot_y).max(140.0);

    match zone {
        SnapZone::LeftHalf => rect(inner.x, inner.y, half_w, inner.h),
        SnapZone::RightHalf => rect(right_x, inner.y, right_w, inner.h),
        SnapZone::TopHalf => rect(inner.x, inner.y, inner.w, half_h),
        SnapZone::BottomHalf => rect(inner.x, bot_y, inner.w, bot_h),
        SnapZone::CenterFocus => {
            let w = (inner.w * 0.74).round().clamp(420.0_f32.min(inner.w), inner.w);
            let h = (inner.h * 0.84).round().clamp(320.0_f32.min(inner.h), inner.h);
            rect((inner.x + (inner.w - w) / 2.0).round(), (inner.y + (inner.h - h) / 2.0).round(), w, h)
        }
        SnapZone::TopLeft => rect(inner.x, inner.y, half_w, half_h),
        SnapZone::TopRight => rect(right_x, inner.y, right_w, half_h),
        SnapZone::BottomLeft => rect(inner.x, bot_y, half_w, bot_h),
        SnapZone::BottomRight => rect(right_x, bot_y, right_w, bot_h),
        SnapZone::LeftTwoThirds => {
            let w = ((inner.w - g) * (2.0 / 3.0)).floor();
            rect(inner.x, inner.y, w, inner.h)
        }
        SnapZone::RightThird => {
            let lw = ((inner.w - g) * (2.0 / 3.0)).floor();
            let rx = inner.x + lw + g;
            rect(rx, inner.y, (inner.right() - rx).max(160.0), inner.h)
        }
        SnapZone::Maximize => inner,
    }
}

/// Computes target rectangles for `count` windows (index 0 is the active/master window).
/// `None` indicates the window should be minimized (used by `TileLayout::FocusStage`).
pub fn tile_rects(work: Rect, count: usize, layout: TileLayout, gap: f32, rtl: bool) -> Vec<Option<Rect>> {
    if count == 0 {
        return vec![];
    }
    let g = gap.clamp(0.0, 24.0);
    let inner = rect(work.x + g, work.y + g, (work.w - g * 2.0).max(200.0), (work.h - g * 2.0).max(160.0));

    match layout {
        TileLayout::FocusStage => {
            let w = (inner.w * 0.78).round().clamp(440.0_f32.min(inner.w), inner.w);
            let h = (inner.h * 0.86).round().clamp(340.0_f32.min(inner.h), inner.h);
            let stage = rect((inner.x + (inner.w - w) / 2.0).round(), (inner.y + (inner.h - h) / 2.0).round(), w, h);
            let mut out = Vec::with_capacity(count);
            out.push(Some(stage));
            out.resize(count, None);
            out
        }
        TileLayout::MasterStack => {
            if count == 1 {
                return vec![Some(inner)];
            }
            let master_w = ((inner.w - g) * 0.58).floor();
            let stack_w = (inner.w - g - master_w).max(180.0);
            let (mx, sx) = if rtl { (inner.x + stack_w + g, inner.x) } else { (inner.x, inner.x + master_w + g) };
            let mut out = Vec::with_capacity(count);
            out.push(Some(rect(mx, inner.y, master_w, inner.h)));
            let n = count - 1;
            let row_h = ((inner.h - g * (n.saturating_sub(1) as f32)) / n as f32).floor().max(100.0);
            for i in 0..n {
                let y = inner.y + i as f32 * (row_h + g);
                let h = if i + 1 == n { (inner.bottom() - y).max(100.0) } else { row_h };
                out.push(Some(rect(sx, y, stack_w, h)));
            }
            out
        }
        TileLayout::Columns => {
            let n = count;
            let col_w = ((inner.w - g * (n.saturating_sub(1) as f32)) / n as f32).floor().max(160.0);
            let mut out = Vec::with_capacity(n);
            for i in 0..n {
                let idx = if rtl { n - 1 - i } else { i };
                let x = inner.x + idx as f32 * (col_w + g);
                let w = if idx + 1 == n { (inner.right() - x).max(160.0) } else { col_w };
                out.push(Some(rect(x, inner.y, w, inner.h)));
            }
            out
        }
        TileLayout::Grid => {
            if count == 1 {
                return vec![Some(inner)];
            }
            let cols = (count as f32).sqrt().ceil() as usize;
            let rows = count.div_ceil(cols);
            let row_h = ((inner.h - g * (rows.saturating_sub(1) as f32)) / rows as f32).floor().max(120.0);
            let mut out = Vec::with_capacity(count);
            let mut idx = 0;
            for r in 0..rows {
                let rem = count - idx;
                let in_row = rem.min(cols);
                let y = inner.y + r as f32 * (row_h + g);
                let h = if r + 1 == rows { (inner.bottom() - y).max(120.0) } else { row_h };
                let col_w = ((inner.w - g * (in_row.saturating_sub(1) as f32)) / in_row as f32).floor().max(160.0);
                for c in 0..in_row {
                    let ci = if rtl { in_row - 1 - c } else { c };
                    let x = inner.x + ci as f32 * (col_w + g);
                    let w = if ci + 1 == in_row { (inner.right() - x).max(160.0) } else { col_w };
                    out.push(Some(rect(x, y, w, h)));
                    idx += 1;
                }
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlaps(a: Rect, b: Rect) -> bool {
        a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
    }

    #[test]
    fn all_snap_zones_stay_inside_work_area() {
        let work = rect(0.0, 0.0, 1920.0, 1020.0);
        let zones = [
            SnapZone::LeftHalf,
            SnapZone::RightHalf,
            SnapZone::TopHalf,
            SnapZone::BottomHalf,
            SnapZone::CenterFocus,
            SnapZone::TopLeft,
            SnapZone::TopRight,
            SnapZone::BottomLeft,
            SnapZone::BottomRight,
            SnapZone::LeftTwoThirds,
            SnapZone::RightThird,
            SnapZone::Maximize,
        ];
        for z in zones {
            let r = snap_rect(work, z, 8.0);
            assert!(r.x >= work.x && r.y >= work.y, "{z:?}: {r:?}");
            assert!(r.right() <= work.right() + 0.5 && r.bottom() <= work.bottom() + 0.5, "{z:?}: {r:?}");
            assert!(r.w >= 160.0 && r.h >= 140.0, "{z:?}: {r:?}");
        }
        assert!(!overlaps(snap_rect(work, SnapZone::LeftHalf, 8.0), snap_rect(work, SnapZone::RightHalf, 8.0)));
        assert!(!overlaps(snap_rect(work, SnapZone::LeftTwoThirds, 8.0), snap_rect(work, SnapZone::RightThird, 8.0)));
    }

    #[test]
    fn tiling_layouts_never_overlap_and_fit_work_area() {
        let work = rect(0.0, 0.0, 1920.0, 1020.0);
        for rtl in [false, true] {
            for layout in TileLayout::ALL {
                for count in 1..=6 {
                    let rects = tile_rects(work, count, layout, 8.0, rtl);
                    assert_eq!(rects.len(), count);
                    if layout == TileLayout::FocusStage {
                        assert!(rects[0].is_some());
                        assert!(rects[1..].iter().all(Option::is_none));
                    } else {
                        let visible: Vec<Rect> = rects.into_iter().map(Option::unwrap).collect();
                        for (i, a) in visible.iter().enumerate() {
                            assert!(a.x >= work.x && a.y >= work.y && a.right() <= work.right() + 1.0 && a.bottom() <= work.bottom() + 1.0);
                            for b in &visible[i + 1..] {
                                assert!(!overlaps(*a, *b), "{layout:?} n={count} rtl={rtl}: {a:?} overlaps {b:?}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn opacity_clamping_is_safe() {
        assert_eq!(clamp_opacity_pct(10), 35);
        assert_eq!(clamp_opacity_pct(100), 100);
        assert_eq!(opacity_to_alpha(100), 255);
        assert_eq!(opacity_to_alpha(50), 128);
    }

    #[test]
    fn spatial_cfg_collective_and_repair_work() {
        let mut cfg = SpatialCfg { gap: 99.0, default_opacity: 10, ..Default::default() };
        cfg.repair();
        assert_eq!(cfg.gap, 24.0);
        assert_eq!(cfg.default_opacity, 50);
        assert_eq!(cfg.enabled_feature_count(), 9);
        cfg.set_all_features(false);
        assert!(!cfg.enabled);
        assert_eq!(cfg.enabled_feature_count(), 0);
        cfg.set_all_features(true);
        assert!(cfg.enabled);
        assert_eq!(cfg.enabled_feature_count(), 9);
    }
}
