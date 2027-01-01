//! Persistent desktop widgets: Clock, System Monitor, AI Command Center, Live Weather,
//! Media Controller, Tasks & Focus, Quick Apps, Online Hub, and Quick Notes.
use super::bar::{degrees, limit, load_color, load_track, part, percent, sky_glyph, speed, utc};
use super::widgets::sky_name;
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::ai_apps::AiApp;
use smooth_core::i18n::{capital, tr, weekday_short};
use smooth_core::online::{format_price, github_summary};
use smooth_core::widgets::{format_world_time, DesktopWidget, WidgetKind, WidgetLayer, WidgetSize};
use smooth_core::{rect, Rect};
use smooth_platform::media::Cmd;

const PAD: f32 = 14.0;
const HEADER_H: f32 = 28.0;

pub fn icon_of(kind: WidgetKind) -> char {
    match kind {
        WidgetKind::Clock => g::CLOCK,
        WidgetKind::System => g::CPU,
        WidgetKind::AiHub => g::BOLT,
        WidgetKind::Weather => g::SUN,
        WidgetKind::Media => g::HEADPHONES,
        WidgetKind::Tasks => g::TODO,
        WidgetKind::Apps => g::APPS,
        WidgetKind::Online => g::GLOBE,
        WidgetKind::Notes => g::EDIT,
    }
}

pub fn label_of(kind: WidgetKind) -> &'static str {
    tr(kind.label())
}

pub fn size_label(s: WidgetSize) -> &'static str {
    match s {
        WidgetSize::Compact => tr("Compact"),
        WidgetSize::Medium => tr("Medium"),
        WidgetSize::Wide => tr("Wide"),
        WidgetSize::Large => tr("Large"),
    }
}

pub fn size(st: &State, id: &str) -> (f32, f32) {
    st.cfg.widgets.widget(id).map_or((296.0, 168.0), DesktopWidget::size_px)
}

pub fn topics_for(id: &str) -> u32 {
    use crate::views::topic::*;
    match id {
        "clock" => CLOCK | SECOND | AGENDA | VIEW,
        "system" => STATS | POWER | VIEW,
        "ai_hub" => LIMITS | APPS | CLOCK | VIEW,
        "weather" => WEATHER | VIEW,
        "media" => MEDIA | SOUND | ICONS | VIEW,
        "tasks" => LISTS | TIMER | CLOCK | VIEW,
        "apps" => APPS | ICONS | VIEW,
        "online" => ONLINE | GITHUB | NET | CLOCK | VIEW,
        "notes" => VIEW | EDIT,
        _ => ALL,
    }
}

pub fn draw(ui: &mut Ui, id: &str) {
    let Some(w) = ui.st.cfg.widgets.widget(id).cloned() else { return };
    let c = ui.c;
    let full = ui.p.area();
    let mut a = full.inset(PAD, 11.0);

    // Header strip: icon, title, and compact hover-friendly controls (pin top, lock, size, menu).
    let mut head = a.cut_top(HEADER_H);
    let locked = w.locked || ui.st.cfg.widgets.lock_all;
    let top = w.layer == WidgetLayer::Top;

    // Right-aligned micro control buttons inside header.
    let menu_r = head.cut_right(24.0).center(22.0, 22.0);
    ui.icon_button(menu_r, g::MORE, tr("Widget options"), Act::Open(What::Menu(Menu::DeskWidget(w.id.clone()))));
    let size_r = head.cut_right(24.0).center(22.0, 22.0);
    ui.icon_button(size_r, g::SCREEN, tr("Cycle size"), Act::WidgetCycleSize(w.id.clone()));
    let lock_r = head.cut_right(24.0).center(22.0, 22.0);
    let lock_btn = ui.icon_button(lock_r, if locked { g::LOCK } else { g::EDIT }, if locked { tr("Unlock widget") } else { tr("Lock widget") }, Act::WidgetLock(w.id.clone()));
    lock_btn.role = Role::Toggle(locked);
    let pin_r = head.cut_right(24.0).center(22.0, 22.0);
    let pin_btn = ui.icon_button(pin_r, if top { g::UNPIN } else { g::PIN }, if top { tr("Pin to desktop") } else { tr("Pin on top") }, Act::WidgetPinTop(w.id.clone()));
    pin_btn.role = Role::Toggle(top);

    ui.p.icon(icon_of(w.kind), head.cut_left(18.0), 13.0, if top { c.accent } else { c.dim });
    head.cut_left(6.0);
    let title = if w.title.trim().is_empty() { label_of(w.kind) } else { w.title.as_str() };
    ui.text(title, head, 12.5, 600, c.text);

    // Subtle divider under header.
    ui.p.fill(rect(a.x, a.y + 1.0, a.w, 1.0), 0.0, c.line);
    a.cut_top(8.0);

    match w.kind {
        WidgetKind::Clock => draw_clock(ui, a, &w),
        WidgetKind::System => draw_system(ui, a),
        WidgetKind::AiHub => draw_ai_hub(ui, a),
        WidgetKind::Weather => draw_weather(ui, a),
        WidgetKind::Media => draw_media(ui, a),
        WidgetKind::Tasks => draw_tasks(ui, a),
        WidgetKind::Apps => draw_apps(ui, a, &w),
        WidgetKind::Online => draw_online(ui, a),
        WidgetKind::Notes => draw_notes(ui, a, &w),
    }

    // Subtle resize corner indicator when unlocked.
    if !locked {
        let gx = full.right() - 10.0;
        let gy = full.bottom() - 10.0;
        ui.p.circle(gx, gy, 1.6, c.faint.alpha(0.55));
        ui.p.circle(gx - 5.0, gy, 1.3, c.faint.alpha(0.35));
        ui.p.circle(gx, gy - 5.0, 1.3, c.faint.alpha(0.35));
    }
}

fn draw_clock(ui: &mut Ui, mut a: Rect, w: &DesktopWidget) {
    let (st, c) = (ui.st, ui.c);
    let time = st.bar_clock(st.now);
    let big = if a.h >= 120.0 { 36.0 } else { 28.0 };
    ui.text(&time, a.cut_top(big + 8.0), big, 600, c.text);

    let today = st.today();
    let date_line = match st.second(today) {
        Some(sec) => format!("{}  ·  {} {}", st.long_date(today), sec.number, sec.month),
        None => st.long_date(today),
    };
    ui.text(&date_line, a.cut_top(20.0), 12.5, 400, c.dim);

    // Upcoming event preview if there's room.
    if a.h >= 54.0 {
        let agenda = st.agenda(today);
        if let Some(ev) = agenda.iter().find(|e| e.1 >= st.now) {
            a.cut_top(4.0);
            let row = a.cut_top(24.0);
            ui.plate(row, 8.0, c.card);
            let mut inner = row.inset(8.0, 0.0);
            let when = st.clock(smooth_core::date::minutes(ev.0));
            ui.text(&when, inner.cut_left(46.0), 11.5, 600, c.accent);
            ui.text(&ev.2, inner, 11.5, 400, c.text);
        }
    }

    // World clocks footer strip.
    if !w.zones.is_empty() && a.h >= 34.0 {
        let row = a.cut_bottom(32.0);
        let utc_secs = utc(st);
        let cols = w.zones.len().min(3);
        for (z, col_r) in w.zones.iter().take(cols).zip(row.columns(cols, 6.0)) {
            ui.plate(col_r, 9.0, c.card);
            let t = format_world_time(utc_secs, z.offset_mins, st.h24());
            ui.center(&z.label, rect(col_r.x, col_r.y + 2.0, col_r.w, 13.0), 10.0, 600, c.faint);
            ui.center(&t, rect(col_r.x, col_r.y + 15.0, col_r.w, 15.0), 11.5, 600, c.text);
        }
    }
}

fn draw_system(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let s = &st.stats;
    let ram = part(s.mem_used, s.mem_total);
    let gpu = s.gpus.first().map(|g| g.load);

    // Compact CPU / RAM / GPU meters.
    let meter_row = |ui: &mut Ui, a: &mut Rect, label: &str, v: f32, detail: &str| {
        if a.h < 28.0 {
            return;
        }
        let mut r = a.cut_top(28.0);
        let mut top = r.cut_top(16.0);
        let dw = ui.p.measure(detail, 11.5, 600) + 4.0;
        ui.right(detail, top.cut_right(dw), 11.5, 600, if v > 0.85 { c.warn } else { c.text });
        ui.text(label, top, 11.5, 400, c.dim);
        let bar = rect(r.x, r.y + 3.0, r.w, 5.0);
        ui.p.fill(bar, 2.5, load_track(&c, v));
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v.clamp(0.0, 1.0)).max(5.0), 5.0), 2.5, load_color(&c, v));
        a.cut_top(4.0);
    };

    meter_row(ui, &mut a, tr("Processor"), s.cpu, &percent(s.cpu));
    meter_row(ui, &mut a, tr("Memory"), ram, &format!("{} ({})", percent(ram), bytes(s.mem_used)));
    if let Some(g) = gpu {
        meter_row(ui, &mut a, tr("Graphics card"), g, &percent(g));
    }
    if a.h >= 24.0 && (s.down > 0.0 || s.up > 0.0) {
        let net = a.cut_top(20.0);
        let down = format!("↓ {}", speed(&st.cfg.bar, s.down));
        let up = format!("↑ {}", speed(&st.cfg.bar, s.up));
        let cols = net.columns(2, 6.0);
        ui.text(&down, cols[0], 11.5, 600, c.accent);
        ui.right(&up, cols[1], 11.5, 600, c.good);
        a.cut_top(4.0);
    }

    // Smooth <= 5% CPU/RAM eco badge + 1-click Trim button.
    if a.h >= 30.0 {
        let foot = a.cut_bottom(30.0);
        ui.plate(foot, 10.0, c.card);
        let mut inner = foot.inset(8.0, 0.0);
        let trim = tr("Trim");
        let bw = ui.p.measure(trim, 11.0, 600) + 16.0;
        ui.button(inner.cut_right(bw).center(bw, 22.0), None, trim, Kind::Quiet, Act::TrimMemory);
        inner.cut_right(4.0);
        let ram_pct = smooth_core::memory::ram_percent(st.own_ram_bytes, st.total_ram_bytes.max(st.stats.mem_total));
        let ok = smooth_core::memory::within_budget(st.own_cpu, ram_pct);
        let cpu_s = smooth_core::memory::format_cpu(st.own_cpu);
        let ram_s = smooth_core::memory::format_mb(st.own_ram_bytes);
        let label = format!("{}: {cpu_s} · {ram_s}", smooth_core::APP);
        ui.p.circle(inner.x + 4.0, inner.cy(), 3.2, if ok { c.good } else { c.warn });
        inner.cut_left(12.0);
        ui.text(&label, inner, 11.0, 600, if ok { c.good } else { c.warn });
    }
}

fn draw_ai_hub(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let apps = st.merged_ai_apps();
    let now = utc(st);

    // Top summary pill + refresh button.
    let mut bar = a.cut_top(24.0);
    ui.icon_button(bar.cut_right(24.0).center(22.0, 22.0), g::REFRESH, tr("Refresh AI tools"), Act::RefreshAiApps);
    let running = apps.iter().filter(|x| x.running).count();
    let waiting: usize = apps.iter().map(|x| x.waiting_agents).sum();
    let summary = if waiting > 0 {
        format!("{} · {} {}", tr("{} detected").replace("{}", &apps.len().to_string()), waiting, tr("waiting"))
    } else if running > 0 {
        format!("{} · {} {}", tr("{} detected").replace("{}", &apps.len().to_string()), running, tr("Running"))
    } else {
        tr("{} detected").replace("{}", &apps.len().to_string())
    };
    ui.text(&summary, bar, 11.5, 600, if waiting > 0 { c.warn } else { c.dim });
    a.cut_top(6.0);

    if apps.is_empty() {
        let foot = a.cut_bottom(30.0);
        ui.center(tr("No AI tools detected yet"), a, 12.0, 400, c.faint);
        ui.button(foot, None, tr("Configure AI Hub"), Kind::Normal, Act::Open(What::Settings(Page::Ai)));
        return;
    }

    let row_h = 46.0;
    let max_rows = ((a.h / (row_h + 6.0)).floor() as usize).clamp(1, 5);
    for app in apps.iter().take(max_rows) {
        let r = a.cut_top(row_h);
        a.cut_top(6.0);
        draw_ai_card(ui, r, app, now);
    }
}

fn draw_ai_card(ui: &mut Ui, r: Rect, app: &AiApp, now: i64) {
    let (st, c) = (ui.st, ui.c);
    ui.plate(r, 11.0, c.card);
    let mut inner = r.inset(10.0, 6.0);
    let mut top = inner.cut_top(17.0);

    // Status dot: amber if agent waits, green if running, accent if limits exist, faint otherwise.
    let dot = if app.waiting_agents > 0 {
        c.warn
    } else if app.running {
        c.good
    } else if app.plan.is_some() {
        c.accent
    } else {
        c.faint
    };
    ui.p.circle(top.x + 4.0, top.cy(), 3.2, dot);
    top.cut_left(12.0);

    // Right-side summary badge (limit % or model count or running state).
    let badge = if let Some(p) = &app.plan {
        if let Some(w) = p.windows.first() {
            let cur = w.current(now);
            limit(&st.cfg.ai, cur.used)
        } else if let Some(b) = &p.balance {
            b.text()
        } else {
            tr("Ready").into()
        }
    } else if !app.models.is_empty() {
        tr("{} models").replace("{}", &app.models.len().to_string())
    } else if app.running {
        tr("Running").into()
    } else {
        tr(app.kind.label()).into()
    };
    let bw = ui.p.measure(&badge, 11.0, 600) + 4.0;
    ui.right(&badge, top.cut_right(bw), 11.0, 600, if app.waiting_agents > 0 { c.warn } else { c.accent });
    ui.text(&app.name, top, 12.5, 600, c.text);

    // Bottom line: either limit progress bar or model/features preview.
    if let Some(w) = app.plan.as_ref().and_then(|p| p.windows.first()) {
        let cur = w.current(now);
        let v = (cur.used / 100.0).clamp(0.0, 1.0);
        let shown = st.cfg.ai.shown(v);
        let sub_r = rect(inner.x, inner.y + 4.0, inner.w, 5.0);
        ui.p.fill(sub_r, 2.5, load_track(&c, v));
        if shown > 0.0 {
            ui.p.fill(rect(sub_r.x, sub_r.y, (sub_r.w * shown.min(1.0)).max(5.0), 5.0), 2.5, load_color(&c, v));
        }
    } else {
        let sub = if !app.status.is_empty() {
            app.status.clone()
        } else if !app.models.is_empty() {
            app.models.iter().take(2).cloned().collect::<Vec<_>>().join(" · ")
        } else {
            app.features.iter().take(2).copied().collect::<Vec<_>>().join(" · ")
        };
        ui.text(&sub, inner, 11.0, 400, c.dim);
    }

    if !app.exe.is_empty() || app.plan.is_some() {
        let act = if !app.exe.is_empty() { Act::LaunchAi(app.id.clone()) } else { Act::Open(What::Widget(smooth_core::config::Island::Ai)) };
        ui.spot(r, &app.name, 11.0, act);
    }
}

fn draw_weather(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else {
        let foot = a.cut_bottom(30.0);
        let msg = if !st.cfg.online.enabled {
            tr("Online mode is off")
        } else if st.cfg.weather.town.is_none() {
            tr("Choose a town for live weather")
        } else {
            tr("Loading weather…")
        };
        ui.center(msg, a, 12.0, 400, c.faint);
        ui.button(foot, None, tr("Weather settings"), Kind::Normal, Act::Open(What::Settings(Page::Feeds)));
        return;
    };
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    let mut top = a.cut_top(48.0);
    ui.p.text(sky_glyph(w.sky, w.day), top.cut_left(44.0), Ui::style(30.0, 400, c.text, Align::Left));
    ui.text(&degrees(st, w.temp), top.cut_left(74.0), 30.0, 600, c.text);
    ui.right(town, rect(top.x, top.y + 4.0, top.w, 18.0), 13.0, 600, c.text);
    ui.right(sky_name(w.sky), rect(top.x, top.y + 24.0, top.w, 16.0), 11.5, 400, c.dim);
    ui.spot(rect(a.x, a.y - 48.0, a.w, 48.0), tr("Weather"), 10.0, Act::Open(What::Weather));

    if a.h >= 22.0 {
        let facts = format!("{} {}  ·  {} {:.0}%  ·  {:.0} {}", tr("Feels like"), degrees(st, w.feels), tr("Humidity"), w.humidity.round(), w.wind, tr("km/h"));
        ui.text(&facts, a.cut_top(18.0), 11.0, 400, c.dim);
    }

    if a.h >= 44.0 && !w.days.is_empty() {
        a.cut_top(6.0);
        let row = a.cut_bottom(42.0);
        let cols = w.days.len().min(4);
        for (d, r) in w.days.iter().take(cols).zip(row.columns(cols, 5.0)) {
            ui.plate(r, 9.0, c.card);
            let day = capital(weekday_short(d.date.weekday())).trim_end_matches('.').to_string();
            ui.center(&day, rect(r.x, r.y + 2.0, r.w, 13.0), 10.0, 600, c.faint);
            ui.p.text(sky_glyph(d.sky, true), rect(r.x, r.y + 14.0, r.w, 14.0), Ui::style(12.0, 400, c.text, Align::Center));
            ui.center(&degrees(st, d.high), rect(r.x, r.y + 27.0, r.w, 13.0), 10.5, 600, c.text);
        }
    }
}

fn draw_media(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = st.music() else {
        ui.center(tr("Nothing is playing"), a, 12.5, 400, c.faint);
        return;
    };
    let mut top = a.cut_top(48.0);
    let art = top.cut_left(46.0).center(44.0, 44.0);
    if let Some(cover) = &st.cover {
        ui.p.image(&cover.1, art, 9.0, 1.0);
    } else {
        ui.plate(art, 9.0, c.card);
        ui.p.icon(g::HEADPHONES, art, 18.0, c.dim);
    }
    top.cut_left(10.0);
    ui.text(&t.title, rect(top.x, top.y + 4.0, top.w, 20.0), 13.5, 600, c.text);
    ui.text(&t.artist, rect(top.x, top.y + 25.0, top.w, 16.0), 11.5, 400, c.dim);

    // Optional synced lyrics line.
    if a.h >= 54.0 {
        if let Some(line) = st.line().and_then(|i| st.lyrics.as_ref()?.get(i)).filter(|l| !l.text.is_empty()) {
            a.cut_top(4.0);
            ui.text(&line.text, a.cut_top(18.0), 11.5, 400, c.accent);
        }
    }

    // Progress bar.
    if t.duration > 1.0 && a.h >= 38.0 {
        a.cut_top(4.0);
        let prog = (t.now() / t.duration).clamp(0.0, 1.0) as f32;
        let bar = a.cut_top(6.0);
        ui.p.fill(rect(bar.x, bar.y + 1.0, bar.w, 4.0), 2.0, c.track);
        ui.p.fill(rect(bar.x, bar.y + 1.0, (bar.w * prog).max(4.0), 4.0), 2.0, c.accent);
    }

    // Transport buttons.
    if a.h >= 32.0 {
        let row = a.cut_bottom(32.0).center(132.0, 30.0);
        let cols = row.columns(3, 8.0);
        ui.icon_button(cols[0], g::PREV, tr("Previous"), Act::Media(Cmd::Prev));
        ui.button(cols[1], Some(if t.playing { g::PAUSE } else { g::PLAY }), "", Kind::Primary, Act::Media(Cmd::Toggle));
        ui.icon_button(cols[2], g::NEXT, tr("Next"), Act::Media(Cmd::Next));
    }
}

fn draw_tasks(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    // Top focus / timer quick strip.
    let timer_row = a.cut_top(30.0);
    ui.plate(timer_row, 10.0, c.card);
    let mut inner = timer_row.inset(8.0, 0.0);
    if let Some(t) = &st.timer {
        let (shown, _) = t.shown();
        ui.icon_button(inner.cut_right(24.0).center(22.0, 22.0), g::STOP, tr("Stop"), Act::TimerStop);
        ui.icon_button(inner.cut_right(24.0).center(22.0, 22.0), if t.paused.is_some() { g::PLAY } else { g::PAUSE }, tr("Pause"), Act::TimerPause);
        ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, inner.cut_left(18.0), 13.0, c.accent);
        inner.cut_left(6.0);
        ui.text(&shown, inner, 13.0, 600, c.text);
    } else {
        let label = format!("{} {}m", tr("Focus"), st.cfg.home.focus_minutes);
        let bw = ui.p.measure(&label, 11.5, 600) + 18.0;
        ui.button(inner.cut_right(bw).center(bw, 22.0), None, &label, Kind::Primary, Act::Focus);
        let open = st.todos.iter().filter(|t| !t.done).count();
        ui.text(&tr("{} open tasks").replace("{}", &open.to_string()), inner, 11.5, 600, c.dim);
    }
    a.cut_top(6.0);

    if st.todos.is_empty() {
        let foot = a.cut_bottom(28.0);
        ui.center(tr("All caught up"), a, 12.0, 400, c.faint);
        ui.button(foot, None, tr("Open Home panel"), Kind::Quiet, Act::Open(What::Home));
        return;
    }

    let max = ((a.h / 28.0).floor() as usize).clamp(1, 7);
    for (i, todo) in st.todos.iter().enumerate().take(max) {
        let mut r = a.cut_top(26.0);
        a.cut_top(2.0);
        ui.spot(r, &todo.text, 8.0, Act::TodoDone(i)).role = Role::Toggle(todo.done);
        let box_r = r.cut_left(22.0).center(15.0, 15.0);
        if todo.done {
            ui.p.fill(box_r, 4.5, c.accent);
            ui.p.icon(g::CHECK, box_r, 10.0, c.on_accent);
        } else {
            ui.p.stroke(box_r, 4.5, 1.3, c.dim);
        }
        r.cut_left(6.0);
        ui.text(&todo.text, r, 12.0, 400, if todo.done { c.faint } else { c.text });
    }
}

fn draw_apps(ui: &mut Ui, mut a: Rect, w: &DesktopWidget) {
    let (st, c) = (ui.st, ui.c);
    let ids: Vec<String> = if !w.apps.is_empty() { w.apps.clone() } else { st.pins().iter().take(12).cloned().collect() };
    if ids.is_empty() {
        ui.center(tr("Pin apps to the bar to launch them here"), a, 12.0, 400, c.faint);
        return;
    }
    let cols = ((a.w / 62.0).floor() as usize).clamp(3, 6);
    let rows = ((a.h / 58.0).floor() as usize).clamp(1, 4);
    for row in ids.iter().take(cols * rows).collect::<Vec<_>>().chunks(cols) {
        let line = a.cut_top(54.0);
        a.cut_top(4.0);
        for (id, cell) in row.iter().zip(line.columns(cols, 4.0)) {
            let name = st.app_name(id);
            let running = st.tasks.iter().any(|t| t.id == **id && !t.windows.is_empty());
            ui.spot(cell, &name, 10.0, Act::App((*id).clone()));
            let icon = rect(cell.cx() - 15.0, cell.y + 4.0, 30.0, 30.0);
            ui.picture(&IconRef::App((*id).clone()), icon);
            ui.center(&name, rect(cell.x + 2.0, cell.bottom() - 16.0, cell.w - 4.0, 14.0), 10.0, 400, c.dim);
            if running {
                ui.p.fill(rect(cell.cx() - 5.0, cell.bottom() - 2.0, 10.0, 2.0), 1.0, c.accent);
            }
        }
    }
}

fn draw_online(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if !st.cfg.online.enabled {
        let foot = a.cut_bottom(30.0);
        ui.center(tr("Online mode is paused"), a, 12.0, 400, c.faint);
        ui.button(foot, None, tr("Enable online mode"), Kind::Primary, Act::Set(std::rc::Rc::new(|cfg| cfg.online.enabled = true)));
        return;
    }

    // Header status bar: GitHub streak or refresh button.
    let mut bar = a.cut_top(22.0);
    ui.icon_button(bar.cut_right(22.0).center(20.0, 20.0), g::REFRESH, tr("Refresh online feeds"), Act::RefreshOnline);
    if !st.github.is_empty() {
        let gs = github_summary(&st.github, st.today());
        let txt = format!("GitHub: {} {} · {} {}", gs.today, tr("Today"), gs.current_streak, tr("Streak"));
        ui.text(&txt, bar, 11.0, 600, c.good);
    } else if !st.online.pings.is_empty() {
        let ok = st.online.pings.iter().filter(|p| p.ok).count();
        let txt = format!("{ok}/{} {}", st.online.pings.len(), tr("services online"));
        ui.text(&txt, bar, 11.0, 600, if ok == st.online.pings.len() { c.good } else { c.warn });
    } else {
        ui.text(tr("Live feeds & status"), bar, 11.0, 600, c.dim);
    }
    a.cut_top(4.0);

    // Crypto / market quotes strip.
    if !st.online.quotes.is_empty() && a.h >= 38.0 {
        let row = a.cut_top(34.0);
        a.cut_top(6.0);
        let n = st.online.quotes.len().min(3);
        for (q, col_r) in st.online.quotes.iter().take(n).zip(row.columns(n, 5.0)) {
            ui.plate(col_r, 8.0, c.card);
            let ch = q.change_24h.unwrap_or(0.0);
            let col = if ch >= 0.0 { c.good } else { c.bad };
            ui.center(&q.symbol, rect(col_r.x, col_r.y + 2.0, col_r.w, 13.0), 10.0, 600, c.faint);
            ui.center(&format_price(q.price, &q.currency), rect(col_r.x, col_r.y + 15.0, col_r.w, 15.0), 11.0, 600, col);
        }
    }

    // Service uptime pings strip.
    for ping in st.online.pings.iter().take(2) {
        if a.h < 22.0 {
            break;
        }
        let mut r = a.cut_top(20.0);
        a.cut_top(3.0);
        ui.p.circle(r.x + 4.0, r.cy(), 3.2, if ping.ok { c.good } else { c.bad });
        r.cut_left(12.0);
        let lat = if ping.ok { format!("{} ms", ping.latency_ms) } else { tr("Down").into() };
        let lw = ui.p.measure(&lat, 11.0, 600) + 4.0;
        ui.right(&lat, r.cut_right(lw), 11.0, 600, if ping.ok { c.dim } else { c.bad });
        ui.text(&ping.name, r, 11.5, 400, c.text);
    }

    // Custom JSON metrics.
    for m in st.online.metrics.iter().take(2) {
        if a.h < 22.0 {
            break;
        }
        let mut r = a.cut_top(20.0);
        a.cut_top(3.0);
        let val = if m.unit.is_empty() { m.value.clone() } else { format!("{} {}", m.value, m.unit) };
        let vw = ui.p.measure(&val, 11.5, 600) + 4.0;
        ui.right(&val, r.cut_right(vw), 11.5, 600, c.accent);
        ui.text(&m.name, r, 11.5, 400, c.text);
    }

    // Clickable RSS headlines.
    for h in st.online.headlines.iter().take(4) {
        if a.h < 22.0 {
            break;
        }
        let r = a.cut_top(20.0);
        a.cut_top(3.0);
        if !h.link.is_empty() {
            ui.spot(r, &h.title, 6.0, Act::Url(h.link.clone()));
        }
        ui.text(&format!("• {}", h.title), r, 11.5, 400, c.text);
    }
}

fn draw_notes(ui: &mut Ui, mut a: Rect, w: &DesktopWidget) {
    let c = ui.c;
    let foot = a.cut_bottom(28.0);
    a.cut_bottom(4.0);
    if w.note.trim().is_empty() {
        ui.center(tr("Write a note in Settings → Desktop Widgets"), a, 12.0, 400, c.faint);
    } else {
        ui.para(&w.note, a, 12.5, c.text);
    }
    let cols = foot.columns(2, 6.0);
    ui.button(cols[0], Some(g::EDIT), tr("Edit"), Kind::Quiet, Act::Open(What::Settings(Page::Widgets)));
    if !w.note.trim().is_empty() {
        ui.button(cols[1], Some(g::COPY), tr("Copy"), Kind::Quiet, Act::Copy(w.note.clone()));
    }
}
