use axum::{
    extract::{ConnectInfo, Form, State, Query},
    response::{Html, IntoResponse, Redirect},
    http::StatusCode,
};
use axum_extra::extract::CookieJar;
use axum_extra::extract::cookie::Cookie;
use crate::AppState;
use crate::forum::{ForumDb, reqwest_async_http_client};
use crate::config::AuthGuard;
use oauth2::{
    basic::BasicClient, AuthUrl, ClientId, ClientSecret, CsrfToken,
    RedirectUrl, Scope, TokenResponse, TokenUrl, AuthorizationCode,
};
use reqwest::Client as ReqwestClient;
use serde::Deserialize;
use std::net::SocketAddr;
use std::sync::Arc;
use uuid::Uuid;
use chrono::{Utc, Duration};
use urlencoding::encode as urlencode;

pub const GUARD_COOKIE: &str = "guard_token";

#[derive(Deserialize)]
pub struct LoginQuery {
    pub next: Option<String>,
    pub host: Option<String>,
    pub error: Option<String>,
}

#[derive(Deserialize)]
pub struct CallbackQuery {
    pub code: String,
    pub state: Option<String>,
}

/// Find the first auth guard that matches both the hostname and request path.
/// A guard with an empty `sites` list applies to all domains.
pub fn find_guard<'a>(guards: &'a [AuthGuard], host: &str, path: &str) -> Option<&'a AuthGuard> {
    guards.iter().find(|g| {
        let site_match = g.sites.is_empty()
            || g.sites.iter().any(|s| s.eq_ignore_ascii_case(host));
        let path_match = g.paths.iter().any(|p| {
            let prefix = p.trim_end_matches('/');
            path == prefix || path.starts_with(&format!("{}/", prefix))
        });
        site_match && path_match
    })
}

/// Check whether an email address is permitted by a guard rule.
pub fn email_allowed(guard: &AuthGuard, email: &str) -> bool {
    let email_lc = email.to_ascii_lowercase();
    if guard.allowed_emails.iter().any(|e| e.to_ascii_lowercase() == email_lc) {
        return true;
    }
    if let Some(domain) = email_lc.split('@').nth(1) {
        if guard.allowed_domains.iter().any(|d| d.to_ascii_lowercase() == domain) {
            return true;
        }
    }
    false
}

#[derive(Clone)]
pub struct AccessRule {
    pub domain: String,
    pub path: String,
    pub email: Option<String>,
    pub email_domain: Option<String>,
    /// One of "writer" / "internal" / "external" / "tier", or None for a
    /// plain email/email_domain rule. Grants access to every account that
    /// currently carries the given tag ("writer" = the Writer role), rather
    /// than one email.
    pub tag_type: Option<String>,
    /// Only meaningful when `tag_type == Some("tier")`: the subscription
    /// tier name (e.g. "premium") the rule grants access to.
    pub tag_value: Option<String>,
}

pub async fn load_access_rules(db: &ForumDb) -> Vec<AccessRule> {
    let rows: Vec<(String, String, Option<String>, Option<String>, Option<String>, Option<String>)> =
        sqlx::query_as(
            "SELECT domain, path, email, email_domain, tag_type, tag_value FROM access_rules",
        )
        .fetch_all(&**db)
        .await
        .unwrap_or_default();
    rows.into_iter()
        .map(|(domain, path, email, email_domain, tag_type, tag_value)| AccessRule {
            domain,
            path,
            email,
            email_domain,
            tag_type,
            tag_value,
        })
        .collect()
}

pub fn has_db_rule(rules: &[AccessRule], host: &str, path: &str) -> bool {
    rules.iter().any(|rule| {
        let site_match = rule.domain.is_empty() || rule.domain.eq_ignore_ascii_case(host);
        let prefix = rule.path.trim_end_matches('/');
        let path_match = path == prefix || path.starts_with(&format!("{}/", prefix));
        site_match && path_match
    })
}

/// Whether `email`'s domain matches the site's own domain — the same check
/// that drives the Accounts-tab "Internal"/"External" badges.
pub fn is_internal_email(site_domain: &str, email: &str) -> bool {
    email.split('@').nth(1)
        .map(|d| d.eq_ignore_ascii_case(site_domain))
        .unwrap_or(false)
}

/// Whether `email` currently has an active, unexpired subscription at `tier`.
async fn email_matches_tier(db: &ForumDb, email: &str, tier: &str) -> bool {
    let row: Option<(String, String, Option<String>)> = sqlx::query_as(
        "SELECT tier, status, expires_at FROM account_subscriptions WHERE email = ?",
    )
    .bind(email)
    .fetch_optional(&**db)
    .await
    .unwrap_or(None);
    let Some((row_tier, status, expires_at)) = row else {
        return false;
    };
    if !row_tier.eq_ignore_ascii_case(tier) || status != "active" {
        return false;
    }
    let today = Utc::now().date_naive();
    let expired = expires_at.as_deref()
        .and_then(|e| chrono::NaiveDate::parse_from_str(e, "%Y-%m-%d").ok())
        .map(|e| e < today)
        .unwrap_or(false);
    !expired
}

pub async fn db_rule_allows(
    rules: &[AccessRule],
    host: &str,
    path: &str,
    email: &str,
    config: &crate::config::Config,
    db: &ForumDb,
) -> bool {
    let site_domain = config.domain.as_str();
    let email_lc = email.to_ascii_lowercase();
    let user_domain = email_lc.split('@').nth(1).unwrap_or("");
    for rule in rules {
        let site_match = rule.domain.is_empty() || rule.domain.eq_ignore_ascii_case(host);
        let prefix = rule.path.trim_end_matches('/');
        let path_match = path == prefix || path.starts_with(&format!("{}/", prefix));
        if !site_match || !path_match {
            continue;
        }
        if let Some(ref re) = rule.email {
            if re.to_ascii_lowercase() == email_lc {
                return true;
            }
        }
        if let Some(ref red) = rule.email_domain {
            if red.to_ascii_lowercase() == user_domain {
                return true;
            }
        }
        match rule.tag_type.as_deref() {
            Some("internal") => {
                if is_internal_email(site_domain, &email_lc) {
                    return true;
                }
            }
            Some("external") => {
                if !is_internal_email(site_domain, &email_lc) {
                    return true;
                }
            }
            Some("writer") => {
                if crate::roles::has_role(config, db, &email_lc, crate::roles::WRITER).await {
                    return true;
                }
            }
            Some("tier") => {
                if let Some(ref tv) = rule.tag_value {
                    if email_matches_tier(db, &email_lc, tv).await {
                        return true;
                    }
                }
            }
            _ => {}
        }
    }
    false
}

/// Extract a named cookie value from a raw `Cookie:` header string.
pub fn extract_cookie_value(header: &str, name: &str) -> Option<String> {
    for pair in header.split(';') {
        let pair = pair.trim();
        if let Some((k, v)) = pair.split_once('=') {
            if k.trim() == name {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

/// Look up a guard session token and return the associated email if valid and unexpired.
pub async fn validate_session(db: &ForumDb, token: &str) -> Option<String> {
    let row: Option<(String, String)> =
        sqlx::query_as("SELECT email, expires_at FROM guard_sessions WHERE token = ?")
            .bind(token)
            .fetch_optional(&**db)
            .await
            .ok()?;
    let (email, expires_str) = row?;
    let expires = chrono::DateTime::parse_from_rfc3339(&expires_str).ok()?;
    if expires < Utc::now() {
        let _ = sqlx::query("DELETE FROM guard_sessions WHERE token = ?")
            .bind(token)
            .execute(&**db)
            .await;
        return None;
    }
    Some(email)
}

/// Create a new guard session for an email; returns the session token.
pub async fn create_session(db: &ForumDb, email: &str) -> String {
    let token = Uuid::new_v4().to_string();
    let now = Utc::now();
    let expires = now + Duration::days(7);
    let _ = sqlx::query(
        "INSERT INTO guard_sessions (token, email, created_at, expires_at) VALUES (?, ?, ?, ?)",
    )
    .bind(&token)
    .bind(email)
    .bind(now.to_rfc3339())
    .bind(expires.to_rfc3339())
    .execute(&**db)
    .await;
    token
}

fn safe_next(raw: Option<String>) -> String {
    match raw {
        Some(s) if s.starts_with('/') && !s.starts_with("//") => s,
        _ => "/".to_string(),
    }
}

/// Encode host + path into a single OAuth state string.
fn encode_state(host: &str, path: &str) -> String {
    format!("{}|{}", host, path)
}

/// Decode the OAuth state string back into (host, path).
fn decode_state(state: &str) -> (&str, &str) {
    if let Some((h, p)) = state.split_once('|') {
        if p.starts_with('/') && !p.starts_with("//") {
            return (h, p);
        }
    }
    ("", "/")
}

// ─── Handlers ────────────────────────────────────────────────────────────────

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

/// A small self-contained page for the sign-in screens. `body` is trusted HTML.
fn auth_page(title: &str, body: &str) -> String {
    format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <meta name="robots" content="noindex">
  <title>{title}</title>
  <style>
    body {{ margin:0; min-height:100vh; display:flex; align-items:center; justify-content:center;
           background:#0b0e14; color:#e6edf6; font-family:system-ui,-apple-system,'Segoe UI',Roboto,sans-serif; }}
    .card {{ background:#161d2a; border:1px solid rgba(148,163,184,.2); border-radius:12px;
            padding:36px 32px; width:90%; max-width:380px; }}
    h1 {{ font-size:1.4rem; margin:0 0 6px; }}
    p {{ color:#a9b6c8; font-size:.9rem; line-height:1.55; margin:0 0 20px; }}
    label {{ display:block; font-size:.8rem; color:#a9b6c8; margin:14px 0 6px; }}
    input {{ width:100%; box-sizing:border-box; padding:10px 12px; border-radius:8px; font:inherit;
            border:1px solid rgba(148,163,184,.3); background:#0f131b; color:#e6edf6; }}
    input:focus {{ outline:2px solid #38bdf8; outline-offset:1px; }}
    .btn {{ display:flex; align-items:center; justify-content:center; gap:10px; width:100%; box-sizing:border-box;
           margin-top:20px; padding:11px 16px; border-radius:8px; border:0; font:inherit; font-weight:600;
           cursor:pointer; text-decoration:none; background:#38bdf8; color:#0b0e14; }}
    .btn-google {{ background:#fff; color:#3c4043; }}
    .or {{ text-align:center; color:#64748b; font-size:.8rem; margin:22px 0 0; }}
    .err {{ background:rgba(239,68,68,.12); border:1px solid rgba(239,68,68,.4); color:#fca5a5;
           border-radius:8px; padding:9px 12px; font-size:.85rem; margin:0 0 6px; }}
    .who {{ color:#38bdf8; font-size:.9rem; margin:0 0 10px; word-break:break-all; }}
    a {{ color:#38bdf8; }}
  </style>
</head>
<body>
  <main class="card">
{body}
  </main>
</body>
</html>"##
    )
}

const GOOGLE_ICON: &str = r##"<svg width="18" height="18" viewBox="0 0 18 18" aria-hidden="true"><path d="M17.64 9.2c0-.637-.057-1.251-.164-1.84H9v3.481h4.844c-.209 1.125-.843 2.078-1.796 2.717v2.258h2.908C16.658 13.652 17.64 11.345 17.64 9.2z" fill="#4285F4"/><path d="M9 18c2.43 0 4.467-.806 5.956-2.18l-2.908-2.259c-.806.54-1.837.86-3.048.86-2.344 0-4.328-1.584-5.036-3.711H.957v2.332A8.997 8.997 0 0 0 9 18z" fill="#34A853"/><path d="M3.964 10.71A5.41 5.41 0 0 1 3.682 9c0-.593.102-1.17.282-1.71V4.958H.957A8.996 8.996 0 0 0 0 9c0 1.452.348 2.827.957 4.042l3.007-2.332z" fill="#FBBC05"/><path d="M9 3.58c1.321 0 2.508.454 3.44 1.345l2.582-2.58C13.463.891 11.426 0 9 0A8.997 8.997 0 0 0 .957 4.958L3.964 6.29C4.672 4.163 6.656 3.58 9 3.58z" fill="#EA4335"/></svg>"##;

/// GET /auth/login?next=/protected/path&host=example.com: the sign-in page.
/// Always offers username/password (local accounts); adds "Continue with
/// Google" when Google sign-in is configured.
pub async fn guard_login(
    State(state): State<Arc<AppState>>,
    Query(q): Query<LoginQuery>,
) -> impl IntoResponse {
    let next = safe_next(q.next);
    let host = q.host.unwrap_or_default();
    let google = state.config.google_client_id.is_some()
        && state.config.google_client_secret.is_some()
        && state.config.guard_redirect_url.is_some();

    // A custom page from the filesystem replaces this one when Google is set
    // up. It gets {next} and {host}; to keep password sign-in, include a form
    // that POSTs username, password and next to /auth/local.
    if google {
        if let Some(ref path) = state.config.guard_login_page {
            if let Ok(template) = std::fs::read_to_string(path) {
                let body = template
                    .replace("{next}", &urlencode(&next))
                    .replace("{host}", &urlencode(&host));
                return Html(body);
            }
        }
    }

    let error = match q.error.as_deref() {
        Some("locked") => r#"<div class="err">Too many failed attempts. Try again in 15 minutes.</div>"#,
        Some(_) => r#"<div class="err">Wrong username or password.</div>"#,
        None => "",
    };
    let google_button = if google {
        format!(
            r#"<p class="or">or</p>
    <a class="btn btn-google" href="/auth/google?next={next}&amp;host={host}">{GOOGLE_ICON} Continue with Google</a>"#,
            next = urlencode(&next),
            host = urlencode(&host),
        )
    } else {
        String::new()
    };
    let body = format!(
        r#"    <h1>Sign in</h1>
    <p>This page needs you to be signed in.</p>
    {error}
    <form method="post" action="/auth/local">
      <input type="hidden" name="next" value="{next}">
      <label for="username">Username</label>
      <input id="username" name="username" autocomplete="username" required autofocus>
      <label for="password">Password</label>
      <input id="password" name="password" type="password" autocomplete="current-password" required>
      <button class="btn" type="submit">Sign in</button>
    </form>
    {google_button}"#,
        next = html_escape(&next),
    );
    Html(auth_page("Sign in", &body))
}

#[derive(Deserialize)]
pub struct LocalLoginForm {
    pub username: String,
    pub password: String,
    pub next: Option<String>,
}

/// POST /auth/local: sign in with a local account's username and password.
pub async fn guard_local_login(
    State(state): State<Arc<AppState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    jar: CookieJar,
    Form(form): Form<LocalLoginForm>,
) -> impl IntoResponse {
    let next = safe_next(form.next);
    let ip = addr.ip();
    if crate::local_accounts::locked_out(ip) {
        return Redirect::to(&format!("/auth/login?next={}&error=locked", urlencode(&next))).into_response();
    }
    let Some(identity) = crate::local_accounts::verify(&state.forum_db, ip, &form.username, &form.password).await else {
        return Redirect::to(&format!("/auth/login?next={}&error=1", urlencode(&next))).into_response();
    };
    let session_token = create_session(&state.forum_db, &identity).await;
    let mut builder = Cookie::build((GUARD_COOKIE, session_token))
        .path("/")
        .http_only(true)
        .same_site(axum_extra::extract::cookie::SameSite::Lax);
    if let Some(ref cd) = state.config.guard_cookie_domain {
        builder = builder.domain(cd.clone());
    }
    (jar.add(builder.build()), Redirect::to(&next)).into_response()
}

/// GET /auth/google?next=/protected/path&host=example.com — redirect to Google OAuth
pub async fn guard_google(
    State(state): State<Arc<AppState>>,
    Query(q): Query<LoginQuery>,
) -> impl IntoResponse {
    let next = safe_next(q.next);
    let host = q.host.unwrap_or_default();
    let config = &state.config;
    let (id, secret, redirect_url) = match (
        &config.google_client_id,
        &config.google_client_secret,
        &config.guard_redirect_url,
    ) {
        (Some(i), Some(s), Some(r)) => (i, s, r),
        _ => return (StatusCode::INTERNAL_SERVER_ERROR, "Auth not configured").into_response(),
    };
    let client = BasicClient::new(ClientId::new(id.clone()))
        .set_client_secret(ClientSecret::new(secret.clone()))
        .set_auth_uri(
            AuthUrl::new("https://accounts.google.com/o/oauth2/v2/auth".to_string()).unwrap(),
        )
        .set_token_uri(
            TokenUrl::new("https://oauth2.googleapis.com/token".to_string()).unwrap(),
        )
        .set_redirect_uri(RedirectUrl::new(redirect_url.clone()).unwrap());

    // Encode host + path into the OAuth state so the callback can reconstruct both.
    let (auth_url, _) = client
        .authorize_url(|| CsrfToken::new(encode_state(&host, &next)))
        .add_scope(Scope::new("email".to_string()))
        .add_scope(Scope::new("profile".to_string()))
        .add_extra_param("prompt", "select_account")
        .url();

    Redirect::to(auth_url.as_str()).into_response()
}

/// GET /auth/callback?code=...&state=... — Google OAuth callback
pub async fn guard_callback(
    State(state): State<Arc<AppState>>,
    jar: CookieJar,
    Query(q): Query<CallbackQuery>,
) -> impl IntoResponse {
    let raw_state = q.state.unwrap_or_default();
    let (cb_host, next) = decode_state(&raw_state);
    let cb_host = cb_host.to_string();
    let next = next.to_string();
    let config = &state.config;
    let (id, secret, redirect_url) = match (
        &config.google_client_id,
        &config.google_client_secret,
        &config.guard_redirect_url,
    ) {
        (Some(i), Some(s), Some(r)) => (i, s, r),
        _ => return (StatusCode::INTERNAL_SERVER_ERROR, "Auth not configured").into_response(),
    };
    let client = BasicClient::new(ClientId::new(id.clone()))
        .set_client_secret(ClientSecret::new(secret.clone()))
        .set_auth_uri(
            AuthUrl::new("https://accounts.google.com/o/oauth2/v2/auth".to_string()).unwrap(),
        )
        .set_token_uri(
            TokenUrl::new("https://oauth2.googleapis.com/token".to_string()).unwrap(),
        )
        .set_redirect_uri(RedirectUrl::new(redirect_url.clone()).unwrap());

    let token = match client
        .exchange_code(AuthorizationCode::new(q.code))
        .request_async(&reqwest_async_http_client)
        .await
    {
        Ok(t) => t,
        Err(_) => return (StatusCode::BAD_REQUEST, "Failed to exchange token").into_response(),
    };

    #[derive(Deserialize)]
    struct GoogleUser {
        email: String,
    }
    let resp = match ReqwestClient::new()
        .get("https://www.googleapis.com/oauth2/v2/userinfo")
        .bearer_auth(token.access_token().secret())
        .send()
        .await
    {
        Ok(r) => r,
        Err(_) => return (StatusCode::INTERNAL_SERVER_ERROR, "Failed to fetch user info").into_response(),
    };
    let user_info: GoogleUser = match resp.json::<GoogleUser>().await {
        Ok(u) => u,
        Err(_) => return (StatusCode::INTERNAL_SERVER_ERROR, "Failed to parse user info").into_response(),
    };

    // Check whether this email is permitted for the requested destination.
    if let Some(guard) = find_guard(&config.auth_guards, &cb_host, &next) {
        if !email_allowed(guard, &user_info.email) {
            let body = format!(
                r#"    <h1>Access denied</h1>
    <p class="who">{email}</p>
    <p>This account isn't allowed to open this page. Ask the site's administrator, or sign in with a different account.</p>
    <a class="btn" href="/auth/login?next={next_enc}">Try a different account</a>"#,
                email = html_escape(&user_info.email),
                next_enc = urlencode(&next),
            );
            return Html(auth_page("Access denied", &body)).into_response();
        }
    }

    let session_token = create_session(&state.forum_db, &user_info.email).await;
    let mut builder = Cookie::build((GUARD_COOKIE, session_token))
        .path("/")
        .http_only(true);
    // Scope the cookie to a shared parent domain when configured, so the session
    // is valid across sibling subdomains served by this same instance.
    if let Some(ref cd) = config.guard_cookie_domain {
        builder = builder.domain(cd.clone());
    }
    let cookie = builder.build();
    // Return the user to the host they started on (encoded in the OAuth state),
    // not the fixed callback host. `next` is a validated absolute path.
    let dest = if cb_host.is_empty() {
        next.clone()
    } else {
        format!("https://{}{}", cb_host, next)
    };
    (jar.add(cookie), Redirect::to(&dest)).into_response()
}

/// GET /auth/logout — clear the guard session cookie
pub async fn guard_logout(
    State(state): State<Arc<AppState>>,
    jar: CookieJar,
) -> impl IntoResponse {
    // Must match the path AND domain the cookie was set with, or the browser
    // won't treat this as the same cookie and the session won't clear.
    let mut builder = Cookie::build(GUARD_COOKIE).path("/");
    if let Some(ref cd) = state.config.guard_cookie_domain {
        builder = builder.domain(cd.clone());
    }
    let cookie = builder.build();
    (jar.remove(cookie), Redirect::to("/"))
}
