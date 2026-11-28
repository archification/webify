//! Cap open-ended Range requests from <video>/<audio> elements.
//!
//! Browsers fetch media with `Range: bytes=N-`, and served as-is that streams
//! the rest of the file. Over HTTP/2 everything shares one connection, so a
//! video can queue megabytes ahead of the page's fonts and scripts and stall
//! the page for seconds on a slower link. Answering with a bounded chunk
//! instead (a normal 206 whose Content-Range shows the real total) lets other
//! requests through between chunks; the player just asks for the next range.
//!
//! Only requests the browser marks as media loads (`Sec-Fetch-Dest: video` or
//! `audio`) are touched, so download managers resuming a file still get the
//! whole remainder.

use axum::extract::Request;
use axum::http::{header, HeaderValue};
use axum::middleware::Next;
use axum::response::Response;

/// Largest slice handed out per media request.
const CHUNK: u64 = 2 * 1024 * 1024;

pub async fn cap_media_ranges(mut req: Request, next: Next) -> Response {
    let is_media = matches!(
        req.headers().get("sec-fetch-dest").and_then(|v| v.to_str().ok()),
        Some("video" | "audio")
    );
    if is_media {
        let capped = req
            .headers()
            .get(header::RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(cap);
        if let Some(v) = capped.and_then(|c| HeaderValue::from_str(&c).ok()) {
            req.headers_mut().insert(header::RANGE, v);
        }
    }
    next.run(req).await
}

/// `bytes=N-` -> `bytes=N-(N+CHUNK-1)`. Anything else (closed ranges, suffix
/// ranges, multiple ranges) is left alone. An end past the file is clamped by
/// ServeFile/ServeDir, so small files are unaffected.
fn cap(range: &str) -> Option<String> {
    let start = range.strip_prefix("bytes=")?.strip_suffix('-')?;
    if start.is_empty() || !start.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let start: u64 = start.parse().ok()?;
    Some(format!("bytes={}-{}", start, start.saturating_add(CHUNK - 1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps_open_ended_ranges() {
        assert_eq!(cap("bytes=0-").as_deref(), Some("bytes=0-2097151"));
        assert_eq!(cap("bytes=5000000-").as_deref(), Some("bytes=5000000-7097151"));
    }

    #[test]
    fn leaves_other_ranges_alone() {
        for r in ["bytes=0-100", "bytes=-500", "bytes=0-,200-", "bytes= 0-", "bytes=+5-", "bytes=-", "items=0-"] {
            assert_eq!(cap(r), None, "{r}");
        }
    }
}
