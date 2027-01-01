//! Geolocation disabled in this private offline build.
use windows::core::*;
use windows::Win32::Foundation::E_ACCESSDENIED;

/// Always returns an error: Smooth never queries your physical location.
pub fn here() -> Result<(f64, f64)> {
    Err(Error::new(E_ACCESSDENIED, "Offline build: geolocation is disabled"))
}
