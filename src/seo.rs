//! Site-wide response hardening plus generated `/robots.txt` and `/sitemap.xml`.
//!
//! The security headers are added by a middleware on the outermost router, and
//! only when a handler hasn't already set the same header, so routes with
//! stricter needs (private media, lab sandboxes) keep their own values.
//!
//! robots.txt and sitemap.xml are built per request host from the route table in
//! config.toml. Mapping `/robots.txt` or `/sitemap.xml` in `[routes]` replaces
//! the generated one.

use axum::{
    extract::{Request, State},
    http::{HeaderName, HeaderValue, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use std::sync::Arc;

use crate::AppState;
use crate::auth_guard;
use crate::routes::request_hostname;

// ─── Security headers ────────────────────────────────────────────────────────

/// Deliberately permissive CSP: it does not restrict scripts or styles (pages
/// use inline scripts and third-party CSS), only the clickjacking, `<base>`
/// hijack and plugin vectors that nothing on the site relies on.
const CSP: &str = "base-uri 'self'; object-src 'none'; frame-ancestors 'self'";
const PERMISSIONS: &str =
    "camera=(self), microphone=(self), display-capture=(self), geolocation=(), usb=(), interest-cohort=()";
const HSTS: &str = "max-age=31536000";

pub async fn security_headers(State(hsts): State<bool>, req: Request, next: Next) -> Response {
    let mut resp = next.run(req).await;
    let h = resp.headers_mut();
    let mut set = |name: HeaderName, value: &'static str| {
        if !h.contains_key(&name) {
            h.insert(name, HeaderValue::from_static(value));
        }
    };
    set(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    set(header::X_FRAME_OPTIONS, "SAMEORIGIN");
    set(header::REFERRER_POLICY, "strict-origin-when-cross-origin");
    set(header::CONTENT_SECURITY_POLICY, CSP);
    set(HeaderName::from_static("permissions-policy"), PERMISSIONS);
    set(HeaderName::from_static("cross-origin-opener-policy"), "same-origin");
    if hsts {
        // Browsers ignore HSTS received over plain HTTP, so sending it from the
        // redirecting HTTP listener too is harmless.
        set(header::STRICT_TRANSPORT_SECURITY, HSTS);
    }
    resp
}

// ─── robots.txt / sitemap.xml ────────────────────────────────────────────────

/// Built-in endpoints that are never useful to crawl.
const ALWAYS_DISALLOW: &[&str] = &[
    "/auth/",
    "/admin/",
    "/blog/new",
    "/blog/edit/",
    "/blog/create",
    "/blog/update",
    "/blog/upload-image",
    "/interaction/",
    "/ws/",
    "/stripe/",
    "/live/",
    "/upload",
    "/thumbnail/",
];

/// Route modes that are login-gated or per-user and so never go in the sitemap.
const PRIVATE_MODES: &[&str] = &["private", "portal", "presentation"];

/// The `[routes]` table that serves `hostname`, and whether it is the default one.
fn site_routes<'a>(state: &'a AppState, hostname: &str) -> (bool, Option<&'a Vec<(String, Vec<String>)>>) {
    match state.config.sites.get(hostname) {
        Some(r) => (false, Some(r)),
        None => (true, state.config.sites.get("default")),
    }
}

/// Canonical origin for URLs in the sitemap: the configured `domain` for the
/// default site, otherwise the request host without a leading `www.`.
fn origin(state: &AppState, hostname: &str, is_default: bool) -> String {
    let scheme = if state.config.ssl_enabled { "https" } else { "http" };
    let host = if is_default && !state.config.domain.is_empty() {
        state.config.domain.as_str()
    } else {
        hostname.strip_prefix("www.").unwrap_or(hostname)
    };
    format!("{scheme}://{host}")
}

fn prefix_match(path: &str, prefix: &str) -> bool {
    let p = prefix.trim_end_matches('/');
    p.is_empty() || path == p || path.starts_with(&format!("{p}/"))
}

pub async fn robots_txt(State(state): State<Arc<AppState>>, req: Request) -> Response {
    let hostname = request_hostname(&req);
    let (is_default, _) = site_routes(&state, &hostname);
    let mut body = String::from("User-agent: *\n");
    for p in ALWAYS_DISALLOW {
        body.push_str(&format!("Disallow: {p}\n"));
    }
    for d in &state.config.admin_dashboards {
        body.push_str(&format!("Disallow: {}\n", d.path));
    }
    for p in &state.config.sitemap_exclude {
        body.push_str(&format!("Disallow: {p}\n"));
    }
    body.push_str(&format!("\nSitemap: {}/sitemap.xml\n", origin(&state, &hostname, is_default)));
    (
        [
            (header::CONTENT_TYPE, "text/plain; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        body,
    )
        .into_response()
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub async fn sitemap_xml(State(state): State<Arc<AppState>>, req: Request) -> Response {
    let hostname = request_hostname(&req);
    let (is_default, routes) = site_routes(&state, &hostname);
    let base = origin(&state, &hostname, is_default);
    let cfg = &state.config;

    let excluded = |path: &str| {
        path.contains('{')
            || path.contains('*')
            || path.ends_with(".txt")
            || path.ends_with(".xml")
            || ALWAYS_DISALLOW.iter().any(|p| prefix_match(path, p))
            || cfg.sitemap_exclude.iter().any(|p| prefix_match(path, p))
            || cfg.admin_dashboards.iter().any(|d| prefix_match(path, &d.path))
            || auth_guard::find_guard(&cfg.auth_guards, &hostname, path).is_some()
            || cfg.file_guards.iter().any(|g| g.paths.iter().any(|p| prefix_match(path, p)))
    };

    // (path, lastmod)
    let mut urls: Vec<(String, Option<String>)> = Vec::new();
    if let Some(routes) = routes {
        let mut paths: Vec<String> = routes
            .iter()
            .filter(|(path, settings)| {
                !settings.iter().skip(1).any(|s| PRIVATE_MODES.contains(&s.as_str())) && !excluded(path)
            })
            .map(|(path, settings)| {
                // A "static" directory mount redirects /x to /x/; list where it lands.
                let is_dir = matches!(settings.as_slice(), [_, m] if m == "static");
                if is_dir && !path.ends_with('/') { format!("{path}/") } else { path.clone() }
            })
            .collect();
        // Home first, then alphabetical, so the output is stable across restarts.
        paths.sort_by(|a, b| (a != "/", a).cmp(&(b != "/", b)));
        urls.extend(paths.into_iter().map(|p| (p, None)));
    }
    // Blog posts are shared by every host; list them only on the default site so
    // secondary domains don't duplicate them.
    if is_default {
        let posts = crate::blog::list_dir(crate::blog::POSTS_DIR).await;
        if !posts.is_empty() && !excluded("/blog") {
            urls.push(("/blog".to_string(), posts.iter().filter_map(|p| p.date.clone()).max()));
            for p in posts {
                urls.push((format!("/blog/{}", urlencoding::encode(&p.slug)), p.date));
            }
        }
    }

    let mut body = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for (path, lastmod) in urls {
        body.push_str(&format!("  <url><loc>{}</loc>", xml_escape(&format!("{base}{path}"))));
        // Front-matter dates are RFC 3339; the date part alone is valid W3C format.
        if let Some(d) = lastmod.as_deref().and_then(|d| d.get(..10)) {
            body.push_str(&format!("<lastmod>{}</lastmod>", xml_escape(d)));
        }
        body.push_str("</url>\n");
    }
    body.push_str("</urlset>\n");
    (
        [
            (header::CONTENT_TYPE, "application/xml; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        body,
    )
        .into_response()
}
