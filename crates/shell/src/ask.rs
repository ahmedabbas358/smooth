//! Asks Claude Code and Codex how much of their limits is used. What they write down by themselves only changes while they are used in a
//! terminal. They sign in by themselves; Smooth sees percentages and times.
use smooth_core::usage::{self, Plan, Report};
use smooth_platform::ask::{talk, Next};
use smooth_platform::util;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

/// They take one or two seconds.
const PATIENCE: Duration = Duration::from_secs(30);
/// Seconds between two questions, and the age at which numbers are worth a new one, while somebody looks at all of them.
const AGAIN: i64 = 600;
/// The same while they are only on the bar.
const WATCH: i64 = 1800;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Claude,
    Codex,
}
/// How the last question went.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Outcome {
    #[default]
    None,
    Limits,
    /// It is not on this computer, or only one that is too old.
    Missing,
    Old,
    /// It did not start, or did not answer in time.
    Silent,
    /// An answer without limits in it.
    Nothing,
    /// The question counted towards the limits.
    Spent,
}
/// Who would see new numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audience {
    Nobody,
    /// They are on the bar, among other things.
    Bar,
    /// Somebody has opened them.
    Panel,
}

struct Memory {
    /// When it was last asked, however that went.
    at: Option<i64>,
    outcome: Outcome,
    plan: Option<Plan>,
}
static MEMORY: [Mutex<Memory>; 2] = [const { Mutex::new(Memory::NEW) }; 2];

impl Memory {
    const NEW: Memory = Memory { at: None, outcome: Outcome::None, plan: None };
    /// Whether to ask now. `seen`: how old the newest numbers are, whoever they come from.
    fn due(&self, now: i64, seen: Option<i64>, by: Audience) -> bool {
        let within = |time: i64| [self.at, seen].into_iter().flatten().any(|t| (0..time).contains(&(now - t)));
        self.outcome != Outcome::Spent
            && match by {
                Audience::Nobody => false,
                Audience::Bar => !within(WATCH),
                Audience::Panel => !within(AGAIN),
            }
    }
    fn heard(&mut self, answer: Result<Report, Outcome>) {
        self.outcome = match answer {
            Ok(Report::Limits(p)) => {
                self.plan = Some(p);
                Outcome::Limits
            }
            Ok(Report::Nothing) => Outcome::Nothing,
            Ok(Report::Spent) => Outcome::Spent,
            Err(o) => o,
        };
    }
}

/// What is known from asking so far.
pub fn known(who: Who) -> (Option<Plan>, Outcome) {
    let m = MEMORY[who as usize].lock().unwrap();
    (m.plan.clone(), m.outcome)
}
/// It was switched off, or somebody else has signed in: the next question is the first again. Unless questions cost something.
pub fn forget(who: Who) {
    let mut m = MEMORY[who as usize].lock().unwrap();
    if m.outcome != Outcome::Spent {
        *m = Memory::NEW;
    }
}
/// Ask if it is time to, which takes a moment. `true` if there is something new to tell.
pub fn ask(who: Who, seen: Option<i64>, by: Audience) -> bool {
    {
        let mut m = MEMORY[who as usize].lock().unwrap();
        let now = util::now();
        if !m.due(now, seen, by) {
            return false;
        }
        // Nobody else asks while this one waits for the answer.
        m.at = Some(now);
    }
    let answer = match who {
        Who::Claude => find_claude().and_then(|exe| claude(&exe, &util::data_dir(), PATIENCE)),
        Who::Codex => find_codex().ok_or(Outcome::Missing).and_then(|exe| codex(&exe, &util::data_dir(), PATIENCE)),
    };
    MEMORY[who as usize].lock().unwrap().heard(answer);
    true
}

/// Claude Code answers `/usage` by itself, and that costs nothing. Anything else in its place would be a question to the model, so these go to
/// the program as they are, never through a shell. Versions without `--safe-mode` refuse to start with it, before they send anything; it also
/// keeps out hooks, plugins and servers of the user, which have no business here.
const QUESTION: [&str; 9] = ["-p", "/usage", "--output-format", "stream-json", "--verbose", "--safe-mode", "--no-session-persistence", "--tools", ""];
/// The first version with `--safe-mode`.
const OLDEST: Version = [2, 1, 169];
type Version = [u32; 3];

fn claude(exe: &Path, dir: &Path, time: Duration) -> Result<Report, Outcome> {
    let mut all = String::new();
    let done = talk(exe, &QUESTION, dir, time, None, |line| {
        all += line;
        all.push('\n');
        Next::Listen
    });
    match (usage::claude_report(&all, util::now()), done) {
        (Report::Nothing, Err(_) | Ok(false)) => Err(Outcome::Silent),
        (r, _) => Ok(r),
    }
}
/// Codex brings a server for programs like editors, which talks through its input and output, one JSON object per line.
fn codex(exe: &Path, dir: &Path, time: Duration) -> Result<Report, Outcome> {
    let hello = format!(r#"{{"id":1,"method":"initialize","params":{{"clientInfo":{{"name":"smooth","title":"Smooth","version":"{}"}},"capabilities":null}}}}"#, env!("CARGO_PKG_VERSION"));
    let mut answer = None;
    let done = talk(exe, &["app-server"], dir, time, Some(&hello), |line| {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { return Next::Listen };
        // It tells news in between, which have no number.
        match v.get("id").and_then(|i| i.as_i64()) {
            Some(1) if v.get("result").is_some() => Next::Say("{\"method\":\"initialized\"}\n{\"id\":2,\"method\":\"account/rateLimits/read\"}".into()),
            Some(1 | 2) => {
                answer = Some(usage::codex_report(&v["result"], util::now()));
                Next::End
            }
            _ => Next::Listen,
        }
    });
    done.ok().and(answer).ok_or(Outcome::Silent)
}

/// The newest Claude Code on this computer.
fn find_claude() -> Result<PathBuf, Outcome> {
    newest(claude_places(), |p| {
        let says = |what| smooth_platform::wins::says(&p.to_string_lossy(), what);
        // The Claude app is called `claude.exe` too, and would open a window.
        says("ProductName").filter(|n| n == "Claude Code").and_then(|_| version(&says("ProductVersion")?))
    })
}
fn newest(all: Vec<PathBuf>, about: impl Fn(&Path) -> Option<Version>) -> Result<PathBuf, Outcome> {
    let (v, p) = all.into_iter().filter_map(|p| Some((about(&p)?, p))).max_by_key(|x| x.0).ok_or(Outcome::Missing)?;
    if v >= OLDEST {
        Ok(p)
    } else {
        Err(Outcome::Old)
    }
}
fn version(s: &str) -> Option<Version> {
    let mut n = s.split('.').map(|n| n.trim().parse().ok());
    Some([n.next()??, n.next()??, n.next()??])
}

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute())
}
fn list(dir: PathBuf) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
}
fn named(p: &Path, start: &str) -> bool {
    p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(start))
}
/// Where programs for the terminal are, those of npm too.
fn commands() -> Vec<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut dirs: Vec<PathBuf> = std::env::split_paths(&path).filter(|d| d.is_absolute()).collect();
    dirs.extend(var("USERPROFILE").map(|h| h.join(r".local\bin")));
    dirs.extend(var("APPDATA").map(|d| d.join("npm")));
    dirs
}
/// The folders of an extension for VS Code, and for whatever is made from that.
fn extensions(start: &str) -> Vec<PathBuf> {
    let editors = var("USERPROFILE").into_iter().flat_map(list).filter(|p| named(p, "."));
    editors.flat_map(|e| list(e.join("extensions"))).filter(|p| named(p, start)).collect()
}
fn claude_places() -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = commands().iter().flat_map(|d| [d.join("claude.exe"), d.join(r"node_modules\@anthropic-ai\claude-code\bin\claude.exe")]).collect();
    all.extend(extensions("anthropic.claude-code-").iter().map(|p| p.join(r"resources\native-binary\claude.exe")));
    let editions = var("LOCALAPPDATA").into_iter().flat_map(|l| {
        let packages = list(l.join("Packages")).filter(|p| named(p, "Claude_")).map(|p| p.join(r"LocalCache\Roaming\Claude"));
        list(l.join("Claude-Data")).chain(packages).collect::<Vec<_>>()
    });
    for version in editions.chain(var("APPDATA").map(|d| d.join("Claude"))).flat_map(|d| list(d.join("claude-code"))) {
        all.extend(list(version.clone()).map(|d| d.join("claude.exe")));
        all.push(version.join("claude.exe"));
    }
    all.retain(|p| p.is_file());
    all
}
/// The Codex that was installed last. Its file does not say which version it is.
fn find_codex() -> Option<PathBuf> {
    let mut all: Vec<PathBuf> = commands().iter().map(|d| d.join("codex.exe")).filter(|p| p.is_file()).collect();
    for root in commands().iter().map(|d| d.join(r"node_modules\@openai")).chain(extensions("openai.chatgpt-").iter().map(|p| p.join("bin"))) {
        below(root, 8, &mut all);
    }
    all.into_iter().filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p))).max().map(|x| x.1)
}
fn below(dir: PathBuf, deep: u32, found: &mut Vec<PathBuf>) {
    for p in list(dir) {
        if p.is_dir() {
            if deep > 0 {
                below(p, deep - 1, found);
            }
        } else if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("codex.exe")) {
            found.push(p);
        }
    }
}
