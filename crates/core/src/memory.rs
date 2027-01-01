//! Memory budget, cache eviction policies, and formatting helpers for ultra-low RAM operation.

/// Typical combined private RAM of Windows 11's native shell components
/// (explorer.exe + StartMenuExperienceHost + SearchHost + ShellExperienceHost + Widgets).
pub const WINDOWS_SHELL_BASELINE_MB: f32 = 320.0;

/// Icon cache caps. Lower caps drastically cut resident bitmap memory in long sessions.
pub const MAX_ICONS_LOW_RAM: usize = 96;
pub const MAX_ICONS_NORMAL: usize = 256;

/// Delay (ms) after closing a panel before releasing temporary surfaces and caches.
pub const TRIM_DELAY_LOW_RAM_MS: u64 = 2_000;
pub const TRIM_DELAY_NORMAL_MS: u64 = 5_000;

/// Minimum user idle seconds before background stat polling slows down or pauses.
pub const IDLE_PAUSE_SECS: u32 = 120;

/// Returns the icon cache limit for the current memory profile.
pub const fn icon_cap(low_ram: bool) -> usize {
    if low_ram {
        MAX_ICONS_LOW_RAM
    } else {
        MAX_ICONS_NORMAL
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
    fn budgets_scale_with_low_ram_mode() {
        assert!(icon_cap(true) < icon_cap(false));
        assert!(trim_delay_ms(true) < trim_delay_ms(false));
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
    fn formats_mb_and_computes_windows_savings() {
        assert_eq!(format_mb(15 * 1024 * 1024), "15.0 MB");
        assert_eq!(format_mb(5 * 1024 * 1024 + 512 * 1024), "5.50 MB");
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
