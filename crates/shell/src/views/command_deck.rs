//! Futuristic 2050 Desktop Control Deck HUD: active window neuro-control (always-on-top, live opacity,
//! precision spatial snap zones), multi-window spatial tiling with reversible undo, instant workspace
//! scenes, desktop icon visibility, Zen focus mode, instant display sleep, and live ≤ 5% telemetry.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::memory::{format_cpu, format_mb, ram_percent, within_budget};
use smooth_core::spatial::{SnapZone, TileLayout, WorkspaceScene};
use smooth_core::Rect;

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let sp = st.cfg.spatial;
    let h: f32 = if !sp.enabled {
        236.0
    } else {
        let mut total = 32.0 + 34.0 + 8.0; // padding + header
        if sp.window_pin || sp.window_opacity || sp.snap_zones {
            let mut card_h = 20.0 + 26.0;
            if sp.window_opacity {
                card_h += 8.0 + 26.0;
            }
            if sp.snap_zones {
                card_h += 8.0 + 28.0 + 6.0 + 28.0;
            }
            total += card_h + 10.0;
        }
        if sp.tiling {
            total += 20.0 + 6.0 + 34.0 + 12.0;
        }
        if sp.scenes {
            total += 20.0 + 6.0 + 58.0 + 12.0;
        }
        total += 20.0 + 6.0 + 34.0 + 6.0 + 34.0 + 12.0; // desktop & system controls
        total += 20.0 + 6.0 + 34.0; // collective control strip
        total
    };
    (664.0_f32.min(ctx.w - 32.0), h.min(ctx.h - 76.0))
}

fn target_window(st: &State) -> Option<&smooth_platform::wins::Win> {
    if st.active != 0 {
        if let Some(w) = st.wins.iter().find(|w| w.hwnd == st.active) {
            return Some(w);
        }
    }
    st.wins.iter().find(|w| !w.minimized && w.monitor == st.monitor).or_else(|| st.wins.iter().find(|w| !w.minimized))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let sp = st.cfg.spatial;
    let mut a = ui.p.area().inset(18.0, 16.0);

    // ===== 1. FUTURISTIC HEADER BAR =====
    let mut head = a.cut_top(34.0);
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Close"), Act::Close);
    head.cut_right(4.0);
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::SETTINGS, tr("Control Deck 2050"), Act::Open(What::Settings(Page::Spatial)));
    head.cut_right(8.0);

    // Live <= 5% telemetry badge in header
    let ok = within_budget(st.own_cpu, ram_percent(st.own_ram_bytes, st.total_ram_bytes));
    let tele = format!("CPU {} · RAM {}", format_cpu(st.own_cpu), format_mb(st.own_ram_bytes));
    let tw = (ui.p.measure(&tele, 10.5, 600) + 20.0).min(180.0);
    let tele_r = head.cut_right(tw).center(tw, 24.0);
    ui.plate(tele_r, 12.0, if ok { c.good.alpha(0.16) } else { c.warn.alpha(0.18) });
    ui.center(&tele, tele_r, 10.5, 600, if ok { c.good } else { c.warn });
    head.cut_right(8.0);

    // Spatial 2050 badge + title
    let badge = head.cut_left(46.0).center(46.0, 22.0);
    ui.plate(badge, 11.0, c.accent.alpha(0.22));
    ui.center("2050", badge, 10.5, 700, c.accent);
    head.cut_left(8.0);
    ui.text(tr("Desktop Control Deck"), head, 16.0, 700, c.text);

    a.cut_top(8.0);

    if !sp.enabled {
        let card = a.inset(12.0, 8.0);
        ui.plate(card, 14.0, c.card);
        let mut inner = card.inset(18.0, 16.0);
        ui.p.icon(g::BOLT, inner.cut_top(28.0).center(24.0, 24.0), 22.0, c.faint);
        inner.cut_top(6.0);
        ui.center(tr("Control Deck 2050 is paused"), inner.cut_top(24.0), 14.0, 700, c.text);
        inner.cut_top(4.0);
        ui.center(tr("Master switch for all futuristic desktop, window, and scene controls"), inner.cut_top(20.0), 12.0, 400, c.dim);
        inner.cut_top(14.0);
        let btns = inner.cut_top(34.0).center(340.0_f32.min(inner.w), 34.0).columns(2, 10.0);
        ui.button(btns[0], Some(g::BOLT), tr("Enable all"), Kind::Primary, Act::SpatialSetAll(true));
        ui.button(btns[1], Some(g::SETTINGS), tr("Settings"), Kind::Normal, Act::Open(What::Settings(Page::Spatial)));
        return;
    }

    // ===== 2. ACTIVE WINDOW NEURO-CONTROL CARD =====
    if sp.window_pin || sp.window_opacity || sp.snap_zones {
        let mut card_h = 20.0 + 26.0;
        if sp.window_opacity {
            card_h += 8.0 + 26.0;
        }
        if sp.snap_zones {
            card_h += 8.0 + 28.0 + 6.0 + 28.0;
        }
        let win_card = a.cut_top(card_h);
        ui.plate(win_card, 14.0, c.card);
        let mut wc = win_card.inset(12.0, 10.0);

        let active = target_window(st);
        let hwnd = active.map_or(0, |w| w.hwnd);
        let pinned = hwnd != 0 && smooth_platform::wins::is_topmost(hwnd);
        let opacity = if hwnd != 0 { smooth_platform::wins::window_opacity(hwnd) } else { 100 };

        let mut top_row = wc.cut_top(26.0);
        if let Some(w) = active {
            if let Some(app_id) = st.owner.get(&w.hwnd) {
                let ic = top_row.cut_left(22.0).center(20.0, 20.0);
                ui.picture(&IconRef::App(app_id.clone()), ic);
                top_row.cut_left(6.0);
            } else {
                ui.p.icon(g::WINDOW, top_row.cut_left(20.0), 14.0, c.accent);
                top_row.cut_left(6.0);
            }
            // Pin & Next monitor quick actions on right
            let next_r = top_row.cut_right(94.0);
            ui.button(next_r, Some(g::SCREEN), tr("Next screen"), Kind::Quiet, Act::WinNextMonitor(hwnd));
            if sp.window_pin {
                top_row.cut_right(6.0);
                let pin_r = top_row.cut_right(104.0);
                ui.button(
                    pin_r,
                    Some(if pinned { g::UNPIN } else { g::PIN }),
                    if pinned { tr("Unpin window") } else { tr("Pin on top") },
                    if pinned { Kind::Primary } else { Kind::Normal },
                    Act::WinPinTop(hwnd),
                );
            }
            top_row.cut_right(8.0);
            let title = if w.title.is_empty() { tr("Active window") } else { w.title.as_str() };
            ui.text(title, top_row, 13.0, 600, c.text);
        } else {
            ui.p.icon(g::WINDOW, top_row.cut_left(20.0), 14.0, c.faint);
            top_row.cut_left(6.0);
            ui.text(tr("No active window selected"), top_row, 12.5, 600, c.faint);
        }

        if sp.window_opacity {
            wc.cut_top(8.0);
            // Live glass opacity strip for any Windows application
            let mut op_row = wc.cut_top(26.0);
            let op_lbl = format!("{}: {}%", tr("Window opacity"), opacity);
            let olw = ui.p.measure(&op_lbl, 11.5, 600) + 12.0;
            ui.text(&op_lbl, op_row.cut_left(olw), 11.5, 600, c.dim);
            let presets = [100u8, 88, 75, 60];
            let op_cols = op_row.columns(presets.len(), 6.0);
            for (pct, col) in presets.into_iter().zip(op_cols) {
                let active_pct = (opacity as i16 - pct as i16).abs() <= 4;
                let lbl = format!("{pct}%");
                ui.button(col, None, &lbl, if active_pct { Kind::Primary } else { Kind::Quiet }, if hwnd != 0 { Act::WinOpacity(hwnd, pct) } else { Act::None });
            }
        }

        if sp.snap_zones {
            wc.cut_top(8.0);
            // Spatial Snap Matrix (2 crisp rows)
            let snap_row1 = wc.cut_top(28.0);
            let zones1 = [SnapZone::LeftHalf, SnapZone::CenterFocus, SnapZone::RightHalf, SnapZone::LeftTwoThirds, SnapZone::RightThird];
            for (z, col) in zones1.into_iter().zip(snap_row1.columns(zones1.len(), 6.0)) {
                ui.button(col, None, tr(z.label()), if z == SnapZone::CenterFocus { Kind::Primary } else { Kind::Normal }, if hwnd != 0 { Act::WinSnap(hwnd, z) } else { Act::None });
            }
            wc.cut_top(6.0);
            let snap_row2 = wc.cut_top(28.0);
            let zones2 = [SnapZone::TopLeft, SnapZone::TopRight, SnapZone::BottomLeft, SnapZone::BottomRight, SnapZone::Maximize];
            for (z, col) in zones2.into_iter().zip(snap_row2.columns(zones2.len(), 6.0)) {
                ui.button(col, None, tr(z.label()), Kind::Quiet, if hwnd != 0 { Act::WinSnap(hwnd, z) } else { Act::None });
            }
        }

        a.cut_top(10.0);
    }

    // ===== 3. SPATIAL MULTI-WINDOW TILING ENGINE =====
    if sp.tiling {
        let mut tile_head = a.cut_top(20.0);
        let visible_count = st.wins.iter().filter(|w| !w.minimized && w.monitor == st.monitor).count();
        let count_lbl = format!("{} {}", visible_count, tr("windows"));
        let cw = ui.p.measure(&count_lbl, 11.0, 600) + 6.0;
        ui.right(&count_lbl, tile_head.cut_right(cw), 11.0, 600, c.faint);
        ui.text(tr("Spatial window tiling"), tile_head, 12.0, 700, c.dim);
        a.cut_top(6.0);

        let tile_row = a.cut_top(34.0);
        let tile_cols = tile_row.columns(5, 6.0);
        for (layout, col) in TileLayout::ALL.into_iter().zip(&tile_cols[..4]) {
            ui.button(*col, Some(g::ARRANGE), tr(layout.label()), Kind::Normal, Act::TileWindows(layout));
        }
        let has_undo = !st.layout_undo.is_empty();
        ui.button(tile_cols[4], Some(g::BACK), tr("Undo layout"), if has_undo { Kind::Primary } else { Kind::Quiet }, if has_undo { Act::UndoLayout } else { Act::None });

        a.cut_top(12.0);
    }

    // ===== 4. ONE-CLICK WORKSPACE SCENES =====
    if sp.scenes {
        ui.text(tr("Workspace scenes"), a.cut_top(20.0), 12.0, 700, c.dim);
        a.cut_top(6.0);
        let scene_row = a.cut_top(58.0);
        for (scene, col) in WorkspaceScene::ALL.into_iter().zip(scene_row.columns(WorkspaceScene::ALL.len(), 6.0)) {
            let on = st.active_scene == Some(scene);
            draw_scene_card(ui, col, scene, on);
        }

        a.cut_top(12.0);
    }

    // ===== 5. DESKTOP & SYSTEM MASTERY =====
    ui.text(tr("Desktop & system controls"), a.cut_top(20.0), 12.0, 700, c.dim);
    a.cut_top(6.0);

    let icons_on = st.desktop_icons;
    let awake = smooth_platform::power::is_awake();
    let mut quick_ops: Vec<(char, &'static str, Kind, Act)> = Vec::with_capacity(4);
    if sp.desktop_icons {
        quick_ops.push((
            if icons_on { g::HIDE } else { g::ISLANDS },
            if icons_on { tr("Hide desktop icons") } else { tr("Show desktop icons") },
            if !icons_on { Kind::Primary } else { Kind::Normal },
            Act::ToggleDesktopIcons,
        ));
    }
    if sp.zen_mode {
        quick_ops.push((g::MOON, tr("Zen focus"), if st.zen_mode { Kind::Primary } else { Kind::Normal }, Act::ToggleZenMode));
    }
    quick_ops.push((g::SUN, tr("Keep awake"), if awake { Kind::Primary } else { Kind::Normal }, Act::KeepAwake));
    if sp.display_sleep {
        quick_ops.push((g::POWER, tr("Turn off display"), Kind::Normal, Act::TurnOffDisplay));
    }
    let sys_row1 = a.cut_top(34.0);
    let quick_cols = sys_row1.columns(4.min(quick_ops.len()).max(1), 6.0);
    for ((glyph, label, kind, act), col) in quick_ops.into_iter().zip(quick_cols) {
        ui.button(col, Some(glyph), label, kind, act);
    }

    a.cut_top(6.0);
    let sys_row2 = a.cut_top(34.0);
    let r2 = sys_row2.columns(4, 6.0);
    ui.button(r2[0], Some(g::ARRANGE), tr("Auto-arrange widgets"), Kind::Quiet, Act::WidgetArrange);
    ui.button(r2[1], Some(g::MEMORY), tr("Trim memory"), Kind::Quiet, Act::TrimMemory);
    ui.button(r2[2], Some(g::SETTINGS), tr("Manage widgets"), Kind::Quiet, Act::Open(What::Settings(Page::Widgets)));
    ui.button(r2[3], Some(g::LOCK), tr("Lock"), Kind::Quiet, Act::Session(Session::Lock));

    a.cut_top(12.0);

    // ===== 6. COLLECTIVE MASTER CONTROL STRIP =====
    let mut coll_head = a.cut_top(20.0);
    let active_lbl = format!("{}/9 {}", sp.enabled_feature_count(), tr("active"));
    let aw = ui.p.measure(&active_lbl, 11.0, 600) + 6.0;
    ui.right(&active_lbl, coll_head.cut_right(aw), 11.0, 600, c.accent);
    ui.text(tr("Collective control"), coll_head, 12.0, 700, c.dim);
    a.cut_top(6.0);

    let coll_row = a.cut_top(34.0);
    let cr = coll_row.columns(4, 6.0);
    ui.button(cr[0], Some(g::BOLT), tr("System boost"), Kind::Primary, Act::SystemBoost);
    ui.button(cr[1], Some(g::RESTART), tr("Reset all windows"), Kind::Normal, Act::ResetAllWindows);
    ui.button(cr[2], Some(g::SHIELD), tr("Safe restore all"), Kind::Normal, Act::SpatialSafeRestore);
    ui.button(cr[3], Some(g::CLOSE), tr("Disable all"), Kind::Quiet, Act::SpatialSetAll(false));
}

fn scene_glyph(s: WorkspaceScene) -> char {
    match s {
        WorkspaceScene::Coding => g::CODE,
        WorkspaceScene::Focus => g::MOON,
        WorkspaceScene::Cinema => g::PLAY,
        WorkspaceScene::Presentation => g::SCREEN,
        WorkspaceScene::Balanced => g::ISLANDS,
    }
}

fn draw_scene_card(ui: &mut Ui, r: Rect, scene: WorkspaceScene, active: bool) {
    let c = ui.c;
    ui.plate(r, 12.0, if active { c.accent.alpha(0.22) } else { c.card });
    let spot = ui.spot(r, tr(scene.label()), 12.0, Act::ApplyScene(scene));
    spot.tip = Some(tr(scene.subtitle()).into());
    spot.role = Role::Toggle(active);
    let mut inner = r.inset(8.0, 8.0);
    let top = inner.cut_top(20.0);
    ui.p.icon(scene_glyph(scene), top.center(18.0, 18.0), 15.0, if active { c.accent } else { c.text });
    inner.cut_top(4.0);
    ui.center(tr(scene.label()), inner, 11.5, 600, if active { c.accent } else { c.text });
}
