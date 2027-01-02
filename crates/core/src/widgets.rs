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
    /// Futuristic desktop control deck: window tiling, desktop icons, scenes, and system actions.
    ControlDeck,
}

impl WidgetKind {
    pub const ALL: [WidgetKind; 10] = [
        WidgetKind::Clock,
        WidgetKind::System,
        WidgetKind::AiHub,
        WidgetKind::Weather,
        WidgetKind::Media,
        WidgetKind::Tasks,
        WidgetKind::Apps,
        WidgetKind::Online,
        WidgetKind::Notes,
        WidgetKind::ControlDeck,
    ];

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
            WidgetKind::ControlDeck => "control_deck",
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
            WidgetKind::ControlDeck => "Desktop Control",
        }
    }

    /// Logical `(width, height)` for this widget at a given size preset.
    pub const fn dimensions(self, size: WidgetSize) -> (f32, f32) {
        match (self, size) {
            (WidgetKind::Clock, WidgetSize::Compact) => (236.0, 124.0),
            (WidgetKind::Clock, WidgetSize::Medium) => (296.0, 162.0),
            (WidgetKind::Clock, WidgetSize::Wide) => (372.0, 174.0),
            (WidgetKind::Clock, WidgetSize::Large) => (372.0, 230.0),

            (WidgetKind::System, WidgetSize::Compact) => (248.0, 152.0),
            (WidgetKind::System, WidgetSize::Medium) => (296.0, 204.0),
            (WidgetKind::System, WidgetSize::Wide) => (376.0, 214.0),
            (WidgetKind::System, WidgetSize::Large) => (376.0, 276.0),

            (WidgetKind::AiHub, WidgetSize::Compact) => (268.0, 164.0),
            (WidgetKind::AiHub, WidgetSize::Medium) => (304.0, 238.0),
            (WidgetKind::AiHub, WidgetSize::Wide) => (392.0, 256.0),
            (WidgetKind::AiHub, WidgetSize::Large) => (392.0, 336.0),

            (WidgetKind::Weather, WidgetSize::Compact) => (244.0, 134.0),
            (WidgetKind::Weather, WidgetSize::Medium) => (296.0, 176.0),
            (WidgetKind::Weather, WidgetSize::Wide) => (372.0, 192.0),
            (WidgetKind::Weather, WidgetSize::Large) => (372.0, 252.0),

            (WidgetKind::Media, WidgetSize::Compact) => (264.0, 138.0),
            (WidgetKind::Media, WidgetSize::Medium) => (296.0, 164.0),
            (WidgetKind::Media, WidgetSize::Wide) => (372.0, 172.0),
            (WidgetKind::Media, WidgetSize::Large) => (372.0, 216.0),

            (WidgetKind::Tasks, WidgetSize::Compact) => (256.0, 172.0),
            (WidgetKind::Tasks, WidgetSize::Medium) => (296.0, 232.0),
            (WidgetKind::Tasks, WidgetSize::Wide) => (372.0, 240.0),
            (WidgetKind::Tasks, WidgetSize::Large) => (372.0, 312.0),

            (WidgetKind::Apps, WidgetSize::Compact) => (252.0, 136.0),
            (WidgetKind::Apps, WidgetSize::Medium) => (296.0, 184.0),
            (WidgetKind::Apps, WidgetSize::Wide) => (376.0, 196.0),
            (WidgetKind::Apps, WidgetSize::Large) => (376.0, 258.0),

            (WidgetKind::Online, WidgetSize::Compact) => (268.0, 164.0),
            (WidgetKind::Online, WidgetSize::Medium) => (304.0, 228.0),
            (WidgetKind::Online, WidgetSize::Wide) => (392.0, 248.0),
            (WidgetKind::Online, WidgetSize::Large) => (392.0, 320.0),

            (WidgetKind::Notes, WidgetSize::Compact) => (248.0, 152.0),
            (WidgetKind::Notes, WidgetSize::Medium) => (296.0, 196.0),
            (WidgetKind::Notes, WidgetSize::Wide) => (372.0, 214.0),
            (WidgetKind::Notes, WidgetSize::Large) => (372.0, 280.0),

            (WidgetKind::ControlDeck, WidgetSize::Compact) => (264.0, 168.0),
            (WidgetKind::ControlDeck, WidgetSize::Medium) => (304.0, 224.0),
            (WidgetKind::ControlDeck, WidgetSize::Wide) => (388.0, 232.0),
            (WidgetKind::ControlDeck, WidgetSize::Large) => (388.0, 296.0),
        }
    }

    pub const fn min_size(self) -> (f32, f32) {
        (220.0, 116.0)
    }

    pub const fn max_size(self) -> (f32, f32) {
        (580.0, 520.0)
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

impl WidgetStyle {
    pub const ALL: [WidgetStyle; 4] = [WidgetStyle::Glass, WidgetStyle::Frosted, WidgetStyle::Solid, WidgetStyle::Minimal];

    pub const fn next(self) -> Self {
        match self {
            WidgetStyle::Glass => WidgetStyle::Frosted,
            WidgetStyle::Frosted => WidgetStyle::Solid,
            WidgetStyle::Solid => WidgetStyle::Minimal,
            WidgetStyle::Minimal => WidgetStyle::Glass,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            WidgetStyle::Glass => "Glass",
            WidgetStyle::Frosted => "Frosted",
            WidgetStyle::Solid => "Solid",
            WidgetStyle::Minimal => "Minimal",
        }
    }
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
    /// Logical X relative to the safe area's left edge. Negative values anchor from the right edge.
    pub x: f32,
    /// Logical Y relative to the safe area's top edge. Negative values anchor from the bottom edge.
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
            x: -304.0,
            y: 16.0,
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

/// Computes the usable desktop rectangle on a monitor, keeping `reserve` clear along `edge`.
pub fn safe_area(screen_w: f32, screen_h: f32, edge: crate::config::Edge, reserve: f32, margin: f32) -> Rect {
    let m = margin.max(0.0);
    let r = reserve.max(0.0);
    let (left, top, right, bottom) = match edge {
        crate::config::Edge::Bottom => (m, m, m, r + m),
        crate::config::Edge::Top => (m, r + m, m, m),
        crate::config::Edge::Left => (r + m, m, m, m),
        crate::config::Edge::Right => (m, m, r + m, m),
    };
    let w = (screen_w - left - right).max(220.0);
    let h = (screen_h - top - bottom).max(116.0);
    rect(left, top, w, h)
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

    /// Resolves this widget's logical rectangle inside `area` (preserving negative right/bottom anchors).
    pub fn resolve_in(&self, area: Rect) -> Rect {
        let (w, h) = self.size_px();
        let x = if self.x < 0.0 { area.right() + self.x } else { self.x };
        let y = if self.y < 0.0 { area.bottom() + self.y } else { self.y };
        let bounds = rect(area.x, area.y, area.w.max(w), area.h.max(h));
        clamp_rect(rect(x, y, w, h), bounds)
    }

    /// Resolves this widget's logical rectangle within a monitor's `(width, height)` while
    /// keeping `bottom_reserve` clear along the bottom and staying fully on-screen.
    pub fn resolve_rect(&self, screen_w: f32, screen_h: f32, margin: f32, bottom_reserve: f32) -> Rect {
        self.resolve_in(safe_area(screen_w, screen_h, crate::config::Edge::Bottom, bottom_reserve, margin))
    }

    /// Stores a dragged or resized rectangle, preserving right-edge anchoring for widgets on the right half.
    pub fn store_rect(&mut self, r: Rect, area: Rect, keep_size: bool) {
        let r = clamp_rect(r, rect(area.x, area.y, area.w.max(r.w), area.h.max(r.h)));
        if r.cx() >= area.cx() {
            self.x = (r.x - area.right()).min(-r.w).round();
        } else {
            self.x = r.x.max(area.x).round();
        }
        self.y = r.y.max(area.y).round();
        if keep_size {
            let (min_w, min_h) = self.kind.min_size();
            let (max_w, max_h) = self.kind.max_size();
            self.w = r.w.clamp(min_w, max_w).round();
            self.h = r.h.clamp(min_h, max_h).round();
        }
    }

    /// Switches to a preset size while keeping the right-edge margin stable for right-anchored widgets.
    pub fn set_size(&mut self, sz: WidgetSize) {
        let (old_w, _) = self.size_px();
        self.size = sz;
        self.w = 0.0;
        self.h = 0.0;
        let (new_w, _) = self.size_px();
        if self.x < 0.0 {
            let gap = (-self.x - old_w).max(0.0);
            self.x = -(new_w + gap).round();
        }
    }

    /// Cycles through `Compact -> Medium -> Wide -> Large -> Compact`, keeping right anchoring intact.
    pub fn cycle_size(&mut self) {
        self.set_size(self.size.next());
    }

    pub fn repair(&mut self) {
        if self.id.trim().is_empty() {
            self.id = self.kind.default_id().into();
        }
        self.opacity = if self.opacity.is_finite() { self.opacity.clamp(0.25, 1.0) } else { 0.94 };
        if !self.x.is_finite() {
            self.x = 20.0;
        }
        if !self.y.is_finite() {
            self.y = 20.0;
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
        let mut next_y = 20.0;
        for kind in WidgetKind::ALL {
            if !self.items.iter().any(|w| w.kind == kind) {
                self.items.push(DesktopWidget::new(kind, false, 20.0, next_y, WidgetSize::Medium));
                next_y += 200.0;
            }
        }
    }

    pub fn apply_preset(&mut self, preset: WidgetPreset) {
        self.enabled = preset != WidgetPreset::Off;
        self.items = preset_items(preset);
        self.repair();
    }

    /// Returns the preset matching the currently enabled widget kinds, if any.
    pub fn active_preset(&self) -> Option<WidgetPreset> {
        if !self.enabled {
            return Some(WidgetPreset::Off);
        }
        let enabled: Vec<WidgetKind> = self.items.iter().filter(|w| w.enabled).map(|w| w.kind).collect();
        let matches = |kinds: &[WidgetKind]| enabled.len() == kinds.len() && kinds.iter().all(|k| enabled.contains(k));
        if matches(&[WidgetKind::Clock, WidgetKind::System, WidgetKind::AiHub]) {
            Some(WidgetPreset::WindowsPro)
        } else if matches(&[WidgetKind::System, WidgetKind::AiHub, WidgetKind::Online, WidgetKind::Tasks]) {
            Some(WidgetPreset::DeveloperAi)
        } else if matches(&[WidgetKind::Clock, WidgetKind::Weather]) {
            Some(WidgetPreset::Minimal)
        } else if matches(&[WidgetKind::Clock, WidgetKind::Tasks, WidgetKind::Notes, WidgetKind::Apps]) {
            Some(WidgetPreset::Productivity)
        } else {
            None
        }
    }

    /// Whether `w` belongs to the given monitor (`monitor_key`, `is_primary`).
    /// Widgets whose saved monitor key is empty or no longer connected fall back to the primary monitor.
    pub fn belongs_to(w: &DesktopWidget, monitor_key: &str, is_primary: bool, known_monitors: &[&str]) -> bool {
        if w.monitor.is_empty() {
            is_primary
        } else if w.monitor == monitor_key {
            true
        } else {
            is_primary && !known_monitors.contains(&w.monitor.as_str())
        }
    }

    pub fn widget(&self, id: &str) -> Option<&DesktopWidget> {
        self.items.iter().find(|w| w.id == id)
    }

    pub fn widget_mut(&mut self, id: &str) -> Option<&mut DesktopWidget> {
        self.items.iter_mut().find(|w| w.id == id)
    }

    pub fn toggle_kind(&mut self, kind: WidgetKind) -> bool {
        let area = safe_area(1920.0, 1080.0, crate::config::Edge::Bottom, 64.0, 12.0);
        self.toggle_kind_in(kind, area, "", true, &[])
    }

    /// Toggles a widget kind, placing newly enabled widgets in a free non-overlapping slot inside `area`.
    pub fn toggle_kind_in(&mut self, kind: WidgetKind, area: Rect, monitor_key: &str, is_primary: bool, known_monitors: &[&str]) -> bool {
        let idx = match self.items.iter().position(|w| w.kind == kind) {
            Some(i) => i,
            None => {
                self.items.push(DesktopWidget::new(kind, false, 20.0, 20.0, WidgetSize::Medium));
                self.items.len() - 1
            }
        };
        let next = !self.items[idx].enabled;
        self.items[idx].enabled = next;
        if next {
            self.enabled = true;
            let existing: Vec<Rect> =
                self.items.iter().enumerate().filter(|(i, w)| *i != idx && w.enabled && Self::belongs_to(w, monitor_key, is_primary, known_monitors)).map(|(_, w)| w.resolve_in(area)).collect();
            let target_r = self.items[idx].resolve_in(area);
            if existing.iter().any(|e| rects_overlap(*e, target_r, 8.0)) {
                let sz = self.items[idx].size_px();
                let prefer_right = self.items[idx].x < 0.0 || target_r.cx() >= area.cx();
                let placed = place_free(&existing, sz, area, 12.0, self.grid_size, self.snap_grid, prefer_right);
                self.items[idx].store_rect(placed, area, false);
            }
        }
        next
    }

    /// Packs all enabled widgets belonging to one monitor into clean, non-overlapping columns.
    pub fn arrange_in(&mut self, area: Rect, monitor_key: &str, is_primary: bool, known_monitors: &[&str]) {
        let indices: Vec<usize> = self.items.iter().enumerate().filter(|(_, w)| w.enabled && Self::belongs_to(w, monitor_key, is_primary, known_monitors)).map(|(i, _)| i).collect();
        let mut placed = Vec::with_capacity(indices.len());
        for i in indices {
            let sz = self.items[i].size_px();
            let r = place_free(&placed, sz, area, 12.0, self.grid_size, self.snap_grid, true);
            self.items[i].store_rect(r, area, false);
            placed.push(r);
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
/// Negative X anchors cleanly to the right side of any screen resolution (1080p, 1440p, 4K, 150% laptop).
pub fn preset_items(preset: WidgetPreset) -> Vec<DesktopWidget> {
    let left = 20.0;
    let right_for = |kind: WidgetKind, sz: WidgetSize| -(kind.dimensions(sz).0 + 8.0);
    let mut items = vec![
        DesktopWidget::new(WidgetKind::Clock, false, right_for(WidgetKind::Clock, WidgetSize::Medium), 16.0, WidgetSize::Medium),
        DesktopWidget::new(WidgetKind::System, false, right_for(WidgetKind::System, WidgetSize::Medium), 188.0, WidgetSize::Medium),
        DesktopWidget::new(WidgetKind::AiHub, false, right_for(WidgetKind::AiHub, WidgetSize::Medium), 402.0, WidgetSize::Medium),
        DesktopWidget::new(WidgetKind::Weather, false, left, 20.0, WidgetSize::Medium),
        DesktopWidget::new(WidgetKind::Online, false, left, 208.0, WidgetSize::Medium),
        DesktopWidget::new(WidgetKind::Tasks, false, left, 448.0, WidgetSize::Medium),
        DesktopWidget::new(WidgetKind::Media, false, 344.0, 20.0, WidgetSize::Medium),
        DesktopWidget::new(WidgetKind::Apps, false, 344.0, 196.0, WidgetSize::Medium),
        DesktopWidget::new(WidgetKind::Notes, false, 344.0, 392.0, WidgetSize::Medium),
        DesktopWidget::new(WidgetKind::ControlDeck, false, left, 20.0, WidgetSize::Medium),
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
                w.y = 20.0;
            }
            if let Some(w) = items.iter_mut().find(|w| w.kind == WidgetKind::AiHub) {
                w.y = 238.0;
                w.size = WidgetSize::Medium;
            }
            if let Some(w) = items.iter_mut().find(|w| w.kind == WidgetKind::Online) {
                w.y = 20.0;
            }
            if let Some(w) = items.iter_mut().find(|w| w.kind == WidgetKind::Tasks) {
                w.y = 262.0;
            }
        }
        WidgetPreset::Minimal => {
            enable(&mut items, &[WidgetKind::Clock, WidgetKind::Weather]);
            if let Some(w) = items.iter_mut().find(|w| w.kind == WidgetKind::Clock) {
                w.size = WidgetSize::Compact;
                w.x = right_for(WidgetKind::Clock, WidgetSize::Compact);
                w.y = 20.0;
            }
            if let Some(w) = items.iter_mut().find(|w| w.kind == WidgetKind::Weather) {
                w.size = WidgetSize::Compact;
                w.x = right_for(WidgetKind::Weather, WidgetSize::Compact);
                w.y = 158.0;
            }
        }
        WidgetPreset::Productivity => {
            enable(&mut items, &[WidgetKind::Clock, WidgetKind::Tasks, WidgetKind::Notes, WidgetKind::Apps]);
            if let Some(w) = items.iter_mut().find(|w| w.kind == WidgetKind::Clock) {
                w.y = 20.0;
            }
            if let Some(w) = items.iter_mut().find(|w| w.kind == WidgetKind::Tasks) {
                w.x = right_for(WidgetKind::Tasks, WidgetSize::Medium);
                w.y = 196.0;
            }
            if let Some(w) = items.iter_mut().find(|w| w.kind == WidgetKind::Notes) {
                w.x = left;
                w.y = 20.0;
            }
            if let Some(w) = items.iter_mut().find(|w| w.kind == WidgetKind::Apps) {
                w.x = left;
                w.y = 230.0;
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
    /// Bottom trailing corner grip — resizes the widget when unlocked.
    Resize,
    /// Main interactive body.
    Body,
}

/// Determines which interactive zone a point `(x, y)` (matching `r`) lands in.
/// Locked widgets always report `HitZone::Body`; in RTL mode the resize grip sits at the bottom-left corner.
pub fn hit_zone(r: Rect, x: f32, y: f32, locked: bool, rtl: bool) -> HitZone {
    if locked {
        return HitZone::Body;
    }
    let in_resize = if rtl { x <= r.x + 22.0 && y >= r.bottom() - 22.0 } else { x >= r.right() - 22.0 && y >= r.bottom() - 22.0 };
    if in_resize {
        HitZone::Resize
    } else if y <= r.y + 38.0 {
        HitZone::Header
    } else {
        HitZone::Body
    }
}

/// Whether two rectangles overlap (including a minimum breathing `gap`).
pub fn rects_overlap(a: Rect, b: Rect, gap: f32) -> bool {
    a.x - gap < b.right() && b.x - gap < a.right() && a.y - gap < b.bottom() && b.y - gap < a.bottom()
}

/// Finds a non-overlapping rectangle of `size` inside `area`, scanning columns from the preferred side.
pub fn place_free(existing: &[Rect], (w, h): (f32, f32), area: Rect, gap: f32, grid: f32, snap_on: bool, prefer_right: bool) -> Rect {
    let col_step = (w + gap).max(16.0);
    let max_cols = ((area.w / col_step).ceil() as i32).max(1);
    let y_step = if snap_on && grid >= 8.0 { grid } else { 16.0 };
    let bounds = rect(area.x, area.y, area.w.max(w), area.h.max(h));
    for col in 0..max_cols {
        let raw_x = if prefer_right { area.right() - w - 8.0 - col as f32 * col_step } else { area.x + 8.0 + col as f32 * col_step };
        let x = raw_x.clamp(area.x, (area.right() - w).max(area.x));
        let mut y = area.y + 8.0;
        let max_y = (area.bottom() - h).max(area.y);
        while y <= max_y + 0.5 {
            let cand = clamp_rect(rect(x, y, w, h), bounds);
            if !existing.iter().any(|e| rects_overlap(*e, cand, gap)) {
                return cand;
            }
            y += y_step;
        }
    }
    let fallback_x = if prefer_right { area.right() - w - 8.0 } else { area.x + 8.0 };
    clamp_rect(rect(fallback_x, area.y + 8.0, w, h), bounds)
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
    use crate::config::Edge;

    fn assert_non_overlapping(rects: &[Rect], bounds: Rect) {
        for (i, a) in rects.iter().enumerate() {
            assert!(a.x >= bounds.x && a.right() <= bounds.right() && a.y >= bounds.y && a.bottom() <= bounds.bottom(), "{a:?} outside {bounds:?}");
            for b in &rects[i + 1..] {
                assert!(!rects_overlap(*a, *b, 0.0), "{a:?} overlaps {b:?}");
            }
        }
    }

    #[test]
    fn all_presets_fit_and_never_overlap_on_1080p_and_150_percent_laptop() {
        for (sw, sh, margin, reserve) in [(1920.0, 1080.0, 12.0, 58.0), (1280.0, 720.0, 16.0, 64.0)] {
            let area = safe_area(sw, sh, Edge::Bottom, reserve, margin);
            for preset in [WidgetPreset::WindowsPro, WidgetPreset::DeveloperAi, WidgetPreset::Minimal, WidgetPreset::Productivity] {
                let mut cfg = WidgetsCfg::default();
                cfg.apply_preset(preset);
                let rects: Vec<Rect> = cfg.items.iter().filter(|w| w.enabled).map(|w| w.resolve_in(area)).collect();
                assert_non_overlapping(&rects, area);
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
    fn snap_clamp_and_rtl_lock_hit_zones_work() {
        assert_eq!(snap(23.0, 16.0, true), 16.0);
        assert_eq!(snap(25.0, 16.0, true), 32.0);
        assert_eq!(snap(23.4, 16.0, false), 23.0);
        let r = rect(100.0, 100.0, 300.0, 200.0);
        assert_eq!(hit_zone(r, 150.0, 110.0, false, false), HitZone::Header);
        assert_eq!(hit_zone(r, 150.0, 110.0, true, false), HitZone::Body);
        assert_eq!(hit_zone(r, 395.0, 295.0, false, false), HitZone::Resize);
        assert_eq!(hit_zone(r, 395.0, 295.0, true, false), HitZone::Body);
        assert_eq!(hit_zone(r, 105.0, 295.0, false, true), HitZone::Resize);
        assert_eq!(hit_zone(r, 395.0, 295.0, false, true), HitZone::Body);
        assert_eq!(hit_zone(r, 200.0, 200.0, false, false), HitZone::Body);
    }

    #[test]
    fn safe_area_respects_all_four_bar_edges() {
        assert_eq!(safe_area(1920.0, 1080.0, Edge::Bottom, 60.0, 12.0), rect(12.0, 12.0, 1896.0, 996.0));
        assert_eq!(safe_area(1920.0, 1080.0, Edge::Top, 60.0, 12.0), rect(12.0, 72.0, 1896.0, 996.0));
        assert_eq!(safe_area(1920.0, 1080.0, Edge::Left, 60.0, 12.0), rect(72.0, 12.0, 1836.0, 1056.0));
        assert_eq!(safe_area(1920.0, 1080.0, Edge::Right, 60.0, 12.0), rect(12.0, 12.0, 1836.0, 1056.0));
    }

    #[test]
    fn store_rect_and_cycle_size_preserve_right_anchor() {
        let area = safe_area(1920.0, 1080.0, Edge::Bottom, 58.0, 12.0);
        let mut w = DesktopWidget::new(WidgetKind::Clock, true, -304.0, 20.0, WidgetSize::Medium);
        let r = w.resolve_in(area);
        let right_gap_before = area.right() - r.right();
        w.cycle_size();
        assert_eq!(w.size, WidgetSize::Wide);
        let r2 = w.resolve_in(area);
        assert_eq!(area.right() - r2.right(), right_gap_before);

        w.store_rect(rect(1500.0, 40.0, 320.0, 180.0), area, true);
        assert!(w.x < 0.0);
        assert_eq!(w.w, 320.0);
        assert_eq!(w.h, 180.0);
        assert_eq!(w.resolve_in(area), rect(1500.0, 40.0, 320.0, 180.0));
    }

    #[test]
    fn arrange_in_packs_all_nine_widgets_without_overlap() {
        let area = safe_area(1920.0, 1080.0, Edge::Bottom, 58.0, 12.0);
        let mut cfg = WidgetsCfg::default();
        for w in &mut cfg.items {
            w.enabled = true;
            w.x = 20.0;
            w.y = 20.0;
        }
        cfg.arrange_in(area, "mon1", true, &["mon1"]);
        let rects: Vec<Rect> = cfg.items.iter().map(|w| w.resolve_in(area)).collect();
        assert_non_overlapping(&rects, area);
    }

    #[test]
    fn active_preset_matches_configured_sets() {
        let mut cfg = WidgetsCfg::default();
        assert_eq!(cfg.active_preset(), Some(WidgetPreset::WindowsPro));
        cfg.apply_preset(WidgetPreset::DeveloperAi);
        assert_eq!(cfg.active_preset(), Some(WidgetPreset::DeveloperAi));
        cfg.apply_preset(WidgetPreset::Minimal);
        assert_eq!(cfg.active_preset(), Some(WidgetPreset::Minimal));
        cfg.apply_preset(WidgetPreset::Productivity);
        assert_eq!(cfg.active_preset(), Some(WidgetPreset::Productivity));
        cfg.apply_preset(WidgetPreset::Off);
        assert_eq!(cfg.active_preset(), Some(WidgetPreset::Off));
        cfg.toggle_kind(WidgetKind::Clock);
        assert_eq!(cfg.active_preset(), None);
    }

    #[test]
    fn world_clock_formats_positive_and_negative_offsets() {
        // 12:00 UTC -> 15:00 at UTC+3, 07:00 at UTC-5.
        assert_eq!(format_world_time(12 * 3600, 180, true), "15:00");
        assert_eq!(format_world_time(12 * 3600, -300, true), "7:00");
        assert_eq!(format_world_time(30 * 60, -120, true), "22:30");
    }
}
