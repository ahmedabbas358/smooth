//! Doing what was asked for.
use crate::app::{App, Tick};
use crate::jobs;
use crate::overlay::{floats, grows_from, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::topic;
use crate::win;
use smooth_core::agents::Maker;
use smooth_core::config::{Island, Several, Tool, Tools};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::layout::Seat;
use smooth_core::removal::Remove;
use smooth_core::start::{StartPins, Tile};
use smooth_core::stash::StashKind;
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::toast::Click;
use smooth_core::{feeds, quickadd, rect, Rect};
use smooth_platform::{apps, audio, clipboard, desks, media, net, notify, power, stats, taskbar, tray, util, vault, wallpaper, wins};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_SHIFT;

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

/// Open an address, a file or a program, or what stands in for it. Takes a while, so call it on its own thread.
pub fn launch(tools: &Tools, target: &str) {
    vault::lend(target);
    if let Some((t, words)) = Tool::of(target, std::path::Path::new(target).is_dir()) {
        // One that is gone leaves the work to Windows again.
        if let Some(p) = tools.chosen(t).filter(|p| std::path::Path::new(p).is_file()) {
            util::run(p, &words, false);
            return;
        }
    }
    util::open(target);
}

/// Whether an entry of a menu is done at once, without a window or a panel that would want the keyboard.
fn brings_nothing(a: &Act) -> bool {
    matches!(
        a,
        Act::None
            | Act::Pin(_)
            | Act::Unpin(_)
            | Act::StartPin(..)
            | Act::ResetIcon(_)
            | Act::HideApp(_)
            | Act::CloseApp(_)
            | Act::EndTask(_)
            | Act::EndProcess(_)
            | Act::EndProgram(_)
            | Act::Set(_)
            | Act::Hush(..)
            | Act::Only(_)
            | Act::RestartExplorer
            | Act::TrimMemory
            | Act::KeepAwake
            | Act::Keyboard(_)
            | Act::WidgetPreset(_)
            | Act::WidgetToggle(_)
            | Act::WidgetPinTop(_)
            | Act::WidgetLock(_)
            | Act::WidgetCycleSize(_)
            | Act::WidgetOpacity(..)
            | Act::WidgetStyle(..)
            | Act::WidgetMonitor(..)
            | Act::WidgetArrange
            | Act::WidgetResetPos(_)
            | Act::WidgetHide(_)
            | Act::WidgetRefresh(_)
            | Act::RefreshAiApps
            | Act::RefreshOnline
            | Act::WinPinTop(_)
            | Act::WinOpacity(..)
            | Act::WinSnap(..)
            | Act::WinNextMonitor(_)
            | Act::TileWindows(_)
            | Act::UndoLayout
            | Act::ApplyScene(_)
            | Act::ToggleDesktopIcons
            | Act::ToggleZenMode
            | Act::TurnOffDisplay
            | Act::SpatialSetAll(_)
            | Act::ResetAllWindows
            | Act::SystemBoost
            | Act::SpatialSafeRestore
    )
}

impl App {
    /// Switch something of the network on or off. Answers from before that do not count.
    fn switch(&mut self, c: net::Cmd) {
        self.switched += 1;
        let _ = self.to.net.send(c);
    }
    pub fn run_dialog(&mut self) {
        self.close(false);
        util::thread("run", || {
            taskbar::run_dialog();
        });
    }
    pub fn show_desktop(&mut self) {
        self.close(false);
        if !taskbar::toggle_desktop() {
            self.say(tr("Show desktop"), tr("That did not work"));
        } else {
            self.maintain_widgets_zorder();
            self.later(Tick::Look, 120);
        }
    }
    /// Does something with the virtual desktops, or says that Windows did not take it.
    fn at_desks(&mut self, done: impl FnOnce() -> bool) {
        self.close(false);
        if !self.run.hands_off && !done() {
            self.say(tr("Virtual desktops"), tr("That did not work"));
        }
    }
    /// So many desktops further, but not past the last or the first one.
    pub fn next_desk(&mut self, by: isize) {
        let now = self.st.desks.shown as isize;
        let to = (now + by).clamp(0, self.st.desks.all.len() as isize - 1);
        if to != now {
            self.at_desks(|| desks::go(to - now));
        }
    }
    pub fn act(&mut self, a: Act, at: At) {
        // A menu is gone once something was chosen from it.
        let chosen = at.slot == Slot::Menu;
        if chosen {
            self.close_menu();
        }
        let done = chosen && brings_nothing(&a);
        match a {
            Act::None | Act::Slide(_) => {}
            Act::Open(What::Menu(m)) => {
                let mut point = (at.x, at.y);
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if let Slot::Bar(i) = at.slot {
                    if self.panel().is_some_and(|p| grows_from(&self.st, p) != Some(i)) {
                        let was = self.screen(at.monitor).and_then(|s| s.island(i));
                        // The keyboard goes back to the same window, only later.
                        let before = self.before;
                        self.close(false);
                        self.before = before;
                        if let Some((was, is)) = was.zip(self.screen(at.monitor).and_then(|s| s.resting_island(&self.st, i))) {
                            point = crate::layout::follow_island(self.st.cfg.bar.edge, point, was, is);
                        }
                    }
                }
                self.open_menu(What::Menu(m), at.monitor, point.0, point.1)
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(w) => {
                let from = matches!(w, What::Windows(_)).then_some(at.from);
                self.open(w, Some(at.monitor), from)
            }
            Act::Toggle(What::Start) if self.st.cfg.search.windows_start => {
                self.close(false);
                taskbar::open_start();
            }
            Act::Toggle(w) => {
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    let from = (floats(&self.st, &w) || matches!(w, What::Widget(smooth_core::config::Island::Apps))).then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            Act::Close => self.close(true),
            // The menu has the keyboard at the moment.
            Act::Keyboard(id) => self.type_with(if self.before != 0 { self.before } else { wins::foreground() }, id),

            Act::App(id) if at.slot == Slot::Bar(Island::Apps) && self.st.cfg.bar.several == Several::Show && self.windows_of(&id, at.monitor).len() > 1 => {
                let w = What::Windows(id);
                // Those that pointing has brought stay with the first click.
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    self.open(w, Some(at.monitor), Some(at.from))
                }
            }
            Act::App(id) => self.app(&id, at.monitor),
            Act::Seek(to) => {
                if let Some(t) = self.st.track.as_mut().filter(|t| t.can_seek) {
                    (t.position, t.at) = (to, Instant::now());
                    let _ = self.to.media.send(media::Cmd::Seek(to));
                    self.dirty |= topic::MEDIA;
                }
            }
            Act::Playing(id) => {
                let own: Vec<(isize, &str)> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| (w.hwnd, w.title.as_str())).collect();
                let song = self.st.track.as_ref().map_or("", |t| &t.title);
                self.bring(&id, smooth_core::tasks::playing(song, &own, self.st.active));
            }
            Act::One(id, w) => self.turn_to(&self.st.icon_of(&id, w), &[w]),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.launch(id, false),
            Act::Admin(id) => self.launch(id, true),
            Act::Jump(exe, args) => {
                self.expect();
                self.close(false);
                util::thread("launch", move || {
                    util::run(&exe, &args, false);
                });
            }
            Act::Document(id, file) => self.open_files(id, vec![file]),
            Act::NewWindow(id) => self.launch(id, false),
            Act::Pin(id) => {
                let mut v = self.st.pins().to_vec();
                if !v.contains(&id) {
                    v.push(id.clone());
                }
                let profile = self.st.profile(&id).cloned();
                self.set(|c| {
                    c.bar.pins = Some(v);
                    c.bar.hidden_apps.retain(|h| *h != id);
                    c.bar.profiles.extend(profile.map(|p| (id, p)));
                });
            }
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| *p != id);
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::StartPin(id, on) => {
                self.arrange(|p| p.set_pin(&id, on));
            }
            Act::StartTile(Tile::App(id)) => self.launch(id, false),
            Act::StartTile(Tile::Folder(id)) => self.show_folder(Some(id)),
            Act::EditFolder(id) => {
                self.show_folder(Some(id));
                let Some(f) = self.st.start_folder() else { return };
                let mut name = TextBox::new(&f.name);
                name.select_all();
                self.st.drafts.insert(Field::FolderName, name);
                self.set_field(Some(Field::FolderName));
            }
            Act::TakePins => jobs::start_pins(&self.link),
            Act::AppFolder(name) => {
                if !self.st.open_folders.remove(&name) {
                    self.st.open_folders.insert(name);
                }
                self.dirty |= topic::VIEW;
            }
            Act::Letter(l) => self.go_to_letter(at.monitor, l, false),
            Act::Ungroup(id) => self.arrange(|p| p.ungroup(id)),
            Act::Group(app, with) => self.arrange(|p| {
                p.group(&Tile::App(app), &with, tr("New folder"));
            }),
            Act::MoveOut(id, app) => self.arrange(|p| {
                p.move_out(id, &app);
            }),
            Act::Uninstall(id) => {
                self.expect();
                self.close(false);
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => {
                let profile = self.st.profile(&id).cloned();
                self.set(|c| {
                    c.bar.hidden_apps.push(id.clone());
                    c.bar.profiles.extend(profile.map(|p| (id, p)));
                });
            }
            Act::ChooseIcon(id) => {
                self.close(false);
                jobs::choose_icon(&self.link, id);
            }
            Act::ResetIcon(id) => self.set(|c| {
                c.bar.icons.remove(&id);
            }),
            Act::CloseApp(id) => {
                for h in self.windows_of(&id, at.monitor) {
                    wins::close(h);
                }
            }
            Act::EndTask(id) => {
                let mut pids: Vec<u32> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.pid).collect();
                pids.sort_unstable();
                pids.dedup();
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&id));
                }
            }
            Act::EndProcess(pid) => {
                if !wins::end_task(pid) {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::EndProgram(p) => {
                if !stats::end(&p) {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&p.exe));
                }
                self.later(Tick::Stats, 200);
            }
            Act::Window(h) => {
                self.close(false);
                wins::activate(h);
            }
            Act::ShowDesktop => self.show_desktop(),
            Act::Desktop(n) if n == self.st.desks.shown => self.at_desks(desks::task_view),
            Act::Desktop(n) => self.next_desk(n as isize - self.st.desks.shown as isize),
            Act::NewDesktop => self.at_desks(desks::add),
            Act::CloseDesktop => self.at_desks(desks::close),
            Act::TaskView => self.at_desks(desks::task_view),
            Act::EmptyRecycleBin => {
                self.expect();
                self.close(false);
                util::thread("empty bin", util::empty_recycle_bin);
            }
            Act::Hush(id, flash) => {
                if self.st.toast.as_ref().is_some_and(|t| self.st.sender(&t.note) == id) {
                    self.st.toast = None;
                    self.dirty |= topic::NOTES;
                }
                self.set(|c| {
                    let list = if flash { &mut c.alerts.no_flash } else { &mut c.alerts.muted };
                    if list.contains(&id) {
                        list.retain(|x| *x != id);
                    } else {
                        list.push(id);
                    }
                });
            }
            Act::Eject(n) => {
                if let Some(d) = self.st.drives.iter().find(|d| d.number == n && !self.st.ejecting.contains(&n)).cloned() {
                    self.st.ejecting.push(n);
                    self.dirty |= topic::POWER;
                    jobs::eject(&self.link, d);
                }
            }
            Act::CloseWindow(h) => self.close_window(h),

            Act::Media(c) => {
                if c == media::Cmd::Toggle {
                    // Do not wait for the player to answer.
                    if let Some(t) = &mut self.st.track {
                        (t.position, t.at, t.playing) = (t.now(), Instant::now(), !t.playing);
                        if let Some(k) = &mut self.st.keys {
                            k.hold = true;
                        }
                        self.dirty |= topic::MEDIA;
                    }
                }
                let _ = self.to.media.send(c);
            }
            Act::Timer(s) => self.timer(Timer::new(s, false)),
            Act::Focus => self.timer(Timer::new(self.st.cfg.home.focus_minutes * 60, true)),
            Act::Stopwatch => self.timer(Timer::up(Duration::ZERO)),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    if t.paused.is_some() {
                        t.go_on();
                    } else {
                        t.paused = Some(t.left());
                    }
                }
                self.timer_changed();
            }
            Act::TimerStop => {
                self.st.timer = None;
                self.timer_changed();
            }

            Act::Join(link) => {
                if self.st.toast.as_ref().is_some_and(|t| matches!(t.to, To::Event(_))) {
                    self.dismiss(0);
                }
                self.act(Act::Url(link), at);
            }
            Act::Snooze => {
                if let Some(Toast { to: To::Timer(focus), .. }) = self.st.toast {
                    self.dismiss(0);
                    self.timer(Timer::new(5 * 60, focus));
                }
            }
            Act::Tab(t) => {
                self.set_field(None);
                self.st.tab = t;
                if self.screen(at.monitor).is_some_and(|s| crate::views::crowded_out(&self.st, s.ctx)) {
                    self.st.month = false;
                }
                self.dirty |= topic::VIEW;
            }
            Act::Only(key) => {
                self.st.only = key;
                self.dirty |= topic::VIEW;
            }
            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Words(path) => {
                self.close(true);
                jobs::words(&self.link, path);
            }
            Act::Peek => self.peek(),
            Act::Sort(s) => self.sort_clips(s),
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id);
                self.forget_pictures(gone);
            }
            Act::StashClear => {
                let gone = self.st.stash.clear();
                self.forget_pictures(gone);
            }
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                }
                self.todos_changed();
            }
            Act::TodoDelete(i) => {
                if i < self.st.todos.len() {
                    self.st.todos.remove(i);
                }
                self.todos_changed();
            }
            Act::Agent(id) => {
                if self.st.toast.as_ref().is_some_and(|t| t.to == To::Thread(id.clone())) {
                    self.st.toast = None;
                    self.dirty |= topic::NOTES;
                }
                let session = self.st.agents.iter().flatten().find(|a| a.id == id && a.by != Maker::T3);
                let shows = self.st.app_by(Maker::OpenCode).filter(|_| session.is_some_and(|a| a.by == Maker::OpenCode));
                if let Some(app) = shows {
                    self.act(Act::Url(smooth_platform::opencode::link(&app.name, &id)), at);
                } else if let Some(a) = session {
                    let (window, title) = (self.st.window(a).map(|w| w.hwnd), a.title.clone());
                    match window {
                        Some(h) => self.act(Act::Window(h), at),
                        None => self.say(tr("Its window was not found"), &title),
                    }
                } else if let Some(link) = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::link(&r, &id)) {
                    self.act(Act::Url(link), at);
                }
            }
            Act::NoteOpen(id) => {
                let note = self.st.note(id).cloned();
                // After a while of focus: to the break that has begun, and to what came in the meantime.
                let home = self.st.toast.as_ref().is_some_and(|t| t.note.id == id && t.to == To::Timer(true));
                self.dismiss(id);
                match note {
                    _ if home => self.open(What::Home, Some(at.monitor), None),
                    Some(notify::Note { click: Some(Click::Open(l)), .. }) => self.act(Act::Url(l), at),
                    Some(notify::Note { click: Some(c @ Click::Tell(_)), aumid, app, .. }) if !aumid.is_empty() => self.hand_over(aumid, &app, c),
                    Some(n) if n.tray.as_ref().is_some_and(tray::balloon_clicked) => {
                        // Not every program listens. Then its window has to do.
                        let front = wins::foreground();
                        let there = n.tray.as_ref().is_some_and(|i| tray::owner_pid(i) == tray::window_pid(front));
                        if !n.aumid.is_empty() && !there {
                            self.unanswered = Some((self.st.sender(&n), front));
                            self.later(Tick::Answer, 1000);
                        }
                    }
                    Some(notify::Note { click: Some(c), aumid, app, .. }) if !aumid.is_empty() => self.hand_over(aumid, &app, c),
                    Some(n) if !n.aumid.is_empty() => self.show(&self.st.sender(&n)),
                    _ => {}
                }
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::NotesDismiss(ids) => ids.into_iter().for_each(|id| self.dismiss(id)),
            Act::Unfold(from) => {
                self.st.unfolded = Some(from).filter(|f| self.st.unfolded.as_ref() != Some(f));
                self.dirty |= topic::NOTES;
            }
            Act::NotesClear => {
                self.to.notes(notify::Cmd::Clear);
                self.st.notes.clear();
                self.st.toast = None;
                self.dirty |= topic::NOTES;
            }
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.copy_code(&c.digits) {
                        self.st.code = Some(Code { copied: true, until: Instant::now() + Duration::from_millis(1800), ..c });
                        self.dirty |= topic::PILL;
                    }
                }
            }

            Act::Day(d) => {
                self.st.day = d;
                self.dirty |= topic::VIEW;
            }
            Act::Forecast(n) => {
                self.st.forecast = n;
                self.dirty |= topic::VIEW;
            }
            Act::Month => {
                // The one for a to-do may have to leave.
                self.set_field(None);
                self.st.month ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    self.chose(&h);
                    self.act(h.act, at);
                }
            }

            Act::Session(s) => {
                // As in Windows, Shift with Restart leads to the recovery options.
                let shift = win::held(VK_SHIFT);
                self.close(false);
                self.save_now();
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Sleep => util::session::sleep(),
                    Session::Hibernate => util::session::hibernate(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(shift),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::Wifi(on) => {
                self.st.net.wifi = Some(on);
                self.switch(net::Cmd::WifiPower(on));
                if on {
                    self.after(Tick::Rescan, 0);
                }
                self.dirty |= topic::NET;
            }
            Act::RefreshWifi => self.after(Tick::Rescan, 0),
            Act::Airplane(on) => {
                self.st.net.airplane = Some(on);
                if on {
                    for x in [&mut self.st.net.wifi, &mut self.st.net.bluetooth] {
                        *x = x.map(|_| false);
                    }
                }
                self.switch(net::Cmd::Airplane(on));
                self.dirty |= topic::NET;
            }
            Act::Hotspot(on) => {
                self.st.net.hotspot = Some(on);
                self.switch(net::Cmd::Hotspot(on));
                self.dirty |= topic::NET;
            }
            Act::Vpn(name, on) => {
                let _ = self.to.net.send(net::Cmd::Vpn(name, on));
            }
            Act::Night(on) => {
                self.st.night = Some(on);
                // Windows may miss one of two changes made at the same time.
                self.later(Tick::Night, 150);
                self.dirty |= topic::POWER;
            }
            Act::AllDark(on) => {
                self.st.all_dark = on;
                util::thread("dark mode", move || util::set_all_dark(on));
                self.dirty |= topic::POWER;
            }
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                self.switch(net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::Device(id, connect) => {
                let _ = self.to.net.send(net::Cmd::Ask(id, connect));
            }
            Act::Connect(ssid, ask) => {
                (self.st.wifi_open, self.st.wifi_forget, self.st.wifi_show) = (None, None, false);
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, None));
                }
            }
            Act::Network(ssid) => {
                let open = (self.st.wifi_open.as_ref() != Some(&ssid)).then_some(ssid);
                self.set_field(None);
                self.forget_password();
                self.st.wifi_open = open;
                self.dirty |= topic::VIEW;
            }
            Act::Disconnect => {
                self.st.wifi_open = None;
                self.dirty |= topic::VIEW;
                let _ = self.to.net.send(net::Cmd::Disconnect);
            }
            Act::ShowPassword => {
                self.st.wifi_show ^= true;
                self.dirty |= topic::VIEW | topic::EDIT;
            }
            Act::AskForget(ssid) => {
                self.st.wifi_forget = ssid;
                self.dirty |= topic::VIEW;
            }
            Act::Forget(ssid) => {
                (self.st.wifi_open, self.st.wifi_forget) = (None, None);
                self.dirty |= topic::VIEW;
                let _ = self.to.net.send(net::Cmd::Forget(ssid));
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::Mixer => {
                self.st.mixer ^= true;
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            // Shown only once it is true: somebody relies on not being heard.
            Act::Quiet(on) => {
                let _ = self.to.audio.send(audio::Cmd::MuteMicrophones(on));
            }
            Act::MuteApp(exe, on) => {
                for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
                    s.muted = on;
                }
                let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
                self.dirty |= topic::SOUND;
            }
            Act::Mode(m) => {
                self.st.mode = Some(m);
                let _ = self.to.power.send(power::Pick::Mode(m));
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                self.st.plans.iter_mut().for_each(|p| p.active = p.id == id);
                let _ = self.to.power.send(power::Pick::Plan(id));
                self.dirty |= topic::POWER;
            }

            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => self.tray_icon(i, at, tray::Click::Right),

            Act::Wallpaper(p) => {
                let (x, y) = self.screen(at.monitor).map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
                util::thread("set wallpaper", move || {
                    wallpaper::set(&p, x, y);
                })
            }
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::RunDialog => self.run_dialog(),
            Act::Terminal(admin) => {
                self.expect();
                self.close(false);
                util::thread("terminal", move || {
                    // Where Windows has no terminal of its own, there is PowerShell.
                    let own = std::env::var("LOCALAPPDATA").map(|d| d + r"\Microsoft\WindowsApps\wt.exe").ok().filter(|p| std::fs::symlink_metadata(p).is_ok());
                    util::run(&own.unwrap_or_else(|| util::system(r"WindowsPowerShell\v1.0\powershell.exe")), "", admin);
                });
            }
            Act::Url(u) => {
                if smooth_core::config::is_remote_url(&u) && !self.st.cfg.privacy.allow_web_links {
                    self.say(tr("External link blocked"), tr("Allow web links in Settings → Privacy"));
                    return;
                }
                self.expect();
                self.close(false);
                let shot = u.starts_with("ms-screenclip:");
                let tools = self.st.cfg.tools.clone();
                util::thread("open", move || {
                    if shot {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    launch(&tools, &u);
                });
            }
            Act::Unlist(p) => {
                self.st.recent.retain(|r| !r.1.eq_ignore_ascii_case(&p));
                self.dirty |= topic::SEARCH;
                jobs::forget_recent(&self.link, p);
            }
            Act::Reveal(p) => {
                self.expect();
                self.close(false);
                let tools = self.st.cfg.tools.clone();
                // How to select a file is different in every program, so another one shows the folder.
                util::thread("open", move || {
                    vault::lend(&p);
                    match std::path::Path::new(&p).parent().and_then(|d| d.to_str()) {
                        Some(d) if tools.chosen(Tool::Files).is_some() => launch(&tools, d),
                        _ => util::reveal(&p),
                    }
                });
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    self.say(tr("Copied"), &t);
                }
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::Here => {
                if self.st.cfg.online.enabled && self.st.cfg.online.geolocation {
                    jobs::here(&self.link);
                } else {
                    self.say(tr("Online mode"), tr("Enable Online mode and Geolocation in Settings → Online & feeds"));
                }
            }
            Act::Set(f) => self.set(|c| f(c)),
            Act::Autostart(on) => {
                if let Err(e) = crate::install::set_autostart(on) {
                    self.say(tr("That did not work"), &e.message());
                }
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::Install => {
                if let Err(e) = crate::install::begin() {
                    self.say(tr("That did not work"), &e.message());
                }
            }
            Act::ChooseTool(t) => {
                self.close(false);
                jobs::choose_tool(&self.link, t);
            }
            Act::KeepSettings => {
                self.close(false);
                jobs::keep_settings(&self.link, self.st.cfg.clone());
            }
            Act::LoadSettings => {
                self.close(false);
                jobs::load_settings(&self.link);
            }
            Act::Claude(to) => {
                let done = if to == Claude::Code { crate::install::claude_setup() } else { crate::install::claude_undo() };
                match &done {
                    Ok(()) if to == Claude::Code => self.say("Claude Code", tr("Connected. The limits appear after its next answer.")),
                    Ok(()) => {}
                    Err(e) => self.say(tr("That did not work"), e),
                }
                if done.is_ok() || to == Claude::Off {
                    self.set(|c| {
                        c.ai.claude = to != Claude::Off;
                        // Off is off: nothing is started either.
                        c.ai.ask_claude &= c.ai.claude;
                    });
                }
                self.after(Tick::Limits, 0);
                self.st.claude_ready = crate::install::claude_ready();
                self.dirty |= topic::VIEW | topic::LIMITS;
            }
            Act::LookForUpdate => self.look_for_update(),
            Act::Update => {
                if !self.st.cfg.online.enabled {
                    self.say(tr("Online mode"), tr("Enable Online mode in Settings → Online & feeds"));
                } else if let Some(r) = self.st.update.newer().cloned() {
                    self.st.update.stage = Stage::Fetching(0.0);
                    self.dirty |= topic::UPDATE;
                    crate::update::fetch(&self.link, r, self.run.trial);
                }
            }
            Act::ColorPicker => {
                self.close(false);
                crate::pick::colour(&self.link);
            }
            Act::TrimMemory => self.trim_memory_now(true),
            Act::KeepAwake => {
                let on = smooth_platform::power::keep_awake(!smooth_platform::power::is_awake());
                self.dirty |= topic::POWER;
                self.say(tr("Keep awake"), if on { tr("Screen and PC will stay awake") } else { tr("Normal sleep restored") });
            }
            Act::WidgetPreset(preset) => {
                self.set(|c| c.widgets.apply_preset(preset));
            }
            Act::WidgetToggle(kind) => {
                let known: Vec<String> = self.widgets.iter().map(|w| w.monitor_key.clone()).collect();
                let target = self
                    .widgets
                    .iter()
                    .find(|w| w.m.id == self.st.monitor)
                    .or_else(|| self.widgets.iter().find(|w| w.is_primary))
                    .or_else(|| self.widgets.first())
                    .map(|w| (w.safe_area(&self.st), w.monitor_key.clone(), w.is_primary));
                if let Some((area, key, is_primary)) = target {
                    self.set(|c| {
                        let refs: Vec<&str> = known.iter().map(String::as_str).collect();
                        c.widgets.toggle_kind_in(kind, area, &key, is_primary, &refs);
                    });
                } else {
                    self.set(|c| {
                        c.widgets.toggle_kind(kind);
                    });
                }
            }
            Act::WidgetPinTop(id) => {
                self.set(|c| {
                    if let Some(w) = c.widgets.widget_mut(&id) {
                        w.layer = match w.layer {
                            smooth_core::widgets::WidgetLayer::Desktop => smooth_core::widgets::WidgetLayer::Top,
                            smooth_core::widgets::WidgetLayer::Top => smooth_core::widgets::WidgetLayer::Desktop,
                        };
                    }
                });
            }
            Act::WidgetLock(id) => {
                self.set(|c| {
                    if let Some(w) = c.widgets.widget_mut(&id) {
                        w.locked ^= true;
                    }
                });
            }
            Act::WidgetCycleSize(id) => {
                self.set(|c| {
                    if let Some(w) = c.widgets.widget_mut(&id) {
                        w.cycle_size();
                    }
                });
            }
            Act::WidgetOpacity(id, alpha) => {
                self.set(|c| {
                    if let Some(w) = c.widgets.widget_mut(&id) {
                        w.opacity = alpha.clamp(0.30, 1.0);
                    }
                });
            }
            Act::WidgetStyle(id, style) => {
                self.set(|c| {
                    if let Some(w) = c.widgets.widget_mut(&id) {
                        w.style = style;
                    }
                });
            }
            Act::WidgetMonitor(id, mon_key) => {
                let known: Vec<String> = self.widgets.iter().map(|w| w.monitor_key.clone()).collect();
                let target =
                    self.widgets.iter().find(|w| if mon_key.is_empty() { w.is_primary } else { w.monitor_key == mon_key }).map(|w| (w.safe_area(&self.st), w.monitor_key.clone(), w.is_primary));
                self.set(|c| {
                    if let Some((area, tkey, is_primary)) = target {
                        let refs: Vec<&str> = known.iter().map(String::as_str).collect();
                        let existing: Vec<Rect> = c
                            .widgets
                            .items
                            .iter()
                            .filter(|w| w.enabled && w.id != id && smooth_core::widgets::WidgetsCfg::belongs_to(w, &tkey, is_primary, &refs))
                            .map(|w| w.resolve_in(area))
                            .collect();
                        let (grid, snap_on) = (c.widgets.grid_size, c.widgets.snap_grid);
                        if let Some(w) = c.widgets.widget_mut(&id) {
                            w.monitor = mon_key;
                            let cand = w.resolve_in(area);
                            if existing.iter().any(|e| smooth_core::widgets::rects_overlap(*e, cand, 8.0)) {
                                let placed = smooth_core::widgets::place_free(&existing, w.size_px(), area, 12.0, grid, snap_on, w.x < 0.0 || cand.cx() >= area.cx());
                                w.store_rect(placed, area, false);
                            } else {
                                w.store_rect(cand, area, false);
                            }
                        }
                    } else if let Some(w) = c.widgets.widget_mut(&id) {
                        w.monitor = mon_key;
                    }
                });
            }
            Act::WidgetArrange => {
                let hosts: Vec<(Rect, String, bool)> = self.widgets.iter().map(|w| (w.safe_area(&self.st), w.monitor_key.clone(), w.is_primary)).collect();
                let known: Vec<String> = hosts.iter().map(|(_, k, _)| k.clone()).collect();
                self.set(|c| {
                    let refs: Vec<&str> = known.iter().map(String::as_str).collect();
                    for (area, key, is_primary) in &hosts {
                        c.widgets.arrange_in(*area, key, *is_primary, &refs);
                    }
                });
            }
            Act::WidgetResetPos(id) => {
                use smooth_core::widgets::{place_free, preset_items, rects_overlap, WidgetPreset, WidgetsCfg};
                let all_presets = [WidgetPreset::WindowsPro, WidgetPreset::DeveloperAi, WidgetPreset::Productivity, WidgetPreset::Minimal];
                let hosts: Vec<(Rect, String, bool)> = self.widgets.iter().map(|w| (w.safe_area(&self.st), w.monitor_key.clone(), w.is_primary)).collect();
                let known: Vec<String> = hosts.iter().map(|(_, k, _)| k.clone()).collect();
                self.set(|c| {
                    let found_def = c.widgets.widget(&id).map(|w| w.kind).and_then(|kind| all_presets.into_iter().find_map(|p| preset_items(p).into_iter().find(|d| d.kind == kind)));
                    if let Some(def) = found_def {
                        if let Some(w) = c.widgets.widget_mut(&id) {
                            w.x = def.x;
                            w.y = def.y;
                            w.size = def.size;
                            w.w = 0.0;
                            w.h = 0.0;
                        }
                    } else if let Some((area, key, is_primary)) = hosts.iter().find(|(_, _, p)| *p).or(hosts.first()).cloned() {
                        let refs: Vec<&str> = known.iter().map(String::as_str).collect();
                        let existing: Vec<Rect> =
                            c.widgets.items.iter().filter(|w| w.enabled && w.id != id && WidgetsCfg::belongs_to(w, &key, is_primary, &refs)).map(|w| w.resolve_in(area)).collect();
                        let (grid, snap_on) = (c.widgets.grid_size, c.widgets.snap_grid);
                        if let Some(w) = c.widgets.widget_mut(&id) {
                            w.w = 0.0;
                            w.h = 0.0;
                            let cand = w.resolve_in(area);
                            let placed = if existing.iter().any(|e| rects_overlap(*e, cand, 8.0)) {
                                place_free(&existing, w.size_px(), area, 12.0, grid, snap_on, true)
                            } else {
                                place_free(&[], w.size_px(), area, 12.0, grid, snap_on, true)
                            };
                            w.store_rect(placed, area, false);
                        }
                    }
                });
            }
            Act::WidgetHide(id) => {
                self.set(|c| {
                    if let Some(w) = c.widgets.widget_mut(&id) {
                        w.enabled = false;
                    }
                });
            }
            Act::WidgetRefresh(id) => {
                let kind = self.st.cfg.widgets.widget(&id).map(|w| w.kind);
                match kind {
                    Some(smooth_core::widgets::WidgetKind::AiHub) => {
                        self.later(Tick::Limits, 0);
                        self.later(Tick::AiApps, 0);
                    }
                    Some(smooth_core::widgets::WidgetKind::Weather) => self.later(Tick::Weather, 0),
                    Some(smooth_core::widgets::WidgetKind::Online) => {
                        self.later(Tick::Online, 0);
                        self.later(Tick::Github, 0);
                    }
                    Some(smooth_core::widgets::WidgetKind::System) => self.later(Tick::Stats, 0),
                    _ => self.dirty |= topic::ALL,
                }
            }
            Act::RefreshAiApps => {
                self.later(Tick::Limits, 0);
                self.later(Tick::AiApps, 0);
            }
            Act::RefreshOnline => {
                self.later(Tick::Online, 0);
                self.later(Tick::Weather, 0);
                self.later(Tick::Github, 0);
            }
            Act::LaunchAi(id) => {
                let found = self.st.merged_ai_apps().into_iter().find(|a| a.id == id);
                if let Some(app) = found {
                    if !app.exe.is_empty() {
                        if self.st.apps.iter().any(|a| a.id == app.exe) {
                            self.launch(app.exe, false);
                        } else {
                            self.expect();
                            self.close(false);
                            let exe = app.exe;
                            util::thread("launch-ai", move || {
                                util::open(&exe);
                            });
                        }
                    } else if let Some(installed) = self.st.apps.iter().find(|a| a.name.to_lowercase().contains(&app.name.to_lowercase())).map(|a| a.id.clone()) {
                        self.launch(installed, false);
                    } else {
                        self.say(&app.name, tr("Not installed on this PC"));
                    }
                }
            }
            Act::WinPinTop(hwnd) => {
                if hwnd != 0 && !self.run.hands_off {
                    let on = wins::toggle_topmost(hwnd);
                    self.say(tr("Pin on top"), if on { tr("Window pinned above other apps") } else { tr("Window unpinned") });
                    self.dirty |= topic::VIEW | topic::APPS;
                }
            }
            Act::WinOpacity(hwnd, pct) => {
                if hwnd != 0 && !self.run.hands_off {
                    let clamped = smooth_core::spatial::clamp_opacity_pct(pct);
                    if wins::set_window_opacity(hwnd, clamped) {
                        self.dirty |= topic::VIEW | topic::APPS;
                    }
                }
            }
            Act::WinSnap(hwnd, zone) => {
                if hwnd != 0 && !self.run.hands_off {
                    let mon = wins::monitor_of(hwnd);
                    let mon = if mon != 0 { mon } else { at.monitor };
                    if let Some(work) = wins::monitor_work_area(mon) {
                        if let Some(snap) = wins::window_snapshot(hwnd) {
                            self.st.layout_undo = vec![(hwnd, snap)];
                        }
                        let target = smooth_core::spatial::snap_rect(work, zone, self.st.cfg.spatial.gap);
                        wins::place_window_rect(hwnd, target);
                        wins::activate(hwnd);
                        self.dirty |= topic::VIEW | topic::APPS;
                    }
                }
            }
            Act::WinNextMonitor(hwnd) => {
                if hwnd != 0 && !self.run.hands_off {
                    wins::next_screen(hwnd, true);
                    self.dirty |= topic::VIEW | topic::APPS;
                }
            }
            Act::TileWindows(layout) => {
                if !self.run.hands_off {
                    let mon = if at.monitor != 0 { at.monitor } else { self.st.monitor };
                    if let Some(work) = wins::monitor_work_area(mon) {
                        let mut targets: Vec<isize> = self.st.wins.iter().filter(|w| !w.minimized && w.monitor == mon && !self.is_own_window(w.hwnd)).map(|w| w.hwnd).collect();
                        if let Some(pos) = targets.iter().position(|&h| h == self.st.active) {
                            let active_h = targets.remove(pos);
                            targets.insert(0, active_h);
                        }
                        if !targets.is_empty() {
                            let mut undo = Vec::with_capacity(targets.len());
                            for &h in &targets {
                                if let Some(snap) = wins::window_snapshot(h) {
                                    undo.push((h, snap));
                                }
                            }
                            self.st.layout_undo = undo;
                            let rects = smooth_core::spatial::tile_rects(work, targets.len(), layout, self.st.cfg.spatial.gap, self.st.rtl);
                            for (h, slot) in targets.into_iter().zip(rects) {
                                match slot {
                                    Some(r) => {
                                        wins::place_window_rect(h, r);
                                    }
                                    None => wins::minimize(h),
                                }
                            }
                            self.say(tr("Spatial window tiling"), tr(layout.label()));
                            self.dirty |= topic::VIEW | topic::APPS;
                        }
                    }
                }
            }
            Act::UndoLayout => {
                if !self.run.hands_off {
                    let snaps = std::mem::take(&mut self.st.layout_undo);
                    if !snaps.is_empty() {
                        for (h, snap) in snaps {
                            wins::restore_window_snapshot(h, snap);
                        }
                        self.say(tr("Undo layout"), tr("Previous window layout restored"));
                        self.dirty |= topic::VIEW | topic::APPS;
                    }
                }
            }
            Act::ApplyScene(scene) => {
                use smooth_core::spatial::{TileLayout, WorkspaceScene};
                let preset = scene.widget_preset();
                let (want_quiet, want_icons, want_awake, want_zen) = match scene {
                    WorkspaceScene::Coding => (false, true, false, false),
                    WorkspaceScene::Focus => (true, false, true, true),
                    WorkspaceScene::Cinema => (true, false, true, false),
                    WorkspaceScene::Presentation => (true, false, true, false),
                    WorkspaceScene::Balanced => (false, true, false, false),
                };
                self.set(|c| {
                    c.widgets.apply_preset(preset);
                    c.alerts.do_not_disturb = want_quiet;
                });
                self.st.zen_mode = want_zen;
                self.st.active_scene = Some(scene);
                if !self.run.hands_off {
                    self.st.desktop_icons = wins::set_desktop_icons_visible(want_icons);
                    smooth_platform::power::keep_awake(want_awake);
                    if scene == WorkspaceScene::Coding && self.st.cfg.spatial.tiling {
                        self.act(Act::TileWindows(TileLayout::MasterStack), at);
                    } else if scene == WorkspaceScene::Focus && self.st.cfg.spatial.tiling {
                        self.act(Act::TileWindows(TileLayout::FocusStage), at);
                    }
                }
                self.say(tr(scene.label()), tr(scene.subtitle()));
                self.dirty |= topic::ALL;
            }
            Act::ToggleDesktopIcons => {
                if !self.run.hands_off {
                    let shown = wins::toggle_desktop_icons();
                    self.st.desktop_icons = shown;
                    self.say(tr("Desktop icons"), if shown { tr("Desktop icons shown") } else { tr("Desktop icons hidden") });
                    self.dirty |= topic::VIEW;
                }
            }
            Act::ToggleZenMode => {
                let next = !self.st.zen_mode;
                self.st.zen_mode = next;
                if next {
                    self.st.active_scene = Some(smooth_core::spatial::WorkspaceScene::Focus);
                    self.set(|c| {
                        c.widgets.apply_preset(smooth_core::widgets::WidgetPreset::Minimal);
                        c.alerts.do_not_disturb = true;
                    });
                    if !self.run.hands_off {
                        self.st.desktop_icons = wins::set_desktop_icons_visible(false);
                        smooth_platform::power::keep_awake(true);
                        if self.st.cfg.spatial.tiling {
                            self.act(Act::TileWindows(smooth_core::spatial::TileLayout::FocusStage), at);
                        }
                    }
                    self.say(tr("Zen focus"), tr("Distractions hidden for deep focus"));
                } else {
                    self.st.active_scene = Some(smooth_core::spatial::WorkspaceScene::Balanced);
                    self.set(|c| {
                        c.widgets.apply_preset(smooth_core::widgets::WidgetPreset::WindowsPro);
                        c.alerts.do_not_disturb = false;
                    });
                    if !self.run.hands_off {
                        self.st.desktop_icons = wins::set_desktop_icons_visible(true);
                        smooth_platform::power::keep_awake(false);
                    }
                    self.say(tr("Zen focus"), tr("Normal desktop restored"));
                }
                self.dirty |= topic::ALL;
            }
            Act::TurnOffDisplay => {
                if !self.run.hands_off {
                    self.close(false);
                    wins::turn_off_display();
                }
            }
            Act::SpatialSetAll(on) => {
                self.set(|c| c.spatial.set_all_features(on));
                self.say(tr("Control Deck 2050"), if on { tr("All 2050 features enabled") } else { tr("All 2050 features paused") });
                self.dirty |= topic::ALL;
            }
            Act::ResetAllWindows => {
                if !self.run.hands_off {
                    let hwnds: Vec<isize> = self.st.wins.iter().filter(|w| !self.is_own_window(w.hwnd)).map(|w| w.hwnd).collect();
                    for h in hwnds {
                        wins::unpin_topmost(h);
                        wins::set_window_opacity(h, 100);
                    }
                    let snaps = std::mem::take(&mut self.st.layout_undo);
                    for (h, snap) in snaps {
                        wins::restore_window_snapshot(h, snap);
                    }
                    self.say(tr("Reset all windows"), tr("All windows restored to normal state"));
                    self.dirty |= topic::VIEW | topic::APPS;
                }
            }
            Act::SystemBoost => {
                self.trim_memory_now(false);
                let hosts: Vec<(Rect, String, bool)> = self.widgets.iter().map(|w| (w.safe_area(&self.st), w.monitor_key.clone(), w.is_primary)).collect();
                let known: Vec<String> = hosts.iter().map(|(_, k, _)| k.clone()).collect();
                if !hosts.is_empty() && self.st.cfg.widgets.enabled {
                    self.set(|c| {
                        let refs: Vec<&str> = known.iter().map(String::as_str).collect();
                        for (area, key, is_primary) in &hosts {
                            c.widgets.arrange_in(*area, key, *is_primary, &refs);
                        }
                    });
                }
                self.st.own_cpu = util::own_cpu_percent();
                self.st.own_ram_bytes = util::memory_bytes();
                self.say(tr("System boost"), tr("RAM trimmed and desktop optimized"));
                self.dirty |= topic::ALL;
            }
            Act::SpatialSafeRestore => {
                self.st.zen_mode = false;
                self.st.active_scene = Some(smooth_core::spatial::WorkspaceScene::Balanced);
                self.set(|c| {
                    c.alerts.do_not_disturb = false;
                    c.widgets.apply_preset(smooth_core::widgets::WidgetPreset::WindowsPro);
                });
                if !self.run.hands_off {
                    self.st.desktop_icons = wins::set_desktop_icons_visible(true);
                    smooth_platform::power::keep_awake(false);
                    let hwnds: Vec<isize> = self.st.wins.iter().filter(|w| !self.is_own_window(w.hwnd)).map(|w| w.hwnd).collect();
                    for h in hwnds {
                        wins::unpin_topmost(h);
                        wins::set_window_opacity(h, 100);
                    }
                    let snaps = std::mem::take(&mut self.st.layout_undo);
                    for (h, snap) in snaps {
                        wins::restore_window_snapshot(h, snap);
                    }
                }
                self.say(tr("Safe restore all"), tr("Normal desktop restored"));
                self.dirty |= topic::ALL;
            }
            Act::Quit => self.quit(),
            Act::RestartExplorer => util::thread("explorer", || {
                let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                pids.dedup();
                for p in pids {
                    wins::end(p);
                }
                // Windows usually starts it again by itself.
                std::thread::sleep(Duration::from_secs(3));
                if taskbar::explorer_bars().is_empty() {
                    util::run(&util::explorer(), "", false);
                }
            }),
        }
        if done {
            self.leave_menu();
        }
    }

    pub fn windows_of(&self, id: &str, monitor: isize) -> Vec<isize> {
        self.st.windows_on(id, monitor).iter().map(|w| w.hwnd).collect()
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str, monitor: isize) {
        let w = self.windows_of(id, monitor);
        if w.is_empty() {
            let own = self.st.cfg.bar.by_tray.iter().any(|x| x == id);
            let icon = self.st.blinking.get(id).cloned().or_else(|| own.then(|| self.icon_behind(id)).flatten());
            return match icon {
                Some(i) if self.windows_behind(id).is_empty() => self.call_back(id, &i),
                _ => self.launch(id.to_string(), false),
            };
        }
        self.turn_to(id, &w);
    }
    /// The same for some windows, front to back, and the picture they share.
    fn turn_to(&mut self, id: &str, w: &[isize]) {
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| wins::minimized(w[i]));
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.close(false);
                self.poke(id, Poke::Dip);
                wins::minimize(w[i]);
            }
            Some(_) => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                // The one at the very back comes next, so clicking again goes through all of them.
                wins::activate(*w.last().unwrap());
            }
            None => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                wins::activate(w[0]);
            }
        }
    }
    /// A click on a notification whose program finds the right place by itself, and comes to the front there.
    fn hand_over(&mut self, aumid: String, app: &str, click: Click) {
        let id = self.st.sender_of(&aumid, app);
        let front = wins::foreground();
        self.expect();
        self.close(false);
        // A window that stays where it is has to be brought. A program that is only starting would open two.
        if !self.windows_behind(&id).is_empty() {
            self.unanswered = Some((id.clone(), front));
            self.later(Tick::Answer, 1000);
        }
        let link = self.link.clone();
        util::thread("click", move || {
            if !notify::clicked(&aumid, &click) {
                link.send(crate::jobs::Msg::Unheard(id));
            }
        });
    }
    /// A click on something an app said: bring it forward. Unlike a click on its icon, this never puts it away.
    pub fn show(&mut self, id: &str) {
        match self.st.blinking.get(id).cloned() {
            Some(i) if self.windows_behind(id).is_empty() => self.call_back(id, &i),
            _ => self.bring_any(id),
        }
    }
    /// The window of it that comes first, or a new one.
    pub fn bring_any(&mut self, id: &str) {
        self.bring(id, smooth_core::tasks::to_show(&self.windows_behind(id), self.st.active));
    }
    /// Bring back a program that runs without a window: a click on its icon in the notification area. If nothing comes of
    /// it, it is started like any other.
    fn call_back(&mut self, id: &str, i: &tray::Icon) {
        let front = wins::foreground();
        self.expect();
        self.close(false);
        self.starts(id);
        let (x, y) = self.pointer();
        tray::click(i, tray::Click::Left, x, y, windows::Win32::Foundation::RECT { left: x, top: y, right: x + 1, bottom: y + 1 });
        self.unanswered = Some((id.into(), front));
        self.later(Tick::Answer, 1000);
    }
    /// The windows of whoever said something, on whatever screen they are.
    pub fn windows_behind(&self, id: &str) -> Vec<isize> {
        // A program that is not in the app list goes by its path, but its messages have the name it gives itself.
        let of = |mine: &dyn Fn(&str) -> bool| self.st.wins.iter().filter(|w| mine(&w.aumid) || self.st.owner.get(&w.hwnd).is_some_and(|o| mine(o))).map(|w| w.hwnd).collect::<Vec<_>>();
        let all = of(&|o| o == id);
        if all.is_empty() {
            // A browser does not say which of its profiles it was.
            return of(&|o| smooth_core::tasks::is_profile(o, id));
        }
        all
    }
    fn bring(&mut self, id: &str, window: Option<isize>) {
        let Some(w) = window else {
            return self.launch(id.to_string(), false);
        };
        self.close(false);
        self.poke(&self.st.icon_of(id, w), Poke::Hop(STEP));
        wins::activate(w);
    }
    fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.close(false);
        self.starts(&id);
        let profile = self.st.profile(&id).cloned();
        util::thread("launch", move || {
            if let Some(p) = profile {
                let (program, args) = p.start();
                util::run(&program, &args, admin);
            } else {
                apps::launch(&id, admin);
            }
        });
    }
    /// Files were dropped on an app: it opens them.
    pub fn open_files(&mut self, id: String, files: Vec<String>) {
        self.expect();
        self.close(false);
        self.starts(&id);
        let exe = self.st.wins.iter().find(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.exe.clone()).unwrap_or_default();
        let (link, name, profile) = (self.link.clone(), self.st.app_name(&id), self.st.profile(&id).cloned());
        util::thread("open", move || {
            let opened =
                if let Some((program, own)) = profile.map(|p| p.start()) { util::run(&program, &smooth_core::tasks::arguments(&own, &files), false) } else { apps::open_files(&id, &exe, &files) };
            if !opened {
                link.send(crate::jobs::Msg::NotOpened(name));
            }
        });
    }
    fn timer(&mut self, t: Timer) {
        self.st.timer = Some(t);
        self.timer_changed();
        if self.panel() == Some(&What::Start) {
            self.close(true);
        }
    }
    fn dismiss(&mut self, id: u32) {
        // Windows may have filed the message of a tray icon under a number of its own.
        let shown = self.st.toast.as_ref().map(|t| &t.note).filter(|n| n.id == 0 && id == 0);
        if let Some(filed) = shown.and_then(|c| self.st.notes.iter().find(|n| self.st.same_message(c, n))).map(|n| n.id) {
            self.to.notes(notify::Cmd::Remove(filed));
            self.st.notes.retain(|n| n.id != filed);
        }
        if id != 0 {
            self.to.notes(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
        }
        if let Some(Toast { to: To::Timer(_), .. }) = self.st.toast.take_if(|t| t.note.id == id) {
            audio::ring(false);
        }
        self.dirty |= topic::NOTES;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i).cloned(), self.screen(at.monitor)) {
            let mut point = (at.x, at.y);
            if screen.edge.upright() && matches!(at.slot, Slot::Bar(_)) {
                // Programs open their menus at that point, above or below it. This way it is beside the bar.
                let s = Seat { off: crate::layout::strip(&self.st), ..screen.seat(rect(at.x, at.y, 0.0, 0.0)) };
                let r = screen.edge.place((screen.ctx.w, screen.ctx.h), s);
                point = (r.x, r.y);
            }
            let (x, y, place) = screen.on_desktop(point, at.from);
            // Some programs open their menu with the left button too.
            if c == tray::Click::Right || self.shown.panel.is_none() {
                self.begin_tray_menu(screen.input, t.hwnd, tray::owner_pid(&t));
            }
            tray::click(&t, c, x, y, place);
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    fn copy_code(&self, t: &str) -> bool {
        self.run.hands_off || clipboard::write_secret(self.link_host(), t)
    }
    /// Remember what was picked for what was typed.
    pub fn chose(&mut self, h: &Hit) {
        if let Some(what) = crate::search::habit(h) {
            let typed = self.st.draft(Field::Search).to_string();
            self.st.habits.learn(&typed, what, util::now());
            self.unsaved.habits = true;
            self.after(Tick::Save, 500);
        }
    }
    fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// Change what is pinned in Start. From the first change on it has pins of its own.
    pub fn arrange(&mut self, f: impl FnOnce(&mut StartPins)) {
        let mut pins = self.st.start_pins();
        f(&mut pins);
        self.set(|c| c.bar.start_pins = Some(pins));
        if self.st.start_folder.is_some() && self.st.start_folder().is_none() {
            self.show_folder(None);
        }
    }
    pub fn show_folder(&mut self, id: Option<u32>) {
        self.show_focus(None);
        self.set_field(id.is_none().then_some(Field::Search));
        self.st.start_folder = id;
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.dirty |= topic::VIEW;
    }

    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::Search | Field::Filter | Field::Clips | Field::Find => {}
            Field::FolderName => self.set_field(None),
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                // On another day's page a day has to be named only to mean a different one.
                let page = if f == Field::Agenda { self.st.day } else { today };
                let Some(e) = quickadd::parse(&text, today, page) else { return };
                let day = e.day;
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m.unwrap_or(0)) });
                        self.events_changed();
                        if f == Field::Todo {
                            self.st.day = day;
                        }
                        self.written = Some(self.st.own.len() - 1);
                    }
                }
                clear(self);
            }
            Field::Timer => {
                if let Some(s) = quickadd::duration(&text) {
                    clear(self);
                    self.set_field(None);
                    self.timer(Timer::new(s, false));
                }
            }
            Field::WifiPassword => {
                if let Some(ssid) = self.st.wifi_ask.take() {
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, Some(self.st.draft(f).to_string())));
                }
                clear(self);
                self.st.wifi_show = false;
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Calendar => {
                let from = text.trim().trim_matches('"').to_string();
                if let Some(url) = smooth_core::feeds::calendar(&from).or_else(|| smooth_core::feeds::calendar_file(&from)) {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                } else if !from.is_empty() {
                    let path = from.contains('\\') || from.starts_with("file://") || (!from.contains("://") && from.contains('/'));
                    self.say(tr(if path { "There is no such file" } else { "Only addresses that start with https:// work" }), "");
                }
            }
            Field::Limits => {
                // Explorer copies paths in quotes.
                let from = text.trim().trim_matches('"').to_string();
                if from.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if from.starts_with("https://") || std::path::Path::new(&from).is_file() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.ai.sources.contains(&from) {
                            c.ai.sources.push(from)
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("There is no such file"), &from);
                }
            }
            Field::OnlineSource => {
                let from = text.trim().trim_matches('"').to_string();
                if let Some(url) = smooth_core::online::https_url(&from) {
                    let lower = url.to_ascii_lowercase();
                    let kind = if lower.contains("rss") || lower.contains("feed") || lower.contains("atom") || lower.ends_with(".xml") {
                        smooth_core::online::FeedKind::Rss
                    } else {
                        smooth_core::online::FeedKind::StatusPing
                    };
                    let host = url.trim_start_matches("https://").split('/').next().unwrap_or("Source").trim_start_matches("www.").to_string();
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.online.sources.iter().any(|s| s.url == url) {
                            c.online.sources.push(smooth_core::online::OnlineSource { name: host, kind, url, pointer: String::new(), unit: String::new() });
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("Only addresses that start with https:// work"), "");
                }
            }
            Field::Name | Field::Words | Field::Engine | Field::Github | Field::WidgetNote => self.set_field(None),
        }
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::FolderName => {
                if let Some(id) = self.st.start_folder().map(|f| f.id) {
                    self.arrange(|p| p.rename(id, &t));
                }
            }
            Field::Name => self.set(|c| c.general.name = t),
            Field::Words => self.set(|c| c.pill.words = t),
            Field::Engine => {
                let own = if t.is_empty() || t.contains("://") { t } else { format!("https://{t}") };
                self.set(|c| c.search.own = own)
            }
            Field::Github => {
                let name = feeds::github_user(&t).to_string();
                self.set(|c| c.feeds.github = name)
            }
            Field::WidgetNote => {
                let raw = self.st.draft(f).to_string();
                self.set(|c| {
                    if let Some(w) = c.widgets.items.iter_mut().find(|w| w.kind == smooth_core::widgets::WidgetKind::Notes) {
                        w.note = raw;
                    }
                });
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    pub fn picked(&mut self, p: Option<(smooth_core::color::Color, i32, i32, bool)>) {
        self.shown.picker = None;
        self.dirty |= topic::VIEW;
        let Some((c, x, y, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            // Our own copies do not come by like those of others.
            if self.st.cfg.feeds.clipboard {
                self.keep(StashKind::Text(hex.clone()));
            }
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex, x, y);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}
