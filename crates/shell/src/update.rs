//! Self-updating is disabled in this private offline build.
//! Smooth never connects to GitHub or any release server and never downloads or replaces executables.
use crate::jobs::{Link, Msg};
use smooth_core::release::Release;
use std::path::{Path, PathBuf};

/// What came of looking for a new version.
pub enum Answer {
    Newest(Release),
    /// There is no release, or none this program could use.
    Nothing,
    Silence,
}

/// Kept for compatibility with saved state; never queried online.
pub fn memory_file() -> PathBuf {
    crate::app::file("update.json")
}

pub fn clean() {
    clean_beside(&std::env::current_exe().unwrap_or_default());
}

pub fn clean_beside(exe: &Path) {
    for ext in ["new.exe", "old.exe"] {
        let _ = std::fs::remove_file(exe.with_extension(ext));
    }
}

/// Offline build: immediately reports nothing without touching the network or spawning a thread.
pub fn look(link: &Link) {
    link.send(Msg::Release(Answer::Nothing));
}

/// Offline build: never downloads or swaps binaries.
pub fn fetch(link: &Link, _r: Release, _trial: bool) {
    link.send(Msg::Updated(Err("Offline build: automatic updates are disabled".into())));
}

/// Offline build: handover/self-replace is disabled.
pub fn hand_over(_pid: u32, _version: &str, _args: &[String]) {}
