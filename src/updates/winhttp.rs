//! Synchronous WinHTTP runs only on the short-lived update worker.
use super::MAX_BODY;
use std::{
    ffi::c_void,
    ptr,
    time::{Duration, Instant},
};
use windows::{
    core::{w, PCWSTR},
    Win32::Networking::WinHttp::*,
};

struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Self, ()> {
        if raw.is_null() {
            Err(())
        } else {
            Ok(Self(raw))
        }
    }

    fn option(&self, option: u32, value: u32) -> Result<(), ()> {
        // All options used here take a DWORD copied during this call.
        unsafe { WinHttpSetOption(Some(self.0), option, Some(&value.to_ne_bytes())) }
            .map_err(|_| ())
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // Each non-null handle is owned by a single worker-local Handle.
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

pub(super) fn fetch() -> Result<Vec<u8>, ()> {
    let started = Instant::now();
    // Synchronous calls only. Handles drop in reverse order, fixed wide
    // strings have static lifetime and all output buffers stay valid.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("Mimi-Update"),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 2000, 3000, 2000, 3000).map_err(|_| ())?;
        // This timeout optimization is optional on implementations such as Wine.
        let _ = session.option(WINHTTP_OPTION_CONNECT_RETRIES, 1);
        let connection = Handle::new(WinHttpConnect(
            session.0,
            w!("api.github.com"),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            w!("/repos/Kikiyomi-Sakuraba/Mimi/releases?per_page=100"),
            PCWSTR::null(),
            PCWSTR::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        request.option(
            WINHTTP_OPTION_DISABLE_FEATURE,
            WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_REDIRECTS,
        )?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(|_| ())?;
        WinHttpReceiveResponse(request.0, ptr::null_mut()).map_err(|_| ())?;
        let mut status = 0u32;
        let mut size = size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(ptr::addr_of_mut!(status).cast()),
            &mut size,
            ptr::null_mut(),
        )
        .map_err(|_| ())?;
        if status != 200 {
            return Err(());
        }
        let mut bytes = Vec::new();
        let mut buf = [0u8; 16 * 1024];
        while started.elapsed() < Duration::from_secs(10) {
            let mut n = 0;
            WinHttpReadData(request.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n)
                .map_err(|_| ())?;
            if n == 0 {
                return Ok(bytes);
            }
            if bytes.len() + n as usize > MAX_BODY {
                return Err(());
            }
            bytes.extend_from_slice(&buf[..n as usize]);
        }
        Err(())
    }
}
