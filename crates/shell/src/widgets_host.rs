//! Persistent desktop widgets host: lightweight DirectComposition surfaces pinned cleanly
//! to the desktop (`HWND_BOTTOM`) or floating on top (`HWND_TOPMOST`), with tight click-through
//! input regions, drag-to-move with grid snapping, drag-to-resize, hover glow, and right-click menus.
use crate::state::{State, What};
use crate::surface::{px, Cx, Place, Surface};
use crate::ui::{Ctx, Spot};
use crate::views;
use crate::win;
use smooth_compose::parts::Lens;
use smooth_compose::{Backdrop, Bitmap, Gfx, GlassStyle, Layer};
use smooth_core::widgets::{clamp_rect, hit_zone, snap, DesktopWidget, HitZone, WidgetLayer};
use smooth_core::{rect, Rect};
use smooth_motion::Motion;
use smooth_platform::util::Monitor;
use std::rc::Rc;
use std::time::Instant;
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_numerics::Vector2;

/// One Z-order layer (either `Desktop` pinned behind app windows, or `Top` floating above them)
/// on a monitor. Created lazily only when at least one enabled widget uses this layer.
struct WidgetLayerHost {
    topmost: bool,
    show: isize,
    input: isize,
    input_bounds: (i32, i32, i32, i32),
    region: Vec<(i32, i32, i32, i32, i32)>,
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    cards: Vec<(String, Surface)>,
    visible: bool,
}

impl WidgetLayerHost {
    fn new(gfx: &Rc<Gfx>, m: &Monitor, topmost: bool) -> Result<Self> {
        let (show, input) = win::desk_pair(m.x, m.y, m.w, m.h, topmost)?;
        let init = || -> Result<Self> {
            let c = &gfx.compositor;
            let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(smooth_platform::util::hwnd(show), false)? };
            let root = c.CreateContainerVisual()?;
            root.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
            target.SetRoot(&root)?;
            win::visible(show, true);
            win::visible(input, true);
            if !topmost {
                smooth_platform::wins::desktop_pin(show, false);
                smooth_platform::wins::desktop_pin(input, false);
            }
            Ok(Self { topmost, show, input, input_bounds: (0, 0, 1, 1), region: vec![], _target: target, root, cards: vec![], visible: true })
        };
        init().inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }

    fn set_visible(&mut self, on: bool) {
        if self.visible != on {
            self.visible = on;
            win::visible(self.show, on);
            win::visible(self.input, on);
            if on && !self.topmost {
                smooth_platform::wins::desktop_pin(self.show, false);
                smooth_platform::wins::desktop_pin(self.input, false);
            }
        }
    }

    fn mask(&mut self, st: &State, m: &Monitor, scale: f32) {
        let mut v = Vec::with_capacity(self.cards.len());
        if self.visible {
            for (_, s) in &self.cards {
                let r = px(s.rect, scale);
                let rad = (views::radius(st, &s.what, (s.rect.w, s.rect.h)) * scale) as i32;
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

/// Manages persistent desktop widgets on the primary (or selected) monitor across both Z-order layers.
pub struct WidgetsHost {
    pub m: Monitor,
    pub scale: f32,
    pub ctx: Ctx,
    gfx: Rc<Gfx>,
    style: GlassStyle,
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
    pub resizing: bool,
    pub start_pointer: (f32, f32),
    pub start_rect: Rect,
}

impl WidgetsHost {
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor) -> Result<Self> {
        let scale = m.scale * st.cfg.general.size / 100.0;
        let shadow = (if st.pal.edge.is_some() { 0.0 } else { st.cfg.look.shadows / 100.0 } * if st.pal.dark { 0.85 } else { 0.45 }, st.cfg.look.corners / 100.0);
        Ok(Self {
            ctx: Ctx { apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale },
            m: m.clone(),
            scale,
            gfx: gfx.clone(),
            style: GlassStyle::new(gfx, Backdrop::Solid, scale, shadow, (0.0, 1.0))?,
            wall: None,
            lens: Lens::new(gfx)?,
            desktop: None,
            top: None,
            hovered: None,
        })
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
            None => Backdrop::Live,
        };
        let shadow = (if st.pal.edge.is_some() { 0.0 } else { st.cfg.look.shadows / 100.0 } * if st.pal.dark { 0.85 } else { 0.45 }, st.cfg.look.corners / 100.0);
        self.style = GlassStyle::new(&self.gfx, backdrop, self.scale, shadow, (0.0, 1.0))?;
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        for layer in [&mut self.desktop, &mut self.top].into_iter().flatten() {
            for (_, s) in &mut layer.cards {
                let _ = s.redo(&cx, &self.style);
            }
        }
        Ok(())
    }

    /// Synchronize all enabled desktop widgets across desktop-pinned and always-on-top layers.
    pub fn refresh(&mut self, st: &State, motion: Motion, dirty: u32, hidden_by_fullscreen: bool) -> Result<()> {
        let active = st.cfg.widgets.enabled && !hidden_by_fullscreen;
        let items: Vec<&DesktopWidget> = if active { st.cfg.widgets.items.iter().filter(|w| w.enabled).collect() } else { vec![] };

        let desk_items: Vec<&DesktopWidget> = items.iter().copied().filter(|w| w.layer == WidgetLayer::Desktop).collect();
        let top_items: Vec<&DesktopWidget> = items.iter().copied().filter(|w| w.layer == WidgetLayer::Top).collect();

        if desk_items.is_empty() {
            self.desktop = None;
        } else {
            if self.desktop.is_none() {
                self.desktop = Some(WidgetLayerHost::new(&self.gfx, &self.m, false)?);
            }
            if let Some(layer) = &mut self.desktop {
                layer.set_visible(true);
                sync_layer(layer, &self.gfx, &self.style, &self.lens, &self.m, self.scale, self.ctx, st, motion, &desk_items, dirty)?;
            }
        }

        if top_items.is_empty() {
            self.top = None;
        } else {
            if self.top.is_none() {
                self.top = Some(WidgetLayerHost::new(&self.gfx, &self.m, true)?);
            }
            if let Some(layer) = &mut self.top {
                layer.set_visible(true);
                sync_layer(layer, &self.gfx, &self.style, &self.lens, &self.m, self.scale, self.ctx, st, motion, &top_items, dirty)?;
            }
        }
        Ok(())
    }

    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        for layer in [&mut self.desktop, &mut self.top].into_iter().flatten() {
            for (_, s) in &mut layer.cards {
                if let Some(t) = s.tick(now) {
                    next = Some(next.map_or(t, |n| n.min(t)));
                }
            }
        }
        next
    }

    /// Keep desktop-pinned layer behind normal windows cleanly after shell/display events.
    pub fn maintain_zorder(&self) {
        if let Some(layer) = &self.desktop {
            if layer.visible {
                smooth_platform::wins::desktop_pin(layer.show, false);
                smooth_platform::wins::desktop_pin(layer.input, false);
            }
        }
    }

    /// Hit test `(x, y)` in logical monitor coordinates on the specified layer (`topmost`).
    pub fn hit(&self, topmost: bool, x: f32, y: f32) -> Option<(String, Rect, Option<Place>)> {
        let layer = if topmost { self.top.as_ref() } else { self.desktop.as_ref() }?;
        if !layer.visible {
            return None;
        }
        for (id, s) in layer.cards.iter().rev() {
            if let Some((lx, ly)) = s.local(x, y) {
                return Some((id.clone(), s.rect, s.page.hit(lx, ly)));
            }
        }
        None
    }

    pub fn spot(&self, topmost: bool, id: &str, place: Place) -> Option<(&Spot, Rect)> {
        let layer = if topmost { self.top.as_ref() } else { self.desktop.as_ref() }?;
        let (_, s) = layer.cards.iter().find(|(cid, _)| cid == id)?;
        Some((s.page.spot(place)?, s.page.place(place)?.offset(s.rect.x, s.rect.y)))
    }

    pub fn hover(&mut self, st: &State, motion: Motion, hit: Option<(bool, String, Option<Place>)>) {
        if hit == self.hovered {
            return;
        }
        let was = std::mem::replace(&mut self.hovered, hit.clone());
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        if let Some((top, id, _)) = was {
            let layer = if top { self.top.as_mut() } else { self.desktop.as_mut() };
            if let Some((_, s)) = layer.and_then(|l| l.cards.iter_mut().find(|(cid, _)| *cid == id)) {
                let _ = s.page.hover(&cx, None);
            }
        }
        if let Some((top, id, place)) = hit {
            let layer = if top { self.top.as_mut() } else { self.desktop.as_mut() };
            if let Some((_, s)) = layer.and_then(|l| l.cards.iter_mut().find(|(cid, _)| *cid == id)) {
                let _ = s.page.hover(&cx, place);
            }
        }
    }

    pub fn zone(&self, st: &State, id: &str, r: Rect, x: f32, y: f32) -> HitZone {
        let locked = st.cfg.widgets.lock_all || st.cfg.widgets.widget(id).is_some_and(|w| w.locked);
        hit_zone(r, x, y, locked)
    }

    /// Applies an interactive drag or resize delta and returns the clamped/snapped target rect.
    pub fn apply_drag(&self, st: &State, drag: &WidgetDrag, x: f32, y: f32) -> Rect {
        let dx = x - drag.start_pointer.0;
        let dy = y - drag.start_pointer.1;
        let grid = st.cfg.widgets.grid_size;
        let do_snap = st.cfg.widgets.snap_grid;
        let reserve = crate::layout::strip(st) + 8.0;
        let bounds = rect(12.0, 12.0, (self.ctx.w - 24.0).max(220.0), (self.ctx.h - reserve - 20.0).max(120.0));
        let (min_w, min_h, max_w, max_h) = st
            .cfg
            .widgets
            .widget(&drag.id)
            .map(|w| {
                let (mw, mh) = w.kind.min_size();
                let (xw, xh) = w.kind.max_size();
                (mw, mh, xw, xh)
            })
            .unwrap_or((210.0, 100.0, 560.0, 460.0));

        if drag.resizing {
            let nw = snap((drag.start_rect.w + dx).clamp(min_w, max_w), grid, do_snap).clamp(min_w, max_w);
            let nh = snap((drag.start_rect.h + dy).clamp(min_h, max_h), grid, do_snap).clamp(min_h, max_h);
            clamp_rect(rect(drag.start_rect.x, drag.start_rect.y, nw, nh), bounds)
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
    lens: &Lens,
    m: &Monitor,
    scale: f32,
    ctx: Ctx,
    st: &State,
    motion: Motion,
    items: &[&DesktopWidget],
    dirty: u32,
) -> Result<()> {
    let cx = Cx { gfx, st, motion, ctx, scale, lens };
    let screen_px = (m.w as f32, m.h as f32);
    let reserve = crate::layout::strip(st) + 8.0;
    let kids = layer.root.Children()?;

    let mut old = std::mem::take(&mut layer.cards);
    for w in items {
        let r = w.resolve_rect(ctx.w, ctx.h, 12.0, reserve);
        let what = What::DeskWidget(w.id.clone());
        let opacity = (w.opacity * st.cfg.widgets.opacity).clamp(0.25, 1.0);
        match old.iter().position(|(id, _)| *id == w.id) {
            Some(idx) => {
                let (_, mut s) = old.remove(idx);
                let _ = s.update(&cx, &what, r, dirty, None);
                let _ = s.glass.root.SetOpacity(opacity);
                layer.cards.push((w.id.clone(), s));
            }
            None => {
                let s = Surface::new(&cx, style, screen_px, &what, r, (0.5, 0.5))?;
                kids.InsertAtTop(&s.glass.root)?;
                let _ = s.glass.show();
                let _ = s.glass.root.SetOpacity(opacity);
                layer.cards.push((w.id.clone(), s));
            }
        }
    }
    for (_, s) in old {
        let _ = kids.Remove(&s.glass.root);
    }
    layer.mask(st, m, scale);
    Ok(())
}
