//! Persistent desktop widgets: model, layout snapping, clamping, presets, and world clocks.
use crate::{rect, Rect};
use serde::{Deserialize, Serialize};

/// The kinds of persistent widgets that can live on the Windows desktop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetKind {
    /// Live clock, local date, secondary calendar, and configurable world clocks.
    Clock,
    /// CPU, RAM, GPU, disk, network telemetry + Smooth's own CPU/RAM pill + Trim button.
    System,
    /// Installed & running AI programs on the device, limits, quotas, local models, and agents.
    AiHub,
    /// Live weather, feels-like, air quality, and forecast strip.
    Weather,
    /// Now-playing media controls, cover art, progress bar, and live lyrics line.
    Media,
    /// Quick to-do checklist + Pomodoro / focus timer controls.
    Tasks,
    /// Customizable quick-launch grid for pinned apps, folders, and tools.
    Apps,
    /// Online hub: GitHub stats/streak, RSS headlines, market quotes, and website uptime pings.
    Online,
    /// Persistent desktop sticky note / scratchpad.
    Notes,
}

impl WidgetKind {
    pub const ALL: [WidgetKind; 9] =
        [WidgetKind::Clock, WidgetKind::System, WidgetKind::AiHub, WidgetKind::Weather, WidgetKind::Media, WidgetKind::Tasks, WidgetKind::Apps, WidgetKind::Online, WidgetKind::Notes];

    pub const fn default_id(self) -> &'static str {
        match self {
            WidgetKind::Clock => "clock",
            WidgetKind::System => "system",
            WidgetKind::AiHub => "ai_hub",
            WidgetKind::Weather => "weather",
            WidgetKind::Media => "media",
            WidgetKind::Tasks => "tasks",
            WidgetKind::Apps => "apps",
            WidgetKind::Online => "online",
            WidgetKind::Notes => "notes",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            WidgetKind::Clock => "Clock & World Time",
            WidgetKind::System => "System Monitor",
            WidgetKind::AiHub => "AI Command Center",
            WidgetKind::Weather => "Live Weather",
            WidgetKind::Media => "Media Controller",
            WidgetKind::Tasks => "Tasks & Focus",
            WidgetKind::Apps => "Quick Apps",
            WidgetKind::Online => "Online Hub",
            WidgetKind::Notes => "Quick Notes",
        }
    }

    /// Logical `(width, height)` for this widget at a given size preset.
    pub const fn dimensions(self, size: WidgetSize) -> (f32, f32) {
        match (self, size) {
            (WidgetKind::Clock, WidgetSize::Compact) => (230.0, 108.0),
            (WidgetKind::Clock, WidgetSize::Medium) => (296.0, 156.0),
            (WidgetKind::Clock, WidgetSize::Wide) => (372.0, 168.0),
            (WidgetKind::Clock, WidgetSize::Large) => (372.0, 224.0),

            (WidgetKind::System, WidgetSize::Compact) => (240.0, 132.0),
            (WidgetKind::System, WidgetSize::Medium) => (296.0, 196.0),
            (WidgetKind::System, WidgetSize::Wide) => (372.0, 206.0),
            (WidgetKind::System, WidgetSize::Large) => (372.0, 266.0),

            (WidgetKind::AiHub, WidgetSize::Compact) => (264.0, 156.0),
            (WidgetKind::AiHub, WidgetSize::Medium) => (296.0, 232.0),
            (WidgetKind::AiHub, WidgetSize::Wide) => (388.0, 248.0),
            (WidgetKind::AiHub, WidgetSize::Large) => (388.0, 324.0),

            (WidgetKind::Weather, WidgetSize::Compact) => (236.0, 118.0),
            (WidgetKind::Weather, WidgetSize::Medium) => (296.0, 168.0),
            (WidgetKind::Weather, WidgetSize::Wide) => (368.0, 184.0),
            (WidgetKind::Weather, WidgetSize::Large) => (368.0, 240.0),

            (WidgetKind::Media, WidgetSize::Compact) => (256.0, 112.0),
            (WidgetKind::Media, WidgetSize::Medium) => (296.0, 148.0),
            (WidgetKind::Media, WidgetSize::Wide) => (368.0, 156.0),
            (WidgetKind::Media, WidgetSize::Large) => (368.0, 204.0),

            (WidgetKind::Tasks, WidgetSize::Compact) => (248.0, 164.0),
            (WidgetKind::Tasks, WidgetSize::Medium) => (296.0, 224.0),
            (WidgetKind::Tasks, WidgetSize::Wide) => (368.0, 232.0),
            (WidgetKind::Tasks, WidgetSize::Large) => (368.0, 304.0),

            (WidgetKind::Apps, WidgetSize::Compact) => (248.0, 124.0),
            (WidgetKind::Apps, WidgetSize::Medium) => (296.0, 178.0),
            (WidgetKind::Apps, WidgetSize::Wide) => (376.0, 188.0),
            (WidgetKind::Apps, WidgetSize::Large) => (376.0, 248.0),

            (WidgetKind::Online, WidgetSize::Compact) => (264.0, 152.0),
            (WidgetKind::Online, WidgetSize::Medium) => (296.0, 220.0),
            (WidgetKind::Online, WidgetSize::Wide) => (388.0, 240.0),
            (WidgetKind::Online, WidgetSize::Large) => (388.0, 312.0),

            (WidgetKind::Notes, WidgetSize::Compact) => (240.0, 144.0),
            (WidgetKind::Notes, WidgetSize::Medium) => (296.0, 192.0),
            (WidgetKind::Notes, WidgetSize::Wide) => (368.0, 208.0),
            (WidgetKind::Notes, WidgetSize::Large) => (368.0, 276.0),
        }
    }

    pub const fn min_size(self) -> (f32, f32) {
        (210.0, 100.0)
    }

    pub const fn max_size(self) -> (f32, f32) {
        (560.0, 460.0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetSize {
    Compact,
    #[default]
    Medium,
    Wide,
    Large,
}

impl WidgetSize {
    pub const fn next(self) -> Self {
        match self {
            WidgetSize::Compact => WidgetSize::Medium,
            WidgetSize::Medium => WidgetSize::Wide,
            WidgetSize::Wide => WidgetSize::Large,
            WidgetSize::Large => WidgetSize::Compact,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetLayer {
    /// Pinned cleanly to the desktop behind normal application windows.
    #[default]
    Desktop,
    /// Floats above normal windows (Always on Top).
    Top,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetStyle {
    #[default]
    Glass,
    Frosted,
    Solid,
    Minimal,
}

/// Curated desktop widget workspace presets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidgetPreset {
    /// Clean Windows Pro desktop: Clock + System Monitor + AI Command Center on the right side.
    WindowsPro,
    /// Developer & AI workstation: AI Command Center + System Monitor + Online Hub + Tasks.
    DeveloperAi,
    /// Minimal desktop: Compact Clock + Live Weather only.
    Minimal,
    /// Productivity board: Clock + Tasks + Quick Notes + Media + Quick Apps.
    Productivity,
    /// Disable all desktop widgets.
    Off,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorldClock {
    pub label: String,
    /// Offset from UTC in minutes (e.g. +180 for UTC+3, -300 for UTC-5).
    pub offset_mins: i32,
}

impl Default for WorldClock {
    fn default() -> Self {
        Self { label: "UTC".into(), offset_mins: 0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DesktopWidget {
    pub id: String,
    pub kind: WidgetKind,
    pub enabled: bool,
    /// Logical X relative to the monitor's left edge. Negative values anchor from the right edge.
    pub x: f32,
    /// Logical Y relative to the monitor's top edge. Negative values anchor from the bottom edge.
    pub y: f32,
    /// Custom width override; `<= 0.0` uses the size preset's width.
    pub w: f32,
    /// Custom height override; `<= 0.0` uses the size preset's height.
    pub h: f32,
    pub size: WidgetSize,
    pub layer: WidgetLayer,
    pub locked: bool,
    pub opacity: f32,
    pub style: WidgetStyle,
    /// Empty means primary monitor; otherwise matches `Display::key`.
    pub monitor: String,
    /// Optional user-defined card title override.
    pub title: String,
    /// Sticky note text for `WidgetKind::Notes`.
    pub note: String,
    /// World clocks shown inside `WidgetKind::Clock`.
    pub zones: Vec<WorldClock>,
    /// Custom app IDs/paths shown in `WidgetKind::Apps`.
    pub apps: Vec<String>,
    /// Optional refresh cadence override in seconds (`0` = adaptive eco default).
    pub refresh_secs: u32,
}

impl Default for DesktopWidget {
    fn default() -> Self {
        Self {
            id: "clock".into(),
            kind: WidgetKind::Clock,
            enabled: true,
            x: -320.0,
            y: 24.0,
            w: 0.0,
            h: 0.0,
            size: WidgetSize::Medium,
            layer: WidgetLayer::Desktop,
            locked: false,
            opacity: 0.94,
            style: WidgetStyle::Glass,
            monitor: String::new(),
            title: String::new(),
            note: String::new(),
            zones: vec![],
            apps: vec![],
            refresh_secs: 0,
        }
    }
}

impl DesktopWidget {
    pub fn new(kind: WidgetKind, enabled: bool, x: f32, y: f32, size: WidgetSize) -> Self {
        let zones = if kind == WidgetKind::Clock {
            vec![WorldClock { label: "UTC".into(), offset_mins: 0 }, WorldClock { label: "NYC".into(), offset_mins: -300 }, WorldClock { label: "DXB".into(), offset_mins: 240 }]
        } else {
            vec![]
        };
        Self { id: kind.default_id().into(), kind, enabled, x, y, size, zones, ..Default::default() }
    }

    /// Effective `(width, height)` clamped to the widget's safe bounds.
    pub fn size_px(&self) -> (f32, f32) {
        let (dw, dh) = self.kind.dimensions(self.size);
        let (min_w, min_h) = self.kind.min_size();
        let (max_w, max_h) = self.kind.max_size();
        let w = if self.w > 0.0 { self.w } else { dw };
        let h = if self.h > 0.0 { self.h } else { dh };
        (w.clamp(min_w, max_w).round(), h.clamp(min_h, max_h).round())
    }

    /// Resolves this widget's logical rectangle within a monitor's `(width, height)` while
    /// keeping `bar_reserve` clear along the bottom (or edge) and staying fully on-screen.
    pub fn resolve_rect(&self, screen_w: f32, screen_h: f32, margin: f32, bottom_reserve: f32) -> Rect {
        let (w, h) = self.size_px();
        let x = if self.x < 0.0 { screen_w + self.x } else { self.x };
        let y = if self.y < 0.0 { screen_h - bottom_reserve + self.y } else { self.y };
        let bounds = rect(margin, margin, (screen_w - 2.0 * margin).max(w), (screen_h - bottom_reserve - 2.0 * margin).max(h));
        clamp_rect(rect(x, y, w, h), bounds)
    }

    pub fn repair(&mut self) {
        if self.id.trim().is_empty() {
            self.id = self.kind.default_id().into();
        }
        self.opacity = if self.opacity.is_finite() { self.opacity.clamp(0.25, 1.0) } else { 0.94 };
        if !self.x.is_finite() {
            self.x = 24.0;
        }
        if !self.y.is_finite() {
            self.y = 24.0;
        }
        if !self.w.is_finite() || self.w < 0.0 {
            self.w = 0.0;
        }
        if !self.h.is_finite() || self.h < 0.0 {
            self.h = 0.0;
        }
        self.zones.truncate(6);
        self.apps.truncate(16);
        if self.note.len() > 2000 {
            let mut end = 2000;
            while !self.note.is_char_boundary(end) {
                end -= 1;
            }
            self.note.truncate(end);
        }
    }
}

/// Top-level `[widgets]` configuration section.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetsCfg {
    /// Master switch for the persistent desktop widget layer.
    pub enabled: bool,
    /// Snap dragged/resized widgets to a clean grid.
    pub snap_grid: bool,
    /// Grid step in logical pixels (8..=48).
    pub grid_size: f32,
    /// Globally lock all desktop widget positions and sizes.
    pub lock_all: bool,
    /// Default opacity for widgets (0.30..=1.0).
    pub opacity: f32,
    /// Automatically suspend/hide desktop widgets when a fullscreen app or game runs.
    pub hide_in_fullscreen: bool,
    /// Configured desktop widgets.
    pub items: Vec<DesktopWidget>,
}

impl Default for WidgetsCfg {
    fn default() -> Self {
        Self { enabled: true, snap_grid: true, grid_size: 16.0, lock_all: false, opacity: 0.94, hide_in_fullscreen: true, items: preset_items(WidgetPreset::WindowsPro) }
    }
}

impl WidgetsCfg {
    pub fn repair(&mut self) {
        self.grid_size = if self.grid_size.is_finite() { self.grid_size.clamp(8.0, 48.0).round() } else { 16.0 };
        self.opacity = if self.opacity.is_finite() { self.opacity.clamp(0.30, 1.0) } else { 0.94 };
        if self.items.is_empty() {
            self.items = preset_items(WidgetPreset::WindowsPro);
        }
        let mut seen = Vec::with_capacity(self.items.len());
        self.items.retain_mut(|w| {
            w.repair();
            if seen.contains(&w.id) {
                return false;
            }
            seen.push(w.id.clone());
            true
        });
        // Ensure every WidgetKind has a toggleable entry so Settings can turn any widget on in one click.
        let mut next_y = 24.0;
        for kind in WidgetKind::ALL {
            if !self.items.iter().any(|w| w.kind == kind) {
                self.items.push(DesktopWidget::new(kind, false, 24.0, next_y, WidgetSize::Medium));
                next_y += 200.0;
            }
        }
    }

    pub fn apply_preset(&mut self, preset: WidgetPreset) {
        self.enabled = preset != WidgetPreset::Off;
        self.items = preset_items(preset);
        self.repair();
    }

    pub fn widget(&self, id: &str) -> Option<&DesktopWidget> {
        self.items.iter().find(|w| w.id == id)
    }

    pub fn widget_mut(&mut self, id: &str) -> Option<&mut DesktopWidget> {
        self.items.iter_mut().find(|w| w.id == id)
    }

    pub fn toggle_kind(&mut self, kind: WidgetKind) -> bool {
        if let Some(w) = self.items.iter_mut().find(|w| w.kind == kind) {
            w.enabled = !w.enabled;
            if w.enabled {
                self.enabled = true;
            }
            w.enabled
        } else {
            self.enabled = true;
            self.items.push(DesktopWidget::new(kind, true, 24.0, 24.0, WidgetSize::Medium));
            true
        }
    }

    pub fn enabled_count(&self) -> usize {
        if !self.enabled {
            0
        } else {
            self.items.iter().filter(|w| w.enabled).count()
        }
    }

    pub fn has_enabled(&self, kind: WidgetKind) -> bool {
        self.enabled && self.items.iter().any(|w| w.enabled && w.kind == kind)
    }
}

/// Generates a clean, non-overlapping desktop widget set for a preset.
/// Negative X anchors cleanly to the right side of any screen resolution (1080p, 1440p, 4K).
pub fn preset_items(preset: WidgetPreset) -> Vec<DesktopWidget> {
    let right = -320.0;
    let left = 24.0;
    let mut items = vec![
        DesktopWidget::new(WidgetKind::Clock, false, right, 24.0, WidgetSize::Medium),
        DesktopWidget::new(WidgetKind::System, false, right, 196.0, WidgetSize::Medium),
        DesktopWidget::new(WidgetKind::AiHub, false, right, 408.0, WidgetSize::Medium),
        DesktopWidget::new(WidgetKind::Weather, false, left, 24.0, WidgetSize::Medium),
        DesktopWidget::new(WidgetKind::Online, false, left, 208.0, WidgetSize::Medium),
        DesktopWidget::new(WidgetKind::Tasks, false, left, 444.0, WidgetSize::Medium),
        DesktopWidget::new(WidgetKind::Media, false, 344.0, 24.0, WidgetSize::Medium),
        DesktopWidget::new(WidgetKind::Apps, false, 344.0, 188.0, WidgetSize::Medium),
        DesktopWidget::new(WidgetKind::Notes, false, 344.0, 382.0, WidgetSize::Medium),
    ];
    let enable = |list: &mut [DesktopWidget], kinds: &[WidgetKind]| {
        for w in list.iter_mut() {
            w.enabled = kinds.contains(&w.kind);
        }
    };
    match preset {
        WidgetPreset::WindowsPro => {
            enable(&mut items, &[WidgetKind::Clock, WidgetKind::System, WidgetKind::AiHub]);
        }
        WidgetPreset::DeveloperAi => {
            enable(&mut items, &[WidgetKind::System, WidgetKind::AiHub, WidgetKind::Online, WidgetKind::Tasks]);
            if let Some(w) = items.iter_mut().find(|w| w.kind == WidgetKind::System) {
                w.y = 24.0;
            }
            if let Some(w) = items.iter_mut().find(|w| w.kind == WidgetKind::AiHub) {
                w.y = 236.0;
                w.size = WidgetSize::Medium;
            }
            if let Some(w) = items.iter_mut().find(|w| w.kind == WidgetKind::Online) {
                w.y = 24.0;
            }
            if let Some(w) = items.iter_mut().find(|w| w.kind == WidgetKind::Tasks) {
                w.y = 260.0;
            }
        }
        WidgetPreset::Minimal => {
            enable(&mut items, &[WidgetKind::Clock, WidgetKind::Weather]);
            if let Some(w) = items.iter_mut().find(|w| w.kind == WidgetKind::Clock) {
                w.size = WidgetSize::Compact;
                w.x = -254.0;
            }
            if let Some(w) = items.iter_mut().find(|w| w.kind == WidgetKind::Weather) {
                w.size = WidgetSize::Compact;
                w.x = -254.0;
                w.y = 148.0;
            }
        }
        WidgetPreset::Productivity => {
            enable(&mut items, &[WidgetKind::Clock, WidgetKind::Tasks, WidgetKind::Notes, WidgetKind::Apps]);
            if let Some(w) = items.iter_mut().find(|w| w.kind == WidgetKind::Tasks) {
                w.x = right;
                w.y = 196.0;
            }
            if let Some(w) = items.iter_mut().find(|w| w.kind == WidgetKind::Notes) {
                w.x = left;
                w.y = 24.0;
            }
            if let Some(w) = items.iter_mut().find(|w| w.kind == WidgetKind::Apps) {
                w.x = left;
                w.y = 232.0;
            }
        }
        WidgetPreset::Off => {}
    }
    items
}

/// Interactive hit zones inside a desktop widget card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitZone {
    /// Top header strip — drags the widget when unlocked.
    Header,
    /// Bottom-right corner grip — resizes the widget when unlocked.
    Resize,
    /// Main interactive body.
    Body,
}

/// Determines which interactive zone a point `(x, y)` (in widget-local or screen coords matching `r`) lands in.
pub fn hit_zone(r: Rect, x: f32, y: f32, locked: bool) -> HitZone {
    if !locked && x >= r.right() - 20.0 && y >= r.bottom() - 20.0 {
        HitZone::Resize
    } else if y <= r.y + 34.0 {
        HitZone::Header
    } else {
        HitZone::Body
    }
}

/// Snap a coordinate to `grid` if snapping is active.
pub fn snap(v: f32, grid: f32, on: bool) -> f32 {
    if on && grid >= 2.0 {
        (v / grid).round() * grid
    } else {
        v.round()
    }
}

/// Clamp `r` inside `bounds` without shrinking its size unless `r` is bigger than `bounds`.
pub fn clamp_rect(r: Rect, bounds: Rect) -> Rect {
    let w = r.w.min(bounds.w).max(1.0);
    let h = r.h.min(bounds.h).max(1.0);
    let x = r.x.clamp(bounds.x, (bounds.right() - w).max(bounds.x));
    let y = r.y.clamp(bounds.y, (bounds.bottom() - h).max(bounds.y));
    rect(x.round(), y.round(), w.round(), h.round())
}

/// Formats a UTC Unix timestamp with an offset in minutes as a clock string (`HH:MM` or `h:mm AM/PM`).
pub fn format_world_time(utc_secs: i64, offset_mins: i32, h24: bool) -> String {
    let shifted = utc_secs + offset_mins as i64 * 60;
    let mins = shifted.div_euclid(60).rem_euclid(1440);
    crate::date::clock(mins, h24)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_preset_widgets_fit_and_never_overlap_on_1080p() {
        let cfg = WidgetsCfg::default();
        assert!(cfg.enabled);
        assert_eq!(cfg.enabled_count(), 3);
        let rects: Vec<Rect> = cfg.items.iter().filter(|w| w.enabled).map(|w| w.resolve_rect(1920.0, 1080.0, 16.0, 64.0)).collect();
        for (i, a) in rects.iter().enumerate() {
            assert!(a.x >= 16.0 && a.right() <= 1904.0 && a.y >= 16.0 && a.bottom() <= 1000.0, "{a:?}");
            for b in &rects[i + 1..] {
                let overlap = a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom();
                assert!(!overlap, "{a:?} overlaps {b:?}");
            }
        }
    }

    #[test]
    fn repair_fills_missing_kinds_and_sanitizes_values() {
        let mut cfg = WidgetsCfg {
            grid_size: 200.0,
            opacity: -5.0,
            items: vec![DesktopWidget { id: "".into(), kind: WidgetKind::Clock, opacity: 9.0, x: f32::NAN, ..Default::default() }],
            ..Default::default()
        };
        cfg.repair();
        assert_eq!(cfg.grid_size, 48.0);
        assert_eq!(cfg.opacity, 0.30);
        assert_eq!(cfg.items.len(), WidgetKind::ALL.len());
        assert_eq!(cfg.items[0].id, "clock");
        assert_eq!(cfg.items[0].opacity, 1.0);
        assert!(cfg.items[0].x.is_finite());
    }

    #[test]
    fn snap_clamp_and_hit_zones_work() {
        assert_eq!(snap(23.0, 16.0, true), 16.0);
        assert_eq!(snap(25.0, 16.0, true), 32.0);
        assert_eq!(snap(23.4, 16.0, false), 23.0);
        let r = rect(100.0, 100.0, 300.0, 200.0);
        assert_eq!(hit_zone(r, 150.0, 110.0, false), HitZone::Header);
        assert_eq!(hit_zone(r, 395.0, 295.0, false), HitZone::Resize);
        assert_eq!(hit_zone(r, 395.0, 295.0, true), HitZone::Body);
        assert_eq!(hit_zone(r, 200.0, 200.0, false), HitZone::Body);
    }

    #[test]
    fn world_clock_formats_positive_and_negative_offsets() {
        // 12:00 UTC -> 15:00 at UTC+3, 07:00 at UTC-5.
        assert_eq!(format_world_time(12 * 3600, 180, true), "15:00");
        assert_eq!(format_world_time(12 * 3600, -300, true), "7:00");
        assert_eq!(format_world_time(30 * 60, -120, true), "22:30");
    }
}
