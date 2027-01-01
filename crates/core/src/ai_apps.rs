//! Unified registry and parsers for AI programs installed on the device:
//! limits, quotas, local model servers (Ollama, LM Studio), active agents, and features.
use crate::agents::{Agent, Maker};
use crate::date::DAY;
use crate::usage::{Money, Plan, Window};
use serde_json::Value;

/// Category of an AI tool on the user's machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiKind {
    Ide,
    Cli,
    Desktop,
    LocalServer,
    CloudApi,
}

impl AiKind {
    pub const fn label(self) -> &'static str {
        match self {
            AiKind::Ide => "AI Editor",
            AiKind::Cli => "CLI Agent",
            AiKind::Desktop => "Desktop App",
            AiKind::LocalServer => "Local LLM",
            AiKind::CloudApi => "Cloud API",
        }
    }
}

/// A local model reported by Ollama or LM Studio.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocalModel {
    pub name: String,
    pub size_bytes: u64,
    pub running: bool,
    pub parameter_size: String,
}

/// Status, limits, models, and features of an AI program on this PC.
#[derive(Clone, Debug, PartialEq)]
pub struct AiApp {
    pub id: String,
    pub name: String,
    pub maker: String,
    pub kind: AiKind,
    pub installed: bool,
    pub running: bool,
    /// Launch path or command if detected on disk.
    pub exe: String,
    /// Key product capabilities shown in the AI Command Center.
    pub features: Vec<&'static str>,
    /// Loaded or available models (e.g. Ollama / LM Studio / configured model).
    pub models: Vec<String>,
    /// Active plan usage or balance linked from `usage::Plan`.
    pub plan: Option<Plan>,
    /// Human-readable status line when no rate-limit window is attached yet.
    pub status: String,
    /// Number of active coding/chat agent sessions associated with this tool.
    pub active_agents: usize,
    /// Number of agent sessions currently waiting for user approval/input.
    pub waiting_agents: usize,
}

/// Static catalog entry for known AI programs on Windows.
pub struct KnownAi {
    pub id: &'static str,
    pub name: &'static str,
    pub maker: &'static str,
    pub kind: AiKind,
    pub features: &'static [&'static str],
    pub process_names: &'static [&'static str],
    pub app_hints: &'static [&'static str],
}

pub const CATALOG: &[KnownAi] = &[
    KnownAi {
        id: "claude_code",
        name: "Claude Code",
        maker: "Claude",
        kind: AiKind::Cli,
        features: &["Agentic CLI", "MCP", "Hooks", "5h & Weekly Limits"],
        process_names: &["claude.exe"],
        app_hints: &["claude code"],
    },
    KnownAi {
        id: "claude_desktop",
        name: "Claude Desktop",
        maker: "Claude",
        kind: AiKind::Desktop,
        features: &["Chat & Projects", "Artifacts", "MCP Servers", "Plan Quotas"],
        process_names: &["claude.exe"],
        app_hints: &["claude"],
    },
    KnownAi {
        id: "codex",
        name: "OpenAI Codex",
        maker: "Codex",
        kind: AiKind::Cli,
        features: &["Coding Agent", "Sandbox", "App Server", "Plan & Spend Limits"],
        process_names: &["codex.exe"],
        app_hints: &["codex"],
    },
    KnownAi {
        id: "chatgpt",
        name: "ChatGPT",
        maker: "OpenAI",
        kind: AiKind::Desktop,
        features: &["Desktop Chat", "Voice", "Canvas", "Deep Research"],
        process_names: &["chatgpt.exe"],
        app_hints: &["chatgpt"],
    },
    KnownAi {
        id: "antigravity",
        name: "Antigravity",
        maker: "Antigravity",
        kind: AiKind::Ide,
        features: &["Multi-Agent IDE", "Gemini Models", "Browser Agent", "Model Buckets"],
        process_names: &["antigravity.exe", "agy.exe"],
        app_hints: &["antigravity"],
    },
    KnownAi {
        id: "gemini_cli",
        name: "Gemini CLI",
        maker: "Google",
        kind: AiKind::Cli,
        features: &["Terminal Agent", "Google Search", "MCP", "Free Daily Tier"],
        process_names: &["gemini.exe"],
        app_hints: &["gemini"],
    },
    KnownAi {
        id: "cursor",
        name: "Cursor",
        maker: "Cursor",
        kind: AiKind::Ide,
        features: &["Composer", "Tab Autocomplete", "Background Agents", "MCP"],
        process_names: &["cursor.exe"],
        app_hints: &["cursor"],
    },
    KnownAi {
        id: "windsurf",
        name: "Windsurf",
        maker: "Codeium",
        kind: AiKind::Ide,
        features: &["Cascade Agent", "Supercomplete", "Memories", "Flow Credits"],
        process_names: &["windsurf.exe"],
        app_hints: &["windsurf"],
    },
    KnownAi {
        id: "copilot",
        name: "GitHub Copilot",
        maker: "GitHub",
        kind: AiKind::Ide,
        features: &["Copilot Agent", "Code Edits", "PR Review", "CLI Sessions"],
        process_names: &["copilot.exe"],
        app_hints: &["github copilot", "visual studio code"],
    },
    KnownAi {
        id: "opencode",
        name: "OpenCode",
        maker: "OpenCode",
        kind: AiKind::Cli,
        features: &["Multi-Model CLI", "LSP Tools", "Live Sessions"],
        process_names: &["opencode.exe"],
        app_hints: &["opencode"],
    },
    KnownAi {
        id: "t3",
        name: "T3 Code",
        maker: "T3",
        kind: AiKind::Desktop,
        features: &["Multi-Model Chat", "WSL Sync", "Live Agent State"],
        process_names: &["t3 code.exe", "t3code.exe"],
        app_hints: &["t3 code", "t3code"],
    },
    KnownAi {
        id: "ollama",
        name: "Ollama",
        maker: "Ollama",
        kind: AiKind::LocalServer,
        features: &["Offline Local LLMs", "No Rate Limits", "GPU Acceleration", "OpenAI API"],
        process_names: &["ollama.exe", "ollama app.exe"],
        app_hints: &["ollama"],
    },
    KnownAi {
        id: "lm_studio",
        name: "LM Studio",
        maker: "LM Studio",
        kind: AiKind::LocalServer,
        features: &["Local Model Hub", "GGUF & MLX", "Local API Server", "Unlimited Offline"],
        process_names: &["lm studio.exe"],
        app_hints: &["lm studio"],
    },
    KnownAi { id: "deepseek", name: "DeepSeek API", maker: "DeepSeek", kind: AiKind::CloudApi, features: &["R1 & V3 Models", "Balance Tracking", "Low-Cost API"], process_names: &[], app_hints: &[] },
    KnownAi {
        id: "openrouter",
        name: "OpenRouter",
        maker: "OpenRouter",
        kind: AiKind::CloudApi,
        features: &["Unified 200+ Models", "Credit Balance", "Smart Routing"],
        process_names: &[],
        app_hints: &[],
    },
];

/// Parses Ollama `GET http://127.0.0.1:11434/api/tags` JSON.
pub fn parse_ollama_tags(json: &str) -> Vec<LocalModel> {
    let Ok(v) = serde_json::from_str::<Value>(json) else { return vec![] };
    let Some(models) = v.get("models").and_then(Value::as_array) else { return vec![] };
    models
        .iter()
        .filter_map(|m| {
            let name = m.get("name").or_else(|| m.get("model"))?.as_str()?.trim();
            if name.is_empty() {
                return None;
            }
            Some(LocalModel {
                name: name.into(),
                size_bytes: m.get("size").and_then(Value::as_u64).unwrap_or(0),
                running: false,
                parameter_size: m.pointer("/details/parameter_size").and_then(Value::as_str).unwrap_or("").into(),
            })
        })
        .collect()
}

/// Parses Ollama `GET http://127.0.0.1:11434/api/ps` JSON (currently loaded models in RAM/VRAM).
pub fn parse_ollama_ps(json: &str) -> Vec<LocalModel> {
    let mut list = parse_ollama_tags(json);
    for m in &mut list {
        m.running = true;
    }
    list
}

/// Parses OpenAI-compatible `GET http://127.0.0.1:1234/v1/models` (LM Studio / llama.cpp / vLLM).
pub fn parse_lm_studio_models(json: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<Value>(json) else { return vec![] };
    let Some(data) = v.get("data").and_then(Value::as_array) else { return vec![] };
    data.iter().filter_map(|m| m.get("id")?.as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from)).collect()
}

/// Parses a Cursor usage JSON payload (either `https://www.cursor.com/api/usage` format or saved snapshot).
pub fn parse_cursor_usage(json: &str, seen: i64) -> Option<Plan> {
    let v: Value = serde_json::from_str(json).ok()?;
    let mut windows = vec![];
    // Standard Cursor usage object: {"gpt-4": {"numRequests": 120, "maxRequestUsage": 500}, ...}
    for (bucket, label) in [("gpt-4", "Fast requests"), ("gpt-3.5-turbo", "Standard"), ("claude-3.5-sonnet", "Claude")] {
        if let Some(b) = v.get(bucket).and_then(Value::as_object) {
            let used = b.get("numRequests").and_then(Value::as_f64);
            let max = b.get("maxRequestUsage").and_then(Value::as_f64).filter(|m| *m > 0.0);
            if let (Some(u), Some(m)) = (used, max) {
                windows.push(Window { label: label.into(), used: ((u / m) * 100.0).clamp(0.0, 100.0) as f32, resets_at: 0, length: 30 * DAY, worth: None });
            }
        }
    }
    // Alternate flat format: {"used_requests": 100, "max_requests": 500}
    if windows.is_empty() {
        let used = v.get("used_requests").or_else(|| v.get("numRequests")).and_then(Value::as_f64);
        let max = v.get("max_requests").or_else(|| v.get("maxRequestUsage")).and_then(Value::as_f64).filter(|m| *m > 0.0);
        if let (Some(u), Some(m)) = (used, max) {
            windows.push(Window { label: "Monthly".into(), used: ((u / m) * 100.0).clamp(0.0, 100.0) as f32, resets_at: 0, length: 30 * DAY, worth: None });
        }
    }
    (!windows.is_empty()).then(|| Plan { id: "cursor".into(), name: "Cursor".into(), maker: "Cursor".into(), windows, seen, ..Default::default() })
}

/// Parses Windsurf / Codeium prompt & flow credits JSON snapshot.
pub fn parse_windsurf_usage(json: &str, seen: i64) -> Option<Plan> {
    let v: Value = serde_json::from_str(json).ok()?;
    let mut windows = vec![];
    for (u_key, m_key, label) in
        [("usedPromptCredits", "availablePromptCredits", "Prompt credits"), ("usedFlowCredits", "availableFlowCredits", "Flow credits"), ("used_credits", "total_credits", "Credits")]
    {
        let used = v.get(u_key).and_then(Value::as_f64);
        let max = v.get(m_key).and_then(Value::as_f64).filter(|m| *m > 0.0);
        if let (Some(u), Some(m)) = (used, max) {
            windows.push(Window { label: label.into(), used: ((u / m) * 100.0).clamp(0.0, 100.0) as f32, resets_at: 0, length: 30 * DAY, worth: None });
        }
    }
    let balance = v.get("remaining_usd").and_then(Value::as_f64).and_then(|a| Money::new(a, "USD"));
    (!windows.is_empty() || balance.is_some()).then(|| Plan { id: "windsurf".into(), name: "Windsurf".into(), maker: "Codeium".into(), windows, balance, seen, ..Default::default() })
}

/// Links detected AI apps with live usage `Plan`s and active `Agent` sessions, returning a clean
/// prioritized list (running & active first, then installed/with-limits).
pub fn merge_apps(mut detected: Vec<AiApp>, plans: &[Plan], agents: &[Agent]) -> Vec<AiApp> {
    let matches_plan = |app: &AiApp, p: &Plan| {
        let m = p.maker.to_lowercase();
        let n = p.name.to_lowercase();
        let id = app.id.as_str();
        match id {
            "claude_code" => p.id == "claude" || m == "claude",
            "claude_desktop" => p.id.starts_with("claude:") || (m == "claude" && n.contains("claude")),
            "codex" => p.id == "codex" || m == "codex" || m == "openai",
            "antigravity" => m.contains("antigravity") || n.contains("gemini") || n.contains("antigravity"),
            "cursor" => m.contains("cursor") || n.contains("cursor"),
            "windsurf" => m.contains("windsurf") || m.contains("codeium"),
            "deepseek" => m.contains("deepseek"),
            "openrouter" => m.contains("openrouter"),
            _ => m == app.maker.to_lowercase(),
        }
    };
    let agent_maker = |id: &str| match id {
        "t3" => Some(Maker::T3),
        "copilot" => Some(Maker::Copilot),
        "opencode" => Some(Maker::OpenCode),
        _ => None,
    };

    for app in &mut detected {
        if app.plan.is_none() {
            app.plan = plans.iter().find(|p| matches_plan(app, p)).cloned();
        }
        if let Some(mk) = agent_maker(&app.id) {
            app.active_agents = agents.iter().filter(|a| a.by == mk).count();
            app.waiting_agents = agents.iter().filter(|a| a.by == mk && a.phase.waits()).count();
            if app.active_agents > 0 {
                app.running = true;
                app.installed = true;
            }
        }
        if app.plan.is_some() && matches!(app.kind, AiKind::CloudApi) {
            app.installed = true;
        }
    }

    // Add any extra user-supplied plans that did not match a catalog entry (custom JSON/HTTPS endpoints).
    for p in plans {
        let already = detected.iter().any(|a| a.plan.as_ref().is_some_and(|ap| ap.id == p.id));
        if !already {
            detected.push(AiApp {
                id: format!("custom:{}", p.id),
                name: p.name.clone(),
                maker: p.maker.clone(),
                kind: AiKind::CloudApi,
                installed: true,
                running: false,
                exe: String::new(),
                features: vec!["Custom Limit Source", "Live Quota"],
                models: vec![],
                plan: Some(p.clone()),
                status: String::new(),
                active_agents: 0,
                waiting_agents: 0,
            });
        }
    }

    // Keep entries that are installed, running, have live limits, or have loaded local models.
    detected.retain(|a| a.installed || a.running || a.plan.is_some() || !a.models.is_empty());

    detected.sort_by(|a, b| {
        b.waiting_agents
            .cmp(&a.waiting_agents)
            .then_with(|| b.running.cmp(&a.running))
            .then_with(|| b.plan.is_some().cmp(&a.plan.is_some()))
            .then_with(|| b.active_agents.cmp(&a.active_agents))
            .then_with(|| a.name.cmp(&b.name))
    });
    detected
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ollama_and_lm_studio_models() {
        let tags = r#"{"models":[{"name":"qwen2.5-coder:14b","size":9000000000,"details":{"parameter_size":"14B"}},{"name":"llama3.2:latest","size":2000000000}]}"#;
        let list = parse_ollama_tags(tags);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "qwen2.5-coder:14b");
        assert_eq!(list[0].parameter_size, "14B");
        assert!(!list[0].running);

        let ps = parse_ollama_ps(tags);
        assert!(ps.iter().all(|m| m.running));

        let lms = parse_lm_studio_models(r#"{"data":[{"id":"deepseek-r1-distill-qwen-7b"},{"id":"gemma-3-12b"}]}"#);
        assert_eq!(lms, ["deepseek-r1-distill-qwen-7b", "gemma-3-12b"]);
    }

    #[test]
    fn parses_cursor_and_windsurf_usage_snapshots() {
        let cur = parse_cursor_usage(r#"{"gpt-4":{"numRequests":125,"maxRequestUsage":500}}"#, 42).unwrap();
        assert_eq!(cur.maker, "Cursor");
        assert_eq!(cur.windows[0].used, 25.0);

        let ws = parse_windsurf_usage(r#"{"usedPromptCredits":150,"availablePromptCredits":500,"usedFlowCredits":50,"availableFlowCredits":200}"#, 42).unwrap();
        assert_eq!(ws.windows.len(), 2);
        assert_eq!(ws.windows[0].used, 30.0);
        assert_eq!(ws.windows[1].used, 25.0);
    }

    #[test]
    fn merges_and_prioritizes_running_and_limited_ai_apps() {
        let base = vec![
            AiApp {
                id: "cursor".into(),
                name: "Cursor".into(),
                maker: "Cursor".into(),
                kind: AiKind::Ide,
                installed: true,
                running: false,
                exe: r"C:\Cursor\Cursor.exe".into(),
                features: vec!["Composer"],
                models: vec![],
                plan: None,
                status: String::new(),
                active_agents: 0,
                waiting_agents: 0,
            },
            AiApp {
                id: "ollama".into(),
                name: "Ollama".into(),
                maker: "Ollama".into(),
                kind: AiKind::LocalServer,
                installed: true,
                running: true,
                exe: String::new(),
                features: vec!["Local LLM"],
                models: vec!["qwen2.5:7b".into()],
                plan: None,
                status: "1 model loaded".into(),
                active_agents: 0,
                waiting_agents: 0,
            },
        ];
        let plan = Plan { id: "custom-api".into(), name: "My API".into(), maker: "Custom".into(), ..Default::default() };
        let merged = merge_apps(base, &[plan], &[]);
        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].id, "ollama");
        assert_eq!(merged[1].id, "custom:custom-api");
        assert_eq!(merged[2].id, "cursor");
    }
}
