//! Lightweight Windows scanner for AI tools installed or running on this PC
//! (Claude Code, Claude Desktop, Codex, ChatGPT, Antigravity, Gemini CLI, Cursor,
//! Windsurf, GitHub Copilot, OpenCode, T3 Code, Ollama, LM Studio).
use crate::apps::App;
use crate::web;
use smooth_core::ai_apps::{self, AiApp, AiKind, CATALOG};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Scans installed apps, known local directories/executables, running process names, and optionally
/// local loopback LLM servers (Ollama `:11434`, LM Studio `:1234`). Runs on a background thread.
pub fn scan(installed_apps: &[(String, String, String)], running_exes: &[String], query_local_servers: bool) -> Vec<AiApp> {
    let running: HashSet<String> = running_exes.iter().filter_map(|p| Path::new(p).file_name().map(|n| n.to_string_lossy().to_lowercase())).collect();

    let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let roaming = std::env::var_os("APPDATA").map(PathBuf::from);
    let path_dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();

    let has_cmd = |names: &[&str]| -> Option<String> {
        for dir in &path_dirs {
            for name in names {
                let p = dir.join(name);
                if p.is_file() {
                    return Some(p.to_string_lossy().into_owned());
                }
            }
        }
        None
    };

    let mut out = Vec::with_capacity(CATALOG.len());
    for entry in CATALOG {
        let mut is_running = entry.process_names.iter().any(|p| running.contains(*p));
        let mut exe = installed_apps
            .iter()
            .find(|(_, name, _)| {
                let low = name.to_lowercase();
                entry.app_hints.iter().any(|h| low.contains(h))
            })
            .map(|(id, _, target)| if target.is_empty() { id.clone() } else { target.clone() })
            .unwrap_or_default();

        let mut installed = !exe.is_empty() || is_running;
        let mut models = Vec::new();
        let mut status = String::new();

        match entry.id {
            "claude_code" => {
                if let Some(p) = has_cmd(&["claude.exe", "claude.cmd"]) {
                    installed = true;
                    if exe.is_empty() {
                        exe = p;
                    }
                } else if home.as_ref().is_some_and(|h| h.join(".claude").is_dir()) {
                    installed = true;
                }
            }
            "claude_desktop" => {
                let found = local.as_ref().map(|l| l.join(r"AnthropicClaude\claude.exe")).filter(|p| p.is_file());
                if let Some(p) = found {
                    installed = true;
                    exe = p.to_string_lossy().into_owned();
                } else if roaming.as_ref().is_some_and(|r| r.join("Claude").is_dir()) {
                    installed = true;
                }
            }
            "codex" => {
                if let Some(p) = has_cmd(&["codex.exe", "codex.cmd"]) {
                    installed = true;
                    if exe.is_empty() {
                        exe = p;
                    }
                } else if home.as_ref().is_some_and(|h| h.join(".codex").is_dir()) {
                    installed = true;
                }
            }
            "antigravity" => {
                if let Some(p) = has_cmd(&["agy.exe", "agy.cmd", "antigravity.exe"]) {
                    installed = true;
                    if exe.is_empty() {
                        exe = p;
                    }
                } else if home.as_ref().is_some_and(|h| h.join(".gemini").join("antigravity").is_dir()) || local.as_ref().is_some_and(|l| l.join(r"Programs\Antigravity").is_dir()) {
                    installed = true;
                }
            }
            "gemini_cli" => {
                if let Some(p) = has_cmd(&["gemini.exe", "gemini.cmd"]) {
                    installed = true;
                    if exe.is_empty() {
                        exe = p;
                    }
                } else if home.as_ref().is_some_and(|h| h.join(".gemini").is_dir()) {
                    installed = true;
                }
            }
            "cursor" => {
                let found = local.as_ref().map(|l| l.join(r"Programs\cursor\Cursor.exe")).filter(|p| p.is_file());
                if let Some(p) = found {
                    installed = true;
                    exe = p.to_string_lossy().into_owned();
                } else if home.as_ref().is_some_and(|h| h.join(".cursor").is_dir()) || roaming.as_ref().is_some_and(|r| r.join("Cursor").is_dir()) {
                    installed = true;
                }
            }
            "windsurf" => {
                let found = local.as_ref().map(|l| l.join(r"Programs\Windsurf\Windsurf.exe")).filter(|p| p.is_file());
                if let Some(p) = found {
                    installed = true;
                    exe = p.to_string_lossy().into_owned();
                } else if home.as_ref().is_some_and(|h| h.join(".codeium").is_dir()) || roaming.as_ref().is_some_and(|r| r.join("Windsurf").is_dir()) {
                    installed = true;
                }
            }
            "opencode" => {
                if let Some(p) = has_cmd(&["opencode.exe", "opencode.cmd"]) {
                    installed = true;
                    if exe.is_empty() {
                        exe = p;
                    }
                } else if crate::opencode::database().is_some() {
                    installed = true;
                }
            }
            "copilot" => {
                if crate::copilot::root().is_some() {
                    installed = true;
                }
            }
            "t3" => {
                if crate::agents::root().is_some_and(|r| r.exists()) {
                    installed = true;
                }
            }
            "ollama" => {
                if let Some(p) = local.as_ref().map(|l| l.join(r"Programs\Ollama\ollama app.exe")).filter(|p| p.is_file()).or_else(|| has_cmd(&["ollama.exe"]).map(PathBuf::from)) {
                    installed = true;
                    if exe.is_empty() {
                        exe = p.to_string_lossy().into_owned();
                    }
                }
                if query_local_servers {
                    if let Ok(ps_json) = web::get_local("http://127.0.0.1:11434/api/ps", 256 << 10) {
                        is_running = true;
                        installed = true;
                        let loaded = ai_apps::parse_ollama_ps(&ps_json);
                        let loaded_n = loaded.len();
                        for m in loaded {
                            models.push(format!("● {}", m.name));
                        }
                        if let Ok(tags_json) = web::get_local("http://127.0.0.1:11434/api/tags", 512 << 10) {
                            let all = ai_apps::parse_ollama_tags(&tags_json);
                            for m in all {
                                if !models.iter().any(|x| x.ends_with(&m.name)) && models.len() < 8 {
                                    models.push(m.name);
                                }
                            }
                        }
                        status = if loaded_n > 0 { format!("{loaded_n} loaded · Unlimited local") } else { format!("{} local models · Unlimited", models.len()) };
                    }
                }
            }
            "lm_studio" => {
                if let Some(p) = local.as_ref().map(|l| l.join(r"Programs\LM Studio\LM Studio.exe")).filter(|p| p.is_file()) {
                    installed = true;
                    if exe.is_empty() {
                        exe = p.to_string_lossy().into_owned();
                    }
                }
                if query_local_servers {
                    if let Ok(lms_json) = web::get_local("http://127.0.0.1:1234/v1/models", 256 << 10) {
                        is_running = true;
                        installed = true;
                        models = ai_apps::parse_lm_studio_models(&lms_json).into_iter().take(6).collect();
                        status = format!("{} loaded · Unlimited local", models.len());
                    }
                }
            }
            _ => {}
        }

        if status.is_empty() && matches!(entry.kind, AiKind::LocalServer) && installed {
            status = "Unlimited local".into();
        }

        out.push(AiApp {
            id: entry.id.into(),
            name: entry.name.into(),
            maker: entry.maker.into(),
            kind: entry.kind,
            installed,
            running: is_running,
            exe,
            features: entry.features.to_vec(),
            models,
            plan: None,
            status,
            active_agents: 0,
            waiting_agents: 0,
        });
    }
    out
}

/// Helper to pack `App` slices into Send-safe `(id, name, target)` tuples for background scanning.
pub fn pack_apps(apps: &[App]) -> Vec<(String, String, String)> {
    apps.iter().map(|a| (a.id.clone(), a.name.clone(), a.target.clone())).collect()
}
