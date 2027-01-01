//! Hidden background querying of external AI CLIs (Claude Code / Codex) is disabled in this
//! private offline build. Local JSON files already written on disk are still read privately.
use smooth_core::usage::Plan;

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
    Missing,
    Old,
    Silent,
    Nothing,
    Spent,
}

/// Who would see new numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audience {
    Nobody,
    Bar,
    Panel,
}

pub fn known(_who: Who) -> (Option<Plan>, Outcome) {
    (None, Outcome::None)
}

pub fn forget(_who: Who) {}

/// Offline build: never spawns hidden external CLI processes that contact remote servers.
pub fn ask(_who: Who, _seen: Option<i64>, _by: Audience) -> bool {
    false
}
