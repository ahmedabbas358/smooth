//! Memory and CPU budget policies, adaptive polling cadence, and formatting helpers
//! engineered to keep Smooth well under 5% RAM and 5% CPU usage.

/// Typical combined private RAM of Windows 11's native shell components
/// (explorer.exe + StartMenuExperienceHost + SearchHost + ShellExperienceHost + Widgets).
pub const WINDOWS_SHELL_BASELINE_MB: f32 = 320.0;

/// Target upper bounds for Smooth's own resource footprint.
pub const MAX_CPU_PERCENT_TARGET: f32 = 5.0;
pub const MAX_RAM_PERCENT_TARGET: f32 = 5.0;

/// Icon cache caps. Lower caps drastically cut resident bitmap memory in long sessions.
pub const MAX_ICONS_LOW_RAM: usize = 84;
pub const MAX_ICONS_NORMAL: usize = 220;

/// Delay (ms) after closing a panel before releasing temporary surfaces and caches.
pub const TRIM_DELAY_LOW_RAM_MS: u64 = 1_500;
pub const TRIM_DELAY_NORMAL_MS: u64 = 4_500;

/// Minimum user idle seconds before background stat polling slows down or pauses.
pub const IDLE_PAUSE_SECS: u32 = 90;

/// Returns the icon cache limit for the current memory profile.
pub const fn icon_cap(low_ram: bool) -> usize {
    if low_ram {
        MAX_ICONS_LOW_RAM
    } else {
        MAX_ICONS_NORMAL
    }
}

/// Number of background icon-loading worker threads to spawn.
pub const fn loader_threads(low_ram: bool, eco_cpu: bool) -> usize {
    if low_ram || eco_cpu {
        2
    } else {
        4
    }
}

/// Whether bar icon sprites should render at 2x oversampling (only needed when magnification is active
/// and neither low-RAM nor eco-CPU mode is enabled).
pub const fn icon_oversample(magnify: bool, low_ram: bool, eco_cpu: bool) -> bool {
    magnify && !low_ram && !eco_cpu
}

/// Whether continuous WASAPI audio-spectrum FFT animations should run in the background.
/// Disabled in eco-CPU / low-RAM / battery-saver mode to keep background CPU near 0%.
pub const fn allow_live_wave(eco_cpu: bool, low_ram: bool, saving: bool) -> bool {
    !eco_cpu && !low_ram && !saving
}

/// Duration (ms) for DWM backdrop refresh animation after a panel closes.
/// `0` skips the 60–144 FPS DWM re-blur storm completely.
pub const fn freshen_ms(low_ram: bool, eco_cpu: bool) -> u64 {
    if low_ram || eco_cpu {
        0
    } else {
        180
    }
}

/// Adaptive polling interval (ms) for hardware stats (CPU/RAM/GPU/Disk/Net).
/// Slows down automatically in eco mode to stay well under 5% CPU.
pub const fn stats_interval_ms(eco_cpu: bool, low_ram: bool, panel_open: bool, widget_only: bool) -> u64 {
    if panel_open {
        if eco_cpu {
            2_000
        } else {
            1_500
        }
    } else if eco_cpu || low_ram {
        if widget_only {
            4_000
        } else {
            3_500
        }
    } else if widget_only {
        3_000
    } else {
        2_000
    }
}

/// Adaptive interval (ms) for window-visibility / fullscreen watchdog (`Tick::Look`).
pub const fn look_interval_ms(eco_cpu: bool, any_covered_or_hidden: bool) -> u64 {
    if any_covered_or_hidden {
        if eco_cpu {
            2_500
        } else {
            1_500
        }
    } else if eco_cpu {
        4_000
    } else {
        2_500
    }
}

/// Returns the delay after closing a panel before trimming caches and memory.
pub const fn trim_delay_ms(low_ram: bool) -> u64 {
    if low_ram {
        TRIM_DELAY_LOW_RAM_MS
    } else {
        TRIM_DELAY_NORMAL_MS
    }
}

/// Returns true if a cached image key is transient (panel-only) and should be dropped
/// when no panel using it is open.
pub fn is_transient_image(key: &str, clips_or_shot_open: bool, notes_open: bool, wall_open: bool) -> bool {
    if key.starts_with("big:") || (key.starts_with("preview:") && !clips_or_shot_open) {
        return true;
    }
    if key.starts_with("face:") && !notes_open {
        return true;
    }
    if key.starts_with("wall:") && !wall_open {
        return true;
    }
    false
}

/// Returns true when the key must be kept during cache eviction (active tray icons).
pub fn is_pinned_cache_key(key: &str) -> bool {
    key.starts_with("tray:")
}

/// Formats a byte count into a human-readable megabyte string (e.g. `"14.2 MB"`).
pub fn format_mb(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb < 10.0 {
        format!("{mb:.2} MB")
    } else {
        format!("{mb:.1} MB")
    }
}

/// Formats Smooth's own CPU percentage cleanly (`"0.4%"`, `"1.8%"`).
pub fn format_cpu(pct: f32) -> String {
    let v = if pct.is_finite() { pct.clamp(0.0, 100.0) } else { 0.0 };
    if v < 10.0 {
        format!("{v:.1}%")
    } else {
        format!("{v:.0}%")
    }
}

/// Percentage of total physical system RAM consumed by this process.
pub fn ram_percent(process_bytes: u64, total_bytes: u64) -> f32 {
    if total_bytes == 0 {
        return 0.0;
    }
    ((process_bytes as f64 / total_bytes as f64) * 100.0).clamp(0.0, 100.0) as f32
}

/// Whether both Smooth's CPU % and system RAM % are within the strict <= 5% target budget.
pub fn within_budget(cpu_pct: f32, ram_pct: f32) -> bool {
    cpu_pct <= MAX_CPU_PERCENT_TARGET && ram_pct <= MAX_RAM_PERCENT_TARGET
}

/// Computes estimated RAM savings compared to the Windows 11 native shell baseline.
pub fn saved_vs_windows_mb(current_bytes: u64) -> f32 {
    let current_mb = current_bytes as f32 / (1024.0 * 1024.0);
    (WINDOWS_SHELL_BASELINE_MB - current_mb).max(0.0)
}

/// Computes percentage reduction compared to the Windows 11 native shell baseline.
pub fn saved_percent(current_bytes: u64) -> u32 {
    let current_mb = current_bytes as f32 / (1024.0 * 1024.0);
    if current_mb >= WINDOWS_SHELL_BASELINE_MB {
        return 0;
    }
    (((WINDOWS_SHELL_BASELINE_MB - current_mb) / WINDOWS_SHELL_BASELINE_MB) * 100.0).round() as u32
}

/// Whether background stat polling should pause based on idle duration.
pub const fn should_pause_stats(pause_when_idle: bool, idle_secs: u32, panel_open: bool) -> bool {
    pause_when_idle && !panel_open && idle_secs >= IDLE_PAUSE_SECS
}

/// Whether periodic idle memory compaction should run now.
pub const fn should_periodic_trim(low_ram: bool, panel_open: bool, elapsed_secs: u64, interval_secs: u32) -> bool {
    low_ram && !panel_open && elapsed_secs >= interval_secs as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budgets_scale_with_low_ram_and_eco_cpu_mode() {
        assert!(icon_cap(true) < icon_cap(false));
        assert!(trim_delay_ms(true) < trim_delay_ms(false));
        assert!(loader_threads(true, true) < loader_threads(false, false));
        assert!(!icon_oversample(true, true, false));
        assert!(icon_oversample(true, false, false));
        assert!(!allow_live_wave(true, false, false));
        assert!(allow_live_wave(false, false, false));
        assert_eq!(freshen_ms(true, true), 0);
        assert!(stats_interval_ms(true, true, false, true) >= 3_500);
        assert!(look_interval_ms(true, false) >= 4_000);
    }

    #[test]
    fn transient_images_are_evicted_when_panels_close() {
        assert!(is_transient_image("big:C:\\a.png", false, false, false));
        assert!(is_transient_image("preview:C:\\a.png", false, false, false));
        assert!(!is_transient_image("preview:C:\\a.png", true, false, false));
        assert!(is_transient_image("face:C:\\u.png", false, false, false));
        assert!(!is_transient_image("face:C:\\u.png", false, true, false));
        assert!(is_transient_image("wall:C:\\w.jpg", false, false, false));
        assert!(!is_transient_image("wall:C:\\w.jpg", false, false, true));
        assert!(!is_transient_image("tray:123", false, false, false));
        assert!(!is_transient_image("C:\\App\\app.exe", false, false, false));
    }

    #[test]
    fn formats_mb_cpu_and_checks_5_percent_budget() {
        assert_eq!(format_mb(15 * 1024 * 1024), "15.0 MB");
        assert_eq!(format_mb(5 * 1024 * 1024 + 512 * 1024), "5.50 MB");
        assert_eq!(format_cpu(0.42), "0.4%");
        assert_eq!(format_cpu(12.3), "12%");
        let pct = ram_percent(24 * 1024 * 1024, 16 * 1024 * 1024 * 1024);
        assert!(pct < 0.2);
        assert!(within_budget(0.6, pct));
        assert!(!within_budget(6.5, pct));
        assert!(saved_vs_windows_mb(20 * 1024 * 1024) > 290.0);
        assert!(saved_percent(16 * 1024 * 1024) >= 94);
        assert_eq!(saved_percent(400 * 1024 * 1024), 0);
    }

    #[test]
    fn idle_and_trim_policies_behave_safely() {
        assert!(should_pause_stats(true, 180, false));
        assert!(!should_pause_stats(true, 180, true));
        assert!(!should_pause_stats(false, 600, false));
        assert!(!should_pause_stats(true, 30, false));
        assert!(should_periodic_trim(true, false, 60, 60));
        assert!(!should_periodic_trim(true, true, 120, 60));
        assert!(!should_periodic_trim(false, false, 300, 60));
    }
}
