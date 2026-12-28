//! Minimal HTTPS GET over WinHTTP, limited to GitHub hosts.

use std::ffi::c_void;

use windows::core::{w, PCWSTR};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption,
    WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_DISABLE_COOKIES,
    WINHTTP_DISABLE_REDIRECTS, WINHTTP_FLAG_SECURE, WINHTTP_OPTION_DISABLE_FEATURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::System::LibraryLoader::{LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

use super::{UpdateError, CURRENT_VERSION};
use crate::platform::to_wide_null;

const MAX_REDIRECTS: usize = 4;

/// Splits an `https://host/path` URL and accepts it only for GitHub hosts.
fn split_allowed_url(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("https://")?;
    if !rest.bytes().all(|b| b.is_ascii_graphic() && b != b'\\') {
        return None;
    }
    let slash = rest.find('/')?;
    let (host, path) = rest.split_at(slash);
    // Exact host text: a port, user info or other suffix does not match.
    let allowed = matches!(host, "github.com" | "api.github.com")
        || host
            .strip_suffix(".githubusercontent.com")
            .is_some_and(|sub| {
                !sub.is_empty() && sub.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            });
    allowed.then_some((host, path))
}

struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Self, UpdateError> {
        if raw.is_null() {
            Err(UpdateError::Network)
        } else {
            Ok(Self(raw))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

enum Response {
    Body(Vec<u8>),
    Redirect(String),
    NotFound,
}

/// Downloads `url`. `Ok(None)` stands for HTTP 404; bodies over `limit` bytes are an error.
pub fn get(url: &str, limit: usize) -> Result<Option<Vec<u8>>, UpdateError> {
    // winhttp.dll is delay-loaded so it costs nothing at startup. Loading it here from System32
    // first keeps a planted copy next to the exe from being picked up.
    unsafe { LoadLibraryExW(w!("winhttp.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }
        .map_err(|_| UpdateError::Network)?;

    let mut url = url.to_string();
    for _ in 0..=MAX_REDIRECTS {
        match request(&url, limit)? {
            Response::Body(body) => return Ok(Some(body)),
            Response::NotFound => return Ok(None),
            Response::Redirect(next) => url = next,
        }
    }
    Err(UpdateError::Network)
}

fn request(url: &str, limit: usize) -> Result<Response, UpdateError> {
    let (host, path) = split_allowed_url(url).ok_or(UpdateError::Network)?;
    let agent_w = to_wide_null(&format!("angru/{CURRENT_VERSION}"));
    let host_w = to_wide_null(host);
    let path_w = to_wide_null(path);
    let net = |_| UpdateError::Network;

    unsafe {
        let session = Handle::new(WinHttpOpen(
            PCWSTR(agent_w.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 20_000).map_err(net)?;
        let connection = Handle::new(WinHttpConnect(session.0, PCWSTR(host_w.as_ptr()), 443, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        // Redirects are followed by `get`, which checks every host. No cookies are kept.
        let disabled = (WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES).to_le_bytes();
        WinHttpSetOption(Some(request.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&disabled))
            .map_err(net)?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(net)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(net)?;

        match status_code(&request)? {
            200 => read_body(&request, limit).map(Response::Body),
            301 | 302 | 303 | 307 | 308 => location(&request).map(Response::Redirect),
            404 => Ok(Response::NotFound),
            _ => Err(UpdateError::Network),
        }
    }
}

unsafe fn status_code(request: &Handle) -> Result<u32, UpdateError> {
    let mut code = 0u32;
    let mut len = std::mem::size_of::<u32>() as u32;
    WinHttpQueryHeaders(
        request.0,
        WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
        PCWSTR::null(),
        Some(&mut code as *mut u32 as *mut c_void),
        &mut len,
        std::ptr::null_mut(),
    )
    .map_err(|_| UpdateError::Network)?;
    Ok(code)
}

unsafe fn location(request: &Handle) -> Result<String, UpdateError> {
    let mut buf = vec![0u16; 8192];
    let mut len = (buf.len() * 2) as u32;
    WinHttpQueryHeaders(
        request.0,
        WINHTTP_QUERY_LOCATION,
        PCWSTR::null(),
        Some(buf.as_mut_ptr() as *mut c_void),
        &mut len,
        std::ptr::null_mut(),
    )
    .map_err(|_| UpdateError::Network)?;
    String::from_utf16(&buf[..(len as usize / 2).min(buf.len())]).map_err(|_| UpdateError::Network)
}

unsafe fn read_body(request: &Handle, limit: usize) -> Result<Vec<u8>, UpdateError> {
    let mut body = Vec::new();
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        let mut read = 0u32;
        WinHttpReadData(
            request.0,
            chunk.as_mut_ptr() as *mut c_void,
            chunk.len() as u32,
            &mut read,
        )
        .map_err(|_| UpdateError::Network)?;
        if read == 0 {
            return Ok(body);
        }
        if body.len() + read as usize > limit {
            return Err(UpdateError::Network);
        }
        body.extend_from_slice(&chunk[..read as usize]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_github_urls_are_requested() {
        assert_eq!(
            split_allowed_url("https://api.github.com/repos/a/b?x=1"),
            Some(("api.github.com", "/repos/a/b?x=1"))
        );
        assert!(split_allowed_url("https://release-assets.githubusercontent.com/a").is_some());
        for bad in [
            "http://github.com/a",
            "https://github.com",
            "https://github.com:444/a",
            "https://github.com@evil.example/a",
            "https://evil.example/github.com/a",
            "https://github.com.evil.example/a",
            "https://evilgithubusercontent.com/a",
            "https://a.b.githubusercontent.com/a",
            "https://evil.example\\.githubusercontent.com/a",
            "https://github.com/a b",
            "/relative",
        ] {
            assert_eq!(split_allowed_url(bad), None, "{bad}");
        }
    }
}
