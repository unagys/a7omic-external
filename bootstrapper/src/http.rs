use std::ffi::c_void;
use std::io::Write;
use std::ptr;

use a7mc_client::protocol::Operation;
use uuid::Uuid;
use windows::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_NO_PROXY, WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_ADDREQ_FLAG_REPLACE,
    WINHTTP_FLAG_SECURE, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3,
    WINHTTP_OPTION_CONNECT_TIMEOUT, WINHTTP_OPTION_RECEIVE_TIMEOUT, WINHTTP_OPTION_REDIRECT_POLICY,
    WINHTTP_OPTION_REDIRECT_POLICY_NEVER, WINHTTP_OPTION_RESOLVE_TIMEOUT,
    WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_OPTION_SEND_TIMEOUT, WINHTTP_QUERY_CACHE_CONTROL,
    WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_CONTENT_RANGE, WINHTTP_QUERY_CONTENT_TYPE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_PRAGMA,
    WINHTTP_QUERY_STATUS_CODE, WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect,
    WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetOption,
};
use windows::core::{PCWSTR, w};

const __HOST: &str = "ext.luaegis.net";
const __CONTROL_TYPE: &str = "text/plain; charset=utf-8";
const __DOWNLOAD_TYPE: &str = "application/octet-stream";
const __MAX_CONTROL_WIRE: usize = 384 * 1024;

pub struct WireResponse {
    pub status: u16,
    pub wire: Vec<u8>,
}

pub struct HttpClient {
    _session: InternetHandle,
    connection: InternetHandle,
}

impl HttpClient {
    pub fn new() -> Result<Self, String> {
        let session = unsafe {
            InternetHandle::new(WinHttpOpen(
                w!("A7omicBootstrapper/1"),
                WINHTTP_ACCESS_TYPE_NO_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ))?
        };
        set_u32(
            &session,
            WINHTTP_OPTION_REDIRECT_POLICY,
            WINHTTP_OPTION_REDIRECT_POLICY_NEVER,
        )?;
        set_u32(
            &session,
            WINHTTP_OPTION_SECURE_PROTOCOLS,
            WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3,
        )?;
        set_u32(&session, WINHTTP_OPTION_RESOLVE_TIMEOUT, 5_000)?;
        set_u32(&session, WINHTTP_OPTION_CONNECT_TIMEOUT, 5_000)?;
        set_u32(&session, WINHTTP_OPTION_SEND_TIMEOUT, 10_000)?;
        set_u32(&session, WINHTTP_OPTION_RECEIVE_TIMEOUT, 30_000)?;
        let host = wide(__HOST);
        let connection = unsafe {
            InternetHandle::new(WinHttpConnect(session.0, PCWSTR(host.as_ptr()), 443, 0))?
        };
        Ok(Self {
            _session: session,
            connection,
        })
    }

    pub fn post_control(
        &self,
        operation: Operation,
        session_id: Option<Uuid>,
        body: &[u8],
        license: Option<&str>,
    ) -> Result<WireResponse, String> {
        if body.len() > __MAX_CONTROL_WIRE {
            return Err("A7MC control request is too large".to_string());
        }
        let request = self.request(operation, session_id, license, false)?;
        send(&request, body)?;
        let status = status(&request)?;
        require_no_redirect(&request)?;
        exact_header(&request, WINHTTP_QUERY_CONTENT_TYPE, __CONTROL_TYPE)?;
        exact_header(&request, WINHTTP_QUERY_CACHE_CONTROL, "no-store")?;
        exact_header(&request, WINHTTP_QUERY_PRAGMA, "no-cache")?;
        Ok(WireResponse {
            status,
            wire: read_limited(&request, __MAX_CONTROL_WIRE)?,
        })
    }

    pub fn post_download(
        &self,
        session_id: Uuid,
        body: &[u8],
        offset: u64,
        total_size: u64,
        output: &mut dyn Write,
        mut progress: impl FnMut(u64, u64),
    ) -> Result<u16, String> {
        let request = self.request(Operation::UpdateDownload, Some(session_id), None, true)?;
        send(&request, body)?;
        let status = status(&request)?;
        require_no_redirect(&request)?;
        if status != if offset == 0 { 200 } else { 206 } {
            exact_header(&request, WINHTTP_QUERY_CONTENT_TYPE, __CONTROL_TYPE)?;
            return Err("signed update download returned an error response".to_string());
        }
        exact_header(&request, WINHTTP_QUERY_CONTENT_TYPE, __DOWNLOAD_TYPE)?;
        let remaining = total_size
            .checked_sub(offset)
            .ok_or_else(|| "download offset is invalid".to_string())?;
        let content_length = header(&request, WINHTTP_QUERY_CONTENT_LENGTH)?
            .ok_or_else(|| "download Content-Length is missing".to_string())?
            .parse::<u64>()
            .map_err(|_| "download Content-Length is invalid".to_string())?;
        if content_length != remaining {
            return Err("download Content-Length does not match the signed size".to_string());
        }
        match (offset, header(&request, WINHTTP_QUERY_CONTENT_RANGE)?) {
            (0, None) => {}
            (0, Some(_)) => return Err("full download returned Content-Range".to_string()),
            (_, Some(value))
                if value
                    == format!(
                        "bytes {}-{}/{}",
                        offset,
                        total_size.saturating_sub(1),
                        total_size
                    ) => {}
            _ => return Err("download Content-Range is invalid".to_string()),
        }
        let mut received = offset;
        let mut buffer = [0u8; 64 * 1024];
        while received < total_size {
            let read = read_chunk(&request, &mut buffer)?;
            if read == 0 {
                break;
            }
            received = received
                .checked_add(read as u64)
                .filter(|received| *received <= total_size)
                .ok_or_else(|| "download exceeded the signed size".to_string())?;
            output
                .write_all(&buffer[..read])
                .map_err(|error| format!("download storage failed: {error}"))?;
            progress(received, total_size);
        }
        if received != total_size || read_chunk(&request, &mut [0u8; 1])? != 0 {
            return Err("download ended outside the signed size".to_string());
        }
        Ok(status)
    }

    fn request(
        &self,
        operation: Operation,
        session_id: Option<Uuid>,
        license: Option<&str>,
        download: bool,
    ) -> Result<InternetHandle, String> {
        validate_locator(operation, session_id, license)?;
        let path = wide(&operation.path(session_id)?);
        let request = unsafe {
            InternetHandle::new(WinHttpOpenRequest(
                self.connection.0,
                w!("POST"),
                PCWSTR(path.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                ptr::null(),
                WINHTTP_FLAG_SECURE,
            ))?
        };
        set_u32(
            &request,
            WINHTTP_OPTION_REDIRECT_POLICY,
            WINHTTP_OPTION_REDIRECT_POLICY_NEVER,
        )?;
        let headers = wide(&request_headers(operation, session_id, license, download));
        unsafe {
            WinHttpAddRequestHeaders(
                request.0,
                &headers[..headers.len() - 1],
                WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
            )
            .map_err(|error| format!("A7MC request headers failed: {error}"))?;
        }
        Ok(request)
    }
}

fn request_headers(
    operation: Operation,
    session_id: Option<Uuid>,
    license: Option<&str>,
    download: bool,
) -> String {
    let accept = if download { __DOWNLOAD_TYPE } else { "text/plain" };
    let mut headers = format!(
        "X-A7MC-Protocol: a7mc-desktop/1\r\nContent-Type: {__CONTROL_TYPE}\r\nAccept: {accept}\r\n"
    );
    if let Some(session_id) = session_id.filter(|_| operation != Operation::Start) {
        headers.push_str(&format!("X-A7MC-Session: {session_id}\r\n"));
    }
    if let Some(license) = license {
        headers.push_str(&format!("Authorization: A7MC1 {license}\r\n"));
    }
    headers
}

#[cfg(test)]
mod request_header_tests {
    use super::*;

    #[test]
    fn control_requests_accept_plain_text() {
        let headers = request_headers(Operation::Start, None, None, false);
        assert!(headers.contains("\r\nContent-Type: text/plain; charset=utf-8\r\n"));
        assert!(headers.contains("\r\nAccept: text/plain\r\n"));
        assert!(!headers.contains("application/json"));
    }
}

fn validate_locator(
    operation: Operation,
    session_id: Option<Uuid>,
    license: Option<&str>,
) -> Result<(), String> {
    match (operation, session_id) {
        (Operation::Init, None) | (Operation::Start, Some(_)) => {}
        (Operation::Refresh, Some(_))
        | (Operation::UpdateResolve, Some(_))
        | (Operation::UpdateTicket, Some(_))
        | (Operation::UpdateDownload, Some(_))
        | (Operation::UpdateTelemetry, Some(_)) => {}
        _ => return Err("A7MC request session locator is invalid".to_string()),
    }
    match (operation, license) {
        (Operation::Init, Some(value))
            if value.len() == 32 && value.bytes().all(|byte| byte.is_ascii_alphanumeric()) => {}
        (Operation::Init, _) => return Err("A7MC init license is invalid".to_string()),
        (_, None) => {}
        (_, Some(_)) => return Err("A7MC license header is init-only".to_string()),
    }
    Ok(())
}

fn send(request: &InternetHandle, body: &[u8]) -> Result<(), String> {
    let length = u32::try_from(body.len()).map_err(|_| "A7MC request is too large".to_string())?;
    unsafe {
        WinHttpSendRequest(
            request.0,
            None,
            Some(body.as_ptr().cast()),
            length,
            length,
            0,
        )
        .map_err(|error| format!("A7MC request send failed: {error}"))?;
        WinHttpReceiveResponse(request.0, ptr::null_mut())
            .map_err(|error| format!("A7MC response failed: {error}"))
    }
}

fn status(request: &InternetHandle) -> Result<u16, String> {
    let mut status = 0u32;
    let mut length = size_of::<u32>() as u32;
    let mut index = 0u32;
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status as *mut u32).cast()),
            &mut length,
            &mut index,
        )
        .map_err(|error| format!("A7MC status query failed: {error}"))?;
    }
    u16::try_from(status).map_err(|_| "A7MC status is invalid".to_string())
}

fn header(request: &InternetHandle, query: u32) -> Result<Option<String>, String> {
    let mut buffer = [0u16; 1024];
    let mut length = (buffer.len() * size_of::<u16>()) as u32;
    let mut index = 0u32;
    let result = unsafe {
        WinHttpQueryHeaders(
            request.0,
            query,
            PCWSTR::null(),
            Some(buffer.as_mut_ptr().cast()),
            &mut length,
            &mut index,
        )
    };
    match result {
        Ok(()) => {
            let units = length as usize / size_of::<u16>();
            let value = String::from_utf16(&buffer[..units])
                .map_err(|_| "A7MC response header is invalid".to_string())?;
            Ok(Some(value.trim_end_matches('\0').to_string()))
        }
        Err(error) if error.code().0 as u32 == 0x8007_2ee2 => {
            Err("A7MC response header timed out".to_string())
        }
        Err(_) => Ok(None),
    }
}

fn exact_header(request: &InternetHandle, query: u32, expected: &str) -> Result<(), String> {
    if header(request, query)?.as_deref() != Some(expected) {
        return Err("A7MC response security header is invalid".to_string());
    }
    Ok(())
}

fn require_no_redirect(request: &InternetHandle) -> Result<(), String> {
    if header(request, WINHTTP_QUERY_LOCATION)?.is_some() {
        return Err("A7MC response attempted a redirect".to_string());
    }
    Ok(())
}

fn read_limited(request: &InternetHandle, maximum: usize) -> Result<Vec<u8>, String> {
    let mut output = Vec::new();
    let mut buffer = [0u8; 32 * 1024];
    loop {
        let read = read_chunk(request, &mut buffer)?;
        if read == 0 {
            break;
        }
        if output.len().saturating_add(read) > maximum {
            return Err("A7MC response is too large".to_string());
        }
        output.extend_from_slice(&buffer[..read]);
    }
    Ok(output)
}

fn read_chunk(request: &InternetHandle, output: &mut [u8]) -> Result<usize, String> {
    let mut read = 0u32;
    unsafe {
        WinHttpReadData(
            request.0,
            output.as_mut_ptr().cast(),
            output.len() as u32,
            &mut read,
        )
        .map_err(|error| format!("A7MC response read failed: {error}"))?;
    }
    Ok(read as usize)
}

fn set_u32(handle: &InternetHandle, option: u32, value: u32) -> Result<(), String> {
    unsafe {
        WinHttpSetOption(
            Some(handle.0.cast_const()),
            option,
            Some(std::slice::from_raw_parts(
                (&value as *const u32).cast::<u8>(),
                size_of::<u32>(),
            )),
        )
        .map_err(|error| format!("WinHTTP option failed: {error}"))
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

struct InternetHandle(*mut c_void);

impl InternetHandle {
    fn new(value: *mut c_void) -> Result<Self, String> {
        if value.is_null() {
            return Err("WinHTTP handle creation failed".to_string());
        }
        Ok(Self(value))
    }
}

impl Drop for InternetHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}
