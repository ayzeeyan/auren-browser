//! Fetches a filter list over a checked connection, with Windows' own HTTP client: its certificates, its proxy.
//! It sends the address and the version that is here. No cookies, no accounts, nothing about browsing.

use std::ffi::c_void;

use auren_shield::Fetched;
use windows::Win32::Networking::WinHttp::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> std::result::Result<Self, String> {
        if raw.is_null() { Err(told(windows::core::Error::from_thread())) } else { Ok(Self(raw)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: a handle this owns, closed once.
        unsafe { WinHttpCloseHandle(self.0).ok() };
    }
}

fn told(error: windows::core::Error) -> String {
    // The numbers WinHTTP uses have no text in the system's own table.
    match error.code().0 as u32 & 0xffff {
        12002 => "The server took too long to answer.".to_owned(),
        12007 => "The server was not found. Check your connection.".to_owned(),
        12029 | 12030 => "The server could not be reached. Check your connection.".to_owned(),
        12157 | 12175 | 12037 | 12038 | 12044 | 12045 => "The server could not prove who it is.".to_owned(),
        code => format!("The list could not be fetched (error {code})."),
    }
}

pub fn fetch(url: &str, etag: Option<&str>, most: usize) -> std::result::Result<Fetched, String> {
    let (host, path) = url
        .strip_prefix("https://")
        .and_then(|rest| rest.split_once('/'))
        .ok_or("Lists are fetched from https addresses only.")?;
    // SAFETY: each handle is live while it is used, the strings and buffers outlive the calls that read them,
    // and every length given is that of its buffer.
    unsafe {
        let session = WinHttpOpen(w!("Auren"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0);
        let session = Handle::new(session)?;
        WinHttpSetTimeouts(session.0, 15_000, 15_000, 15_000, 30_000).map_err(told)?;
        let connection = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), 443, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            &HSTRING::from(format!("/{path}")),
            None,
            None,
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let set = |option, value: u32| WinHttpSetOption(Some(request.0), option, Some(&value.to_ne_bytes()));
        set(WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP).map_err(told)?;
        set(WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION).map_err(told)?;
        // Both kinds of compression. Without them the list is only larger.
        set(WINHTTP_OPTION_DECOMPRESSION, 3).ok();
        // What a server once sent goes back to it, but never as more than one header.
        let known = etag.filter(|tag| tag.len() < 200 && tag.bytes().all(|b| (0x20..0x7f).contains(&b)));
        let headers: Vec<u16> =
            known.map(|tag| format!("If-None-Match: {tag}")).unwrap_or_default().encode_utf16().collect();
        let headers = (!headers.is_empty()).then_some(headers.as_slice());
        WinHttpSendRequest(request.0, headers, None, 0, 0, 0).map_err(told)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(told)?;
        match status(&request).map_err(told)? {
            200 => {}
            304 => return Ok(Fetched::Same),
            other => return Err(format!("The server answered {other}.")),
        }
        let etag = tag(&request);
        let mut text = Vec::new();
        let mut part = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0;
            WinHttpReadData(request.0, part.as_mut_ptr().cast(), part.len() as u32, &mut read).map_err(told)?;
            if read == 0 {
                return Ok(Fetched::New { text, etag });
            }
            if text.len() + read as usize > most {
                return Err("The list is too large.".to_owned());
            }
            text.extend_from_slice(&part[..read as usize]);
        }
    }
}

fn status(request: &Handle) -> Result<u32> {
    let (mut status, mut size, mut index) = (0u32, 4u32, 0u32);
    let what = WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER;
    // SAFETY: a live request that has been answered, writing four bytes to a local of four.
    unsafe {
        WinHttpQueryHeaders(request.0, what, PCWSTR::null(), Some((&raw mut status).cast()), &mut size, &mut index)?;
    }
    Ok(status)
}

fn tag(request: &Handle) -> Option<String> {
    let mut text = [0u16; 256];
    let (mut size, mut index) = (size_of_val(&text) as u32, 0u32);
    // SAFETY: as above; the size is that of the buffer, in bytes.
    unsafe {
        let buffer = Some(text.as_mut_ptr().cast());
        WinHttpQueryHeaders(request.0, WINHTTP_QUERY_ETAG, PCWSTR::null(), buffer, &mut size, &mut index).ok()?;
    }
    String::from_utf16(&text[..size as usize / 2]).ok()
}
