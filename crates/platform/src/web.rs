//! Offline-only stub: all outbound HTTP/HTTPS networking has been removed from this private build.
//! Smooth never connects to external servers, never checks for updates, and never transmits data.
use windows::core::*;
use windows::Win32::Foundation::E_ACCESSDENIED;

const OFFLINE_MSG: &str = "Offline build: external network access is disabled";

pub fn get(url: &str) -> Result<String> {
    get_up_to(url, 0)
}

pub fn get_up_to(url: &str, limit: usize) -> Result<String> {
    fetch(url, limit, |_| {}).map(|b| String::from_utf8_lossy(&b).into_owned())
}

pub fn missing(_e: &Error) -> bool {
    false
}

/// Always fails: no network client or WinHTTP dependency is compiled into this binary.
pub fn fetch(_url: &str, _limit: usize, _so_far: impl FnMut(usize)) -> Result<Vec<u8>> {
    Err(Error::new(E_ACCESSDENIED, OFFLINE_MSG))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_network_requests_are_blocked() {
        assert!(get("https://example.com").is_err());
        assert!(fetch("https://api.github.com/repos/fursonek/smooth/releases/latest", 1024, |_| {}).is_err());
        assert!(!missing(&get("https://example.com").unwrap_err()));
    }
}
