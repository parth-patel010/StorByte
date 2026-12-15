use crate::filesystem::FsShared;
use crate::metadata::{normalize_virtual_path, NodeRow};
use anyhow::{anyhow, Result};
use once_cell::sync::OnceCell;
use parking_lot::RwLock;
use rand::RngCore;
use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

/// Maximum single HTTP response chunk served per range request (2 MiB).
/// Keeping chunks bounded lets `<video>` start immediately and seek smoothly
/// without buffering an entire large video in RAM or on disk.
const MAX_STREAM_CHUNK_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Clone, Debug, serde::Serialize)]
pub struct PreviewStreamTarget {
    pub url: String,
    pub name: String,
    pub mime_type: String,
    pub size: u64,
    pub account_id: String,
    pub virtual_path: String,
    pub on_disk_bytes: u64,
}

#[derive(Clone)]
struct RegisteredStream {
    node: NodeRow,
    mime_type: String,
}

struct StreamRegistry {
    port: u16,
    fs: Arc<FsShared>,
    entries: RwLock<HashMap<String, RegisteredStream>>,
}

static REGISTRY: OnceCell<Arc<StreamRegistry>> = OnceCell::new();

fn random_token() -> String {
    let mut bytes = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

pub fn infer_preview_mime(name: &str, db_mime: Option<&str>) -> String {
    if let Some(m) = db_mime {
        let trimmed = m.trim();
        if !trimmed.is_empty() && trimmed != "application/octet-stream" {
            return trimmed.to_string();
        }
    }
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".pdf") {
        "application/pdf".into()
    } else if lower.ends_with(".mp4") || lower.ends_with(".m4v") {
        "video/mp4".into()
    } else if lower.ends_with(".webm") {
        "video/webm".into()
    } else if lower.ends_with(".mov") {
        "video/quicktime".into()
    } else if lower.ends_with(".mkv") {
        "video/x-matroska".into()
    } else if lower.ends_with(".ogv") || lower.ends_with(".ogg") {
        "video/ogg".into()
    } else if lower.ends_with(".avi") {
        "video/x-msvideo".into()
    } else {
        "application/octet-stream".into()
    }
}

/// Parses an HTTP `Range` header of the form `bytes=start-end`, `bytes=start-`, or `bytes=-suffix`.
/// Returns `Ok(Some((start, inclusive_end)))` when valid, `Ok(None)` if absent, or `Err` if unsatisfiable.
pub fn parse_byte_range(header_val: &str, total_size: u64) -> std::result::Result<Option<(u64, u64)>, ()> {
    let trimmed = header_val.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let spec = trimmed.strip_prefix("bytes=").ok_or(())?.trim();
    // Multi-range requests are not needed by browsers for media streaming; use first range.
    let first = spec.split(',').next().ok_or(())?.trim();
    let (start_str, end_str) = first.split_once('-').ok_or(())?;

    if total_size == 0 {
        return Err(());
    }

    if start_str.is_empty() {
        // Suffix byte range: bytes=-500
        let suffix_len: u64 = end_str.trim().parse().map_err(|_| ())?;
        if suffix_len == 0 {
            return Err(());
        }
        let start = total_size.saturating_sub(suffix_len);
        Ok(Some((start, total_size - 1)))
    } else {
        let start: u64 = start_str.trim().parse().map_err(|_| ())?;
        if start >= total_size {
            return Err(());
        }
        let end = if end_str.trim().is_empty() {
            total_size - 1
        } else {
            let parsed_end: u64 = end_str.trim().parse().map_err(|_| ())?;
            if parsed_end < start {
                return Err(());
            }
            parsed_end.min(total_size - 1)
        };
        Ok(Some((start, end)))
    }
}

fn ensure_server(fs: Arc<FsShared>) -> Result<Arc<StreamRegistry>> {
    if let Some(reg) = REGISTRY.get() {
        return Ok(reg.clone());
    }

    let server = Server::http("127.0.0.1:0")
        .map_err(|e| anyhow!("failed to bind loopback preview stream server: {e}"))?;
    let port = server
        .server_addr()
        .to_ip()
        .map(|addr| addr.port())
        .ok_or_else(|| anyhow!("preview stream server missing local port"))?;

    let reg = Arc::new(StreamRegistry {
        port,
        fs,
        entries: RwLock::new(HashMap::new()),
    });

    if REGISTRY.set(reg.clone()).is_err() {
        return Ok(REGISTRY.get().expect("registry initialized").clone());
    }

    let reg_thread = reg.clone();
    std::thread::Builder::new()
        .name("storbyte-preview-stream".into())
        .spawn(move || {
            for request in server.incoming_requests() {
                let reg_req = reg_thread.clone();
                std::thread::spawn(move || {
                    handle_http_request(&reg_req, request);
                });
            }
        })
        .map_err(|e| anyhow!("failed to spawn preview stream worker: {e}"))?;

    Ok(reg)
}

fn add_common_headers(resp: &mut Response<Cursor<Vec<u8>>>, mime_type: &str) {
    if let Ok(h) = Header::from_bytes("Content-Type", mime_type) {
        resp.add_header(h);
    }
    if let Ok(h) = Header::from_bytes("Accept-Ranges", "bytes") {
        resp.add_header(h);
    }
    if let Ok(h) = Header::from_bytes("Cache-Control", "no-store") {
        resp.add_header(h);
    }
    if let Ok(h) = Header::from_bytes("Access-Control-Allow-Origin", "*") {
        resp.add_header(h);
    }
}

fn handle_http_request(reg: &StreamRegistry, request: Request) {
    if *request.method() == Method::Options {
        let mut resp = Response::from_data(Vec::new()).with_status_code(StatusCode(204));
        if let Ok(h) = Header::from_bytes("Access-Control-Allow-Origin", "*") {
            resp.add_header(h);
        }
        if let Ok(h) = Header::from_bytes("Access-Control-Allow-Methods", "GET, HEAD, OPTIONS") {
            resp.add_header(h);
        }
        if let Ok(h) = Header::from_bytes("Access-Control-Allow-Headers", "Range") {
            resp.add_header(h);
        }
        let _ = request.respond(resp);
        return;
    }

    if *request.method() != Method::Get && *request.method() != Method::Head {
        let _ = request.respond(Response::from_data(Vec::new()).with_status_code(StatusCode(405)));
        return;
    }

    let path_only = request.url().split('?').next().unwrap_or("");
    let token = match path_only.strip_prefix("/stream/") {
        Some(t) if !t.is_empty() => t,
        _ => {
            let _ = request.respond(Response::from_data(Vec::new()).with_status_code(StatusCode(404)));
            return;
        }
    };

    let entry = match reg.entries.read().get(token).cloned() {
        Some(e) => e,
        None => {
            let _ = request.respond(Response::from_data(Vec::new()).with_status_code(StatusCode(404)));
            return;
        }
    };

    let total_size = entry.node.size.max(0) as u64;
    let range_header = request
        .headers()
        .iter()
        .find(|h| h.field.equiv("Range"))
        .map(|h| h.value.as_str().to_string());

    if *request.method() == Method::Head {
        let mut resp = Response::from_data(Vec::new()).with_status_code(StatusCode(200));
        add_common_headers(&mut resp, &entry.mime_type);
        if let Ok(h) = Header::from_bytes("Content-Length", total_size.to_string()) {
            resp.add_header(h);
        }
        let _ = request.respond(resp);
        return;
    }

    let (start, end, is_partial) = match range_header.as_deref() {
        Some(raw) => match parse_byte_range(raw, total_size) {
            Ok(Some((s, e))) => {
                // Bound each streamed response chunk so playback begins immediately.
                let bounded_end = e.min(s.saturating_add(MAX_STREAM_CHUNK_BYTES - 1));
                (s, bounded_end, true)
            }
            Ok(None) => {
                if total_size == 0 {
                    (0, 0, false)
                } else {
                    (0, (total_size - 1).min(MAX_STREAM_CHUNK_BYTES - 1), false)
                }
            }
            Err(()) => {
                let mut resp = Response::from_data(Vec::new()).with_status_code(StatusCode(416));
                if let Ok(h) = Header::from_bytes("Content-Range", format!("bytes */{total_size}")) {
                    resp.add_header(h);
                }
                let _ = request.respond(resp);
                return;
            }
        },
        None => {
            if total_size == 0 {
                (0, 0, false)
            } else {
                // Even without a Range header, serve initial window or full file if small.
                (0, total_size - 1, false)
            }
        }
    };

    if total_size == 0 {
        let mut resp = Response::from_data(Vec::new()).with_status_code(StatusCode(200));
        add_common_headers(&mut resp, &entry.mime_type);
        let _ = request.respond(resp);
        return;
    }

    let len = end - start + 1;
    let bytes = match reg.fs.read_file_range(&entry.node, start, len) {
        Ok(b) => b,
        Err(e) => {
            tracing::warn!(error = %e, path = %entry.node.virtual_path, "preview stream range read failed");
            let _ = request.respond(Response::from_data(Vec::new()).with_status_code(StatusCode(502)));
            return;
        }
    };

    if bytes.is_empty() {
        let _ = request.respond(Response::from_data(Vec::new()).with_status_code(StatusCode(502)));
        return;
    }

    let actual_end = start + (bytes.len() as u64) - 1;
    let status = if is_partial {
        StatusCode(206)
    } else {
        StatusCode(200)
    };
    let mut resp = Response::from_data(bytes).with_status_code(status);
    add_common_headers(&mut resp, &entry.mime_type);
    if is_partial {
        if let Ok(h) = Header::from_bytes(
            "Content-Range",
            format!("bytes {start}-{actual_end}/{total_size}"),
        ) {
            resp.add_header(h);
        }
    }
    let _ = request.respond(resp);
}

pub fn register_stream_node(fs: Arc<FsShared>, node: NodeRow) -> Result<PreviewStreamTarget> {
    if node.is_directory {
        return Err(anyhow!("Cannot stream a folder"));
    }
    let reg = ensure_server(fs.clone())?;
    let mime_type = infer_preview_mime(&node.name, node.mime_type.as_deref());
    let size = node.size.max(0) as u64;
    let virtual_path = normalize_virtual_path(&node.virtual_path);
    let token = random_token();

    {
        let mut map = reg.entries.write();
        // Keep registry bounded to the most recent preview sessions.
        if map.len() > 32 {
            map.clear();
        }
        map.insert(
            token.clone(),
            RegisteredStream {
                node: node.clone(),
                mime_type: mime_type.clone(),
            },
        );
    }

    // Warm the first block asynchronously so playback/PDF render starts instantaneously.
    fs.prefetch_for_open(&node);

    Ok(PreviewStreamTarget {
        url: format!("http://127.0.0.1:{}/stream/{}", reg.port, token),
        name: node.name,
        mime_type,
        size,
        account_id: node.account_id,
        virtual_path,
        on_disk_bytes: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_byte_ranges() {
        assert_eq!(parse_byte_range("bytes=0-1023", 10_000), Ok(Some((0, 1023))));
        assert_eq!(parse_byte_range("bytes=500-", 10_000), Ok(Some((500, 9999))));
        assert_eq!(parse_byte_range("bytes=-250", 10_000), Ok(Some((9750, 9999))));
        // Clamps end to total_size - 1
        assert_eq!(parse_byte_range("bytes=9000-50000", 10_000), Ok(Some((9000, 9999))));
    }

    #[test]
    fn rejects_invalid_or_out_of_bounds_ranges() {
        assert_eq!(parse_byte_range("bytes=10000-10010", 10_000), Err(()));
        assert_eq!(parse_byte_range("bytes=500-400", 10_000), Err(()));
        assert_eq!(parse_byte_range("items=0-5", 10_000), Err(()));
        assert_eq!(parse_byte_range("bytes=0-1", 0), Err(()));
    }

    #[test]
    fn infers_pdf_and_video_mimes() {
        assert_eq!(infer_preview_mime("report.PDF", None), "application/pdf");
        assert_eq!(infer_preview_mime("clip.mp4", Some("application/octet-stream")), "video/mp4");
        assert_eq!(infer_preview_mime("movie.webm", Some("video/webm")), "video/webm");
    }
}