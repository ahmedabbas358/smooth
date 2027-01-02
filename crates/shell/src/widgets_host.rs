//! Persistent desktop widgets host: lightweight DirectComposition surfaces pinned cleanly
//! above the desktop host (`desktop_pair_pin`) or floating below Smooth's overlay (`top_pair_pin`),
//! with tight click-through input regions, zero-jitter drag/resize, per-card styles, scrolling,
//! hover-revealed controls, and multi-monitor support.
use crate::state::{State, What};
use crate::surface::{px, Cx, Place, Surface};
use crate::ui::{Ctx, Spot};
use crate::views;
use crate::win;
use smooth_compose::parts::Lens;
use smooth_compose::{Backdrop, Bitmap, Gfx, GlassStyle, Layer, Shape};
use smooth_core::color::Palette;
use smooth_core::config::Hide;
use smooth_core::widgets::{clamp_rect, hit_zone, safe_area, snap, DesktopWidget, HitZone, WidgetLayer, WidgetStyle, WidgetsCfg};
use smooth_core::{rect, Rect};
use smooth_motion::Motion;
use smooth_platform::util::Monitor;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_numerics::Vector2;

struct CardEntry {
    id: String,
    surface: Surface,
    style: WidgetStyle,
    opacity: f32,
    bare: bool,
}

fn palette_for_style(base: &Palette, style: WidgetStyle) -> Palette {
    if style != WidgetStyle::Frosted {
        return *base;
    }
    let mut p = *base;
    p.tint.0 = p.tint.0.alpha((p.tint.0.a + 0.22).min(0.96));
    p.tint.1 = p.tint.1.alpha((p.tint.1.a + 0.22).min(0.96));
    p
}

/// One Z-order layer (either `Desktop` pinned above the desktop host and below app windows,
/// or `Top` floating above normal windows but strictly below Smooth's overlay) on a monitor.
struct WidgetLayerHost {
    topmost: bool,
    show: isize,
    input: isize,
    input_bounds: (i32, i32, i32, i32),
    region: Vec<(i32, i32, i32, i32, i32)>,
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    cards: Vec<CardEntry>,
    visible: bool,
}

impl WidgetLayerHost {
    fn new(gfx: &Rc<Gfx>, m: &Monitor, topmost: bool, overlay_show: isize) -> Result<Self> {
        let (show, input) = win::desk_pair(m.x, m.y, m.w, m.h, topmost)?;
        let init = || -> Result<Self> {
            let c = &gfx.compositor;
            let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(smooth_platform::util::hwnd(show), false)? };
            let root = c.CreateContainerVisual()?;
            root.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
            target.SetRoot(&root)?;
            win::visible(show, true);
            win::visible(input, true);
            if topmost {
                smooth_platform::wins::top_pair_pin(show, input, overlay_show);
            } else {
                smooth_platform::wins::desktop_pair_pin(show, input);
            }
            Ok(Self { topmost, show, input, input_bounds: (0, 0, 1, 1), region: vec![], _target: target, root, cards: vec![], visible: true })
        };
        init().inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }

    fn set_visible(&mut self, on: bool, overlay_show: isize, st: &State, m: &Monitor, scale: f32) {
        if self.visible != on {
            self.visible = on;
            win::visible(self.show, on);
            win::visible(self.input, on);
            if on {
                if self.topmost {
                    smooth_platform::wins::top_pair_pin(self.show, self.input, overlay_show);
                } else {
                    smooth_platform::wins::desktop_pair_pin(self.show, self.input);
                }
            }
            self.mask(st, m, scale);
        }
    }

    fn mask(&mut self, st: &State, m: &Monitor, scale: f32) {
        let mut v = Vec::with_capacity(self.cards.len());
        if self.visible {
            for card in &self.cards {
                let r = px(card.surface.rect, scale);
                let rad = (views::radius(st, &card.surface.what, (card.surface.rect.w, card.surface.rect.h)) * scale) as i32;
                v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, rad));
            }
        }
        if v != self.region {
            let bounds = smooth_core::layout::input_bounds(&v, m.w, m.h);
            if bounds != self.input_bounds {
                win::place(self.input, m.x + bounds.0, m.y + bounds.1, bounds.2, bounds.3);
                self.input_bounds = bounds;
            }
            win::region(self.input, (bounds.0, bounds.1), &v);
            self.region = v;
        }
    }
}

impl Drop for WidgetLayerHost {
    fn drop(&mut self) {
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

/// Manages persistent desktop widgets on a single monitor across both Z-order layers.
pub struct WidgetsHost {
    pub m: Monitor,
    pub monitor_key: String,
    pub is_primary: bool,
    pub scale: f32,
    pub ctx: Ctx,
    gfx: Rc<Gfx>,
    style: GlassStyle,
    solid_style: GlassStyle,
    wall: Option<Layer>,
    lens: Lens,
    desktop: Option<WidgetLayerHost>,
    top: Option<WidgetLayerHost>,
    hovered: Option<(bool, String, Option<Place>)>,
}

/// Live drag or resize state for a desktop widget.
#[derive(Clone, Debug)]
pub struct WidgetDrag {
    pub id: String,
    pub top: bool,
    pub host_idx: usize,
    pub resizing: bool,
    pub start_pointer: (f32, f32),
    pub start_rect: Rect,
    pub current_rect: Rect,
}

impl WidgetsHost {
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor, monitor_key: String, is_primary: bool) -> Result<Self> {
        let scale = m.scale * st.cfg.general.size / 100.0;
        let shadow = (if st.pal.edge.is_some() { 0.0 } else { st.cfg.look.shadows / 100.0 } * if st.pal.dark { 0.85 } else { 0.45 }, st.cfg.look.corners / 100.0);
        Ok(Self {
            ctx: Ctx { apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale },
            m: m.clone(),
            monitor_key,
            is_primary,
            scale,
            gfx: gfx.clone(),
            style: GlassStyle::new(gfx, Backdrop::Solid, scale, shadow, (0.0, 1.0))?,
            solid_style: GlassStyle::new(gfx, Backdrop::Solid, scale, shadow, (0.0, 1.0))?,
            wall: None,
            lens: Lens::new(gfx)?,
            desktop: None,
            top: None,
            hovered: None,
        })
    }

    /// Bar-edge-aware usable desktop rectangle for this monitor in logical coordinates.
    pub fn safe_area(&self, st: &State) -> Rect {
        let reserve = if st.hide_on(self.m.id) == Hide::Always { 0.0 } else { crate::layout::strip(st) + 8.0 };
        safe_area(self.ctx.w, self.ctx.h, st.cfg.bar.edge, reserve, 12.0)
    }

    pub fn owns_hwnd(&self, h: isize) -> bool {
        if h == 0 {
            return false;
        }
        self.desktop.as_ref().is_some_and(|l| l.show == h || l.input == h) || self.top.as_ref().is_some_and(|l| l.show == h || l.input == h)
    }

    pub fn owns_input(&self, h: isize) -> Option<bool> {
        if self.desktop.as_ref().is_some_and(|l| l.input == h) {
            Some(false)
        } else if self.top.as_ref().is_some_and(|l| l.input == h) {
            Some(true)
        } else {
            None
        }
    }

    pub fn desktop_point(&self, sx: i32, sy: i32) -> (f32, f32) {
        ((sx - self.m.x) as f32 / self.scale, (sy - self.m.y) as f32 / self.scale)
    }

    pub fn restyle(&mut self, st: &State, motion: Motion, solid: bool, wall: Option<&Rc<Bitmap>>) -> Result<()> {
        let backdrop = match wall {
            _ if solid => Backdrop::Solid,
            Some(b) => {
                let l = self.gfx.layer()?;
                l.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
                l.stretch()?;
                let brush = l.brush().cast()?;
                self.wall = Some(l);
                Backdrop::Wallpaper(brush)
            }
            None => {
                self.wall = None;
                Backdrop::Live
            }
        };
        let shadow = (if st.pal.edge.is_some() { 0.0 } else { st.cfg.look.shadows / 100.0 } * if st.pal.dark { 0.85 } else { 0.45 }, st.cfg.look.corners / 100.0);
        self.style = GlassStyle::new(&self.gfx, backdrop, self.scale, shadow, (0.0, 1.0))?;
        self.solid_style = GlassStyle::new(&self.gfx, Backdrop::Solid, self.scale, shadow, (0.0, 1.0))?;
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        for layer in [&mut self.desktop, &mut self.top].into_iter().flatten() {
            for card in &mut layer.cards {
                let gstyle = if card.style == WidgetStyle::Solid { &self.solid_style } else { &self.style };
                let _ = card.surface.redo(&cx, gstyle);
                if card.style == WidgetStyle::Frosted {
                    let pal = palette_for_style(&st.pal, card.style);
                    let _ = card.surface.glass.style(gstyle, &pal);
                }
                let _ = card.surface.glass.bare(card.bare, Duration::ZERO);
            }
        }
        Ok(())
    }

    /// Synchronize all enabled desktop widgets assigned to this monitor across both Z-order layers.
    #[allow(clippy::too_many_arguments)]
    pub fn refresh(&mut self, st: &State, motion: Motion, dirty: u32, hidden_by_fullscreen: bool, overlay_show: isize, known_monitors: &[&str], active_drag: Option<&WidgetDrag>) -> Result<()> {
        if !st.cfg.widgets.enabled {
            self.desktop = None;
            self.top = None;
            self.hovered = None;
            return Ok(());
        }
        let area = self.safe_area(st);
        let items: Vec<&DesktopWidget> = st.cfg.widgets.items.iter().filter(|w| w.enabled && WidgetsCfg::belongs_to(w, &self.monitor_key, self.is_primary, known_monitors)).collect();
        let desk_items: Vec<&DesktopWidget> = items.iter().copied().filter(|w| w.layer == WidgetLayer::Desktop).collect();
        let top_items: Vec<&DesktopWidget> = items.iter().copied().filter(|w| w.layer == WidgetLayer::Top).collect();

        if desk_items.is_empty() {
            self.desktop = None;
            if self.hovered.as_ref().is_some_and(|(top, ..)| !top) {
                self.hovered = None;
            }
        } else {
            if self.desktop.is_none() {
                self.desktop = Some(WidgetLayerHost::new(&self.gfx, &self.m, false, overlay_show)?);
            }
            if let Some(layer) = &mut self.desktop {
                layer.set_visible(!hidden_by_fullscreen, overlay_show, st, &self.m, self.scale);
                if layer.visible {
                    sync_layer(layer, &self.gfx, &self.style, &self.solid_style, &self.lens, &self.m, self.scale, self.ctx, st, motion, area, &desk_items, dirty, active_drag)?;
                }
            }
        }

        if top_items.is_empty() {
            self.top = None;
            if self.hovered.as_ref().is_some_and(|(top, ..)| *top) {
                self.hovered = None;
            }
        } else {
            if self.top.is_none() {
                self.top = Some(WidgetLayerHost::new(&self.gfx, &self.m, true, overlay_show)?);
            }
            if let Some(layer) = &mut self.top {
                layer.set_visible(!hidden_by_fullscreen, overlay_show, st, &self.m, self.scale);
                if layer.visible {
                    sync_layer(layer, &self.gfx, &self.style, &self.solid_style, &self.lens, &self.m, self.scale, self.ctx, st, motion, area, &top_items, dirty, active_drag)?;
                }
            }
        }
        Ok(())
    }

    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        for layer in [&mut self.desktop, &mut self.top].into_iter().flatten() {
            for card in &mut layer.cards {
                if let Some(t) = card.surface.tick(now) {
                    next = Some(next.map_or(t, |n| n.min(t)));
                }
            }
        }
        next
    }

    /// Keep desktop-pinned widgets strictly above the desktop host and Top widgets strictly below Smooth's overlay.
    pub fn maintain_zorder(&self, overlay_show: isize) {
        if let Some(layer) = &self.desktop {
            if layer.visible {
                smooth_platform::wins::desktop_pair_pin(layer.show, layer.input);
            }
        }
        if let Some(layer) = &self.top {
            if layer.visible {
                smooth_platform::wins::top_pair_pin(layer.show, layer.input, overlay_show);
            }
        }
    }

    /// Raises `id` to the front of its Z-order layer when clicked or dragged.
    pub fn raise_card(&mut self, top: bool, id: &str) {
        let Some(layer) = (if top { self.top.as_mut() } else { self.desktop.as_mut() }) else { return };
        if let Some(pos) = layer.cards.iter().position(|c| c.id == id) {
            if pos + 1 < layer.cards.len() {
                let card = layer.cards.remove(pos);
                if let Ok(kids) = layer.root.Children() {
                    let _ = kids.Remove(&card.surface.glass.root);
                    let _ = kids.InsertAtTop(&card.surface.glass.root);
                }
                layer.cards.push(card);
            }
        }
    }

    /// Updates only the actively dragged/resized widget visual without modifying config or input mask.
    pub fn preview_drag(&mut self, st: &State, motion: Motion, drag: &WidgetDrag) {
        let Some(layer) = (if drag.top { self.top.as_mut() } else { self.desktop.as_mut() }) else { return };
        let Some(card) = layer.cards.iter_mut().find(|c| c.id == drag.id) else { return };
        if drag.resizing {
            let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
            let what = card.surface.what.clone();
            let _ = card.surface.update(&cx, &what, drag.current_rect, 0, None);
        } else {
            card.surface.rect = drag.current_rect;
            let rad = views::radius(st, &card.surface.what, (drag.current_rect.w, drag.current_rect.h)) * self.scale;
            let _ = card.surface.glass.move_to(Shape { rect: px(drag.current_rect, self.scale), radius: rad }, None);
        }
    }

    /// Restores a cancelled drag back to `drag.start_rect` and resyncs the input region.
    pub fn cancel_drag(&mut self, st: &State, motion: Motion, drag: &WidgetDrag) {
        let Some(layer) = (if drag.top { self.top.as_mut() } else { self.desktop.as_mut() }) else { return };
        if let Some(card) = layer.cards.iter_mut().find(|c| c.id == drag.id) {
            if drag.resizing {
                let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
                let what = card.surface.what.clone();
                let _ = card.surface.update(&cx, &what, drag.start_rect, 0, None);
            } else {
                card.surface.rect = drag.start_rect;
                let rad = views::radius(st, &card.surface.what, (drag.start_rect.w, drag.start_rect.h)) * self.scale;
                let _ = card.surface.glass.move_to(Shape { rect: px(drag.start_rect, self.scale), radius: rad }, motion.follow());
            }
        }
        layer.mask(st, &self.m, self.scale);
    }

    /// Hit test `(x, y)` in logical monitor coordinates on the specified layer (`topmost`).
    pub fn hit(&self, topmost: bool, x: f32, y: f32) -> Option<(String, Rect, Option<Place>)> {
        let layer = if topmost { self.top.as_ref() } else { self.desktop.as_ref() }?;
        if !layer.visible {
            return None;
        }
        for card in layer.cards.iter().rev() {
            if let Some((lx, ly)) = card.surface.local(x, y) {
                return Some((card.id.clone(), card.surface.rect, card.surface.page.hit(lx, ly)));
            }
        }
        None
    }

    pub fn hovered_spot(&self) -> Option<(bool, String, Place)> {
        let Some((top, ref id, Some(place))) = self.hovered else { return None };
        Some((top, id.clone(), place))
    }

    pub fn spot(&self, topmost: bool, id: &str, place: Place) -> Option<(&Spot, Rect)> {
        let layer = if topmost { self.top.as_ref() } else { self.desktop.as_ref() }?;
        let card = layer.cards.iter().find(|c| c.id == id)?;
        Some((card.surface.page.spot(place)?, card.surface.page.place(place)?.offset(card.surface.rect.x, card.surface.rect.y)))
    }

    pub fn hover(&mut self, st: &State, motion: Motion, hit: Option<(bool, String, Option<Place>)>) {
        if hit == self.hovered {
            return;
        }
        let was = std::mem::replace(&mut self.hovered, hit.clone());
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        if let Some((top, id, _)) = was {
            let layer = if top { self.top.as_mut() } else { self.desktop.as_mut() };
            if let Some(card) = layer.and_then(|l| l.cards.iter_mut().find(|c| c.id == id)) {
                let _ = card.surface.page.hover(&cx, None);
            }
        }
        if let Some((top, id, place)) = hit {
            let layer = if top { self.top.as_mut() } else { self.desktop.as_mut() };
            if let Some(card) = layer.and_then(|l| l.cards.iter_mut().find(|c| c.id == id)) {
                let _ = card.surface.page.hover(&cx, place);
            }
        }
    }

    /// Triggers tactile press/release feedback on a widget spot.
    pub fn press(&mut self, st: &State, motion: Motion, top: bool, id: &str, place: Place, at: Option<(f32, f32)>) {
        let layer = if top { self.top.as_mut() } else { self.desktop.as_mut() };
        let Some(card) = layer.and_then(|l| l.cards.iter_mut().find(|c| c.id == id)) else { return };
        let local_at = at.map(|(x, y)| (x - card.surface.rect.x, y - card.surface.rect.y));
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let _ = card.surface.page.press(&cx, place, local_at);
    }

    /// Forwards a scroll wheel turn to the scrollable body inside the widget under `(x, y)`.
    pub fn scroll(&mut self, st: &State, motion: Motion, top: bool, x: f32, y: f32, turn: win::Wheel) -> bool {
        let layer = if top { self.top.as_mut() } else { self.desktop.as_mut() };
        let Some(layer) = layer.filter(|l| l.visible) else { return false };
        let Some(card) = layer.cards.iter_mut().rev().find(|c| c.surface.rect.contains(x, y)) else { return false };
        let Some((lx, ly)) = card.surface.local(x, y) else { return false };
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let what = card.surface.what.clone();
        card.surface.page.scroll(&cx, &what, Some((lx, ly)), turn).unwrap_or(false)
    }

    /// Repaints a single widget card (used when hover enters/leaves to reveal header controls or Minimal glass).
    pub fn repaint_card(&mut self, st: &State, motion: Motion, id: &str) {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let hovered = st.widget_hover.as_deref() == Some(id);
        for layer in [&mut self.desktop, &mut self.top].into_iter().flatten() {
            if let Some(card) = layer.cards.iter_mut().find(|c| c.id == id) {
                let want_bare = card.style == WidgetStyle::Minimal && !hovered;
                if card.bare != want_bare {
                    card.bare = want_bare;
                    let _ = card.surface.glass.bare(want_bare, motion.content_in());
                }
                let what = card.surface.what.clone();
                let _ = card.surface.update(&cx, &what, card.surface.rect, views::topic::VIEW, None);
                return;
            }
        }
    }

    pub fn zone(&self, st: &State, id: &str, r: Rect, x: f32, y: f32) -> HitZone {
        let locked = st.cfg.widgets.lock_all || st.cfg.widgets.widget(id).is_some_and(|w| w.locked);
        hit_zone(r, x, y, locked, st.rtl)
    }

    /// Applies an interactive drag or resize delta and returns the clamped/snapped target rect.
    pub fn apply_drag(&self, st: &State, drag: &WidgetDrag, x: f32, y: f32) -> Rect {
        let dx = x - drag.start_pointer.0;
        let dy = y - drag.start_pointer.1;
        let grid = st.cfg.widgets.grid_size;
        let do_snap = st.cfg.widgets.snap_grid;
        let (min_w, min_h, max_w, max_h) = st
            .cfg
            .widgets
            .widget(&drag.id)
            .map(|w| {
                let (mw, mh) = w.kind.min_size();
                let (xw, xh) = w.kind.max_size();
                (mw, mh, xw, xh)
            })
            .unwrap_or((220.0, 116.0, 580.0, 520.0));
        let area = self.safe_area(st);
        let bounds = rect(area.x, area.y, area.w.max(min_w), area.h.max(min_h));

        if drag.resizing {
            let nh = snap((drag.start_rect.h + dy).clamp(min_h, max_h), grid, do_snap).clamp(min_h, max_h);
            let target = if st.rtl {
                let nw = snap((drag.start_rect.w - dx).clamp(min_w, max_w), grid, do_snap).clamp(min_w, max_w);
                rect(drag.start_rect.right() - nw, drag.start_rect.y, nw, nh)
            } else {
                let nw = snap((drag.start_rect.w + dx).clamp(min_w, max_w), grid, do_snap).clamp(min_w, max_w);
                rect(drag.start_rect.x, drag.start_rect.y, nw, nh)
            };
            clamp_rect(target, bounds)
        } else {
            let nx = snap(drag.start_rect.x + dx, grid, do_snap);
            let ny = snap(drag.start_rect.y + dy, grid, do_snap);
            clamp_rect(rect(nx, ny, drag.start_rect.w, drag.start_rect.h), bounds)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn sync_layer(
    layer: &mut WidgetLayerHost,
    gfx: &Rc<Gfx>,
    style: &GlassStyle,
    solid_style: &GlassStyle,
    lens: &Lens,
    m: &Monitor,
    scale: f32,
    ctx: Ctx,
    st: &State,
    motion: Motion,
    area: Rect,
    items: &[&DesktopWidget],
    dirty: u32,
    active_drag: Option<&WidgetDrag>,
) -> Result<()> {
    let cx = Cx { gfx, st, motion, ctx, scale, lens };
    let screen_px = (m.w as f32, m.h as f32);
    let kids = layer.root.Children()?;
    let dragging_this_layer = active_drag.is_some_and(|d| d.top == layer.topmost);

    // Keep existing cards in their current visual Z-order so click-to-raise stays on top.
    let mut kept: Vec<CardEntry> = Vec::with_capacity(items.len());
    for card in std::mem::take(&mut layer.cards) {
        if let Some(w) = items.iter().copied().find(|w| w.id == card.id) {
            let mut card = card;
            let is_dragged = active_drag.is_some_and(|d| d.id == w.id && d.top == layer.topmost);
            let r = if let Some(d) = active_drag.filter(|d| d.id == w.id && d.top == layer.topmost) { d.current_rect } else { w.resolve_in(area) };
            let what = What::DeskWidget(w.id.clone());
            let opacity = (w.opacity * st.cfg.widgets.opacity).clamp(0.25, 1.0);
            let gstyle = if w.style == WidgetStyle::Solid { solid_style } else { style };
            let bare = w.style == WidgetStyle::Minimal && st.widget_hover.as_deref() != Some(w.id.as_str());
            if card.style != w.style {
                card.style = w.style;
                let pal = palette_for_style(&st.pal, w.style);
                let _ = card.surface.glass.style(gstyle, &pal);
            }
            let spring = if !is_dragged && card.surface.rect != r { motion.follow() } else { None };
            let _ = card.surface.update(&cx, &what, r, dirty, spring);
            if (card.opacity - opacity).abs() > 0.001 {
                let _ = card.surface.glass.root.SetOpacity(opacity);
                card.opacity = opacity;
            }
            if card.bare != bare {
                let _ = card.surface.glass.bare(bare, motion.content_in());
                card.bare = bare;
            }
            kept.push(card);
        } else {
            let _ = kids.Remove(&card.surface.glass.root);
        }
    }
    for w in items {
        if kept.iter().any(|c| c.id == w.id) {
            continue;
        }
        let r = if let Some(d) = active_drag.filter(|d| d.id == w.id && d.top == layer.topmost) { d.current_rect } else { w.resolve_in(area) };
        let what = What::DeskWidget(w.id.clone());
        let opacity = (w.opacity * st.cfg.widgets.opacity).clamp(0.25, 1.0);
        let gstyle = if w.style == WidgetStyle::Solid { solid_style } else { style };
        let bare = w.style == WidgetStyle::Minimal && st.widget_hover.as_deref() != Some(w.id.as_str());
        let s = Surface::new(&cx, gstyle, screen_px, &what, r, (0.5, 0.5))?;
        if w.style == WidgetStyle::Frosted {
            let pal = palette_for_style(&st.pal, w.style);
            let _ = s.glass.style(gstyle, &pal);
        }
        kids.InsertAtTop(&s.glass.root)?;
        let _ = s.glass.show();
        let _ = s.glass.root.SetOpacity(opacity);
        let _ = s.glass.bare(bare, Duration::ZERO);
        kept.push(CardEntry { id: w.id.clone(), surface: s, style: w.style, opacity, bare });
    }
    layer.cards = kept;
    if !dragging_this_layer {
        layer.mask(st, m, scale);
    }
    Ok(())
}
