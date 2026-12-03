mod config;
mod constants;
mod generate;
mod help;
mod limits;
mod media;
mod out;
mod routes;
mod stream;
mod upload;
mod utils;
mod slideshow;
mod thumbnail;
mod forum;
mod interaction;
mod commands;
mod auth_guard;
mod admin;
mod blog;
mod acme;
mod file_gate;
mod portal;
mod npi;
mod payments;
mod presentation;
mod private_media;
mod roles;
mod metrics;
mod lab;
mod board;
mod range_cap;
mod seo;
mod local_accounts;

use crate::config::read_config;
use crate::generate::*;
use crate::help::print_help;
use crate::out::setup;
use crate::routes::app;
use crate::forum::{init_db, ForumDb};
use crate::interaction::Room;

use axum_server::tls_rustls::RustlsConfig;
use axum::{
    Router,
    extract::Request,
    middleware::Next,
    response::{IntoResponse, Redirect, Response},
    http::{header::HOST, StatusCode},
};
use tera::Tera;
use solarized::{
    BLUE, CYAN, GREEN, MAGENTA, ORANGE, RED, VIOLET, YELLOW,
    PrintMode::NewLine,
    clear,
    print_colored,
};
use std::env;
use std::sync::Arc;
use std::net::SocketAddr;
use webbrowser;
use rustls::crypto::ring;

async fn bind_with_backlog(addr: &str) -> std::io::Result<tokio::net::TcpListener> {
    let addr: std::net::SocketAddr = addr
        .parse()
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
    let socket = match addr {
        std::net::SocketAddr::V4(_) => tokio::net::TcpSocket::new_v4()?,
        std::net::SocketAddr::V6(_) => tokio::net::TcpSocket::new_v6()?,
    };
    socket.set_reuseaddr(true)?;
    socket.bind(addr)?;
    socket.listen(1024)
}

fn format_address(scope: &str, ip: &str, port: u16) -> String {
    let scope = scope.trim().to_lowercase();
    match scope.as_str() {
        "localhost" | "local" => format!("127.0.0.1:{}", &port),
        "lan" => format!("{}:{}", &ip, &port),
        "public" | "production" | "prod" => format!("[::]:{}", &port),
        _ => format!("127.0.0.1:{}", &port),
    }
}

const ACME_CHALLENGE_PREFIX: &str = "/.well-known/acme-challenge/";

/// Wrap the app for the plain-HTTP listener according to `http_mode`. The ACME
/// challenge path is always passed through so cert issuance/renewal never breaks.
/// Unknown hosts are refused outermost, before any redirect to HTTPS.
fn make_http_app(mode: &str, allowed_hosts: Vec<String>, app: Router) -> Router {
    let app = match mode {
        "redirect" => app.layer(axum::middleware::from_fn(redirect_to_https)),
        "https_only" => app.layer(axum::middleware::from_fn(refuse_non_challenge)),
        _ => app, // "serve" (default): serve the full app over HTTP
    };
    let allowed_hosts = Arc::new(allowed_hosts);
    app.layer(axum::middleware::from_fn(move |req: Request, next: Next| {
        let allowed_hosts = allowed_hosts.clone();
        async move {
            let hostname = crate::routes::request_hostname(&req);
            if !crate::routes::host_allowed(&allowed_hosts, &hostname) {
                return (StatusCode::MISDIRECTED_REQUEST, "Unknown host").into_response();
            }
            next.run(req).await
        }
    }))
}

async fn redirect_to_https(req: Request, next: Next) -> Response {
    if req.uri().path().starts_with(ACME_CHALLENGE_PREFIX) {
        return next.run(req).await;
    }
    let host = req
        .headers()
        .get(HOST)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.split(':').next())
        .unwrap_or("")
        .to_string();
    let path_and_query = req.uri().path_and_query().map(|pq| pq.as_str()).unwrap_or("/");
    Redirect::permanent(&format!("https://{host}{path_and_query}")).into_response()
}

async fn refuse_non_challenge(req: Request, next: Next) -> Response {
    if req.uri().path().starts_with(ACME_CHALLENGE_PREFIX) {
        return next.run(req).await;
    }
    (StatusCode::NOT_FOUND, "HTTPS only").into_response()
}

pub struct AppState {
    pub config: Arc<crate::config::Config>,
    pub forum_config: Arc<crate::forum::ForumConfig>,
    pub forum_db: crate::forum::ForumDb,
    pub access_rules: Arc<tokio::sync::RwLock<Vec<crate::auth_guard::AccessRule>>>,
    pub db_file_guards: Arc<tokio::sync::RwLock<Vec<crate::file_gate::DbFileGuard>>>,
    pub tera: Tera,
    pub interaction: crate::interaction::InteractionState,
    pub stream: crate::stream::StreamState,
    pub acme_challenges: crate::acme::ChallengeStore,
}

#[tokio::main]
async fn main() {
    // console_subscriber::init();
    let _ = ring::default_provider().install_default();
    clear();
    let args: Vec<String> = env::args().collect();
    if args.contains(&"-h".to_string()) || args.contains(&"--help".to_string()) {
        print_help(args[0].clone());
        return;
    };
    print_colored(
        &["R", "a", "i", "n", "b", "o", "w", "s"],
        &[VIOLET, BLUE, CYAN, GREEN, YELLOW, ORANGE, RED, MAGENTA],
        NewLine,
    );
    if let Some(config) = read_config() {
        setup().await;
        if config.browser && (config.scope == "localhost" || config.scope == "local") {
            let addr = if config.ssl_enabled {
                format!(
                    "https://{}",
                    format_address(config.scope.as_str(), &config.ip, config.ssl_port)
                )
            } else {
                format!(
                    "http://{}",
                    format_address(config.scope.as_str(), &config.ip, config.port)
                )
            };
            tokio::spawn(async move {
                if let Err(e) = webbrowser::open(&addr) {
                    print_colored(
                        &["Failed to open browser: ", &e.to_string()],
                        &[ORANGE, RED],
                        NewLine,
                    );
                }
            });
        }
        let mut tera = match Tera::new("static/**/*.html") {
            Ok(t) => t,
            Err(e) => {
                println!("Tera parsing error: {}", e);
                std::process::exit(1);
            }
        };
        tera.autoescape_on(vec![]);
        let config_arc = Arc::new(config);
        let forum_db: ForumDb = init_db().await;
        // Before access rules are cached: migrates old writer rules out of access_rules.
        crate::roles::init_tables(&forum_db).await;
        crate::blog::init_tables(&forum_db).await;
        crate::lab::init_tables(&forum_db).await;
        crate::local_accounts::init_table(&forum_db).await;
        let scope = config_arc.scope.trim().to_lowercase();
        if matches!(scope.as_str(), "public" | "production" | "prod") {
            let unchanged = crate::local_accounts::owners_with_generated_credentials(&forum_db).await;
            if !unchanged.is_empty() {
                print_colored(
                    &[
                        "Refusing to start with scope = \"public\": the owner account \"",
                        &unchanged.join("\", \""),
                        "\" still has its generated username or password.\n",
                        "Start webify with scope = \"localhost\", sign in at /admin/dashboard, change both on the Account tab, then switch back to \"public\".",
                    ],
                    &[RED, VIOLET, RED, ORANGE],
                    NewLine,
                );
                std::process::exit(1);
            }
        }
        let access_rules = Arc::new(tokio::sync::RwLock::new(
            crate::auth_guard::load_access_rules(&forum_db).await,
        ));
        let db_file_guards = Arc::new(tokio::sync::RwLock::new(
            crate::file_gate::load_db_file_guards(&forum_db).await,
        ));
        crate::portal::init_portal_tables(&forum_db).await;
        crate::presentation::init_tables(&forum_db).await;
        crate::private_media::init_tables(&forum_db).await;
        let mut interaction = crate::interaction::InteractionState::new();
        crate::commands::register_all(&mut interaction);
        if let Some(permanent_rooms) = &config_arc.permanent_rooms {
            let mut rooms = interaction.rooms.write().await;
            for room_config in permanent_rooms {
                // Generate a simple ID from the name (slugify)
                let room_id = room_config.name.trim().to_lowercase().replace(" ", "-");
                let room = Room::new(
                    room_id.clone(),
                    room_config.name.clone(),
                    room_config.max_controllers,
                    room_config.max_doers,
                    room_config.password.clone(),
                    true,
                );
                rooms.insert(room_id, room);
            }
        }
        let forum_config = Arc::new(crate::forum::read_forum_config());
        crate::forum::seed_categories(&forum_db, &forum_config).await;
        let stream = crate::stream::StreamState::new(config_arc.public_ip.clone()).expect("Failed to initialize stream state");
        let state = Arc::new(AppState {
            config: config_arc.clone(),
            forum_config,
            forum_db,
            access_rules,
            db_file_guards,
            tera,
            interaction,
            stream,
            acme_challenges: crate::acme::new_store(),
        });
        crate::interaction::spawn_cleanup(state.clone());
        let app = app(state.clone()).await;
        if state.config.ssl_enabled {
            // Two-listener model: plain HTTP on `port`, HTTPS on `ssl_port`. They
            // can't share a socket without the old dual-protocol sniffing, so the
            // ports must differ (route external :80 -> port and :443 -> ssl_port).
            if state.config.port == state.config.ssl_port {
                print_colored(
                    &["ssl_enabled requires port and ssl_port to differ (map :80->port, :443->ssl_port)"],
                    &[RED],
                    NewLine,
                );
                std::process::exit(1);
            }
            let http_addr = format_address(
                state.config.scope.as_str(),
                state.config.ip.as_str(),
                state.config.port,
            );
            let ssladdr = format_address(
                state.config.scope.as_str(),
                state.config.ip.as_str(),
                state.config.ssl_port,
            );

            // Start the HTTP listener first so it can answer the ACME HTTP-01
            // challenge during first issuance below.
            let http_app = make_http_app(&state.config.http_mode, state.config.allowed_hosts.clone(), app.clone());
            tokio::spawn(async move {
                let listener = bind_with_backlog(&http_addr)
                    .await
                    .expect("Failed to bind HTTP port");
                axum::serve(listener, http_app.into_make_service_with_connect_info::<SocketAddr>())
                    .await
                    .expect("HTTP server failed");
            });

            // Obtain/renew the certificate via ACME before binding HTTPS.
            if state.config.acme_enabled {
                if let Err(e) = crate::acme::ensure_certificate(&state.config, &state.acme_challenges).await {
                    print_colored(
                        &["ACME certificate request failed: ", &e.to_string()],
                        &[ORANGE, RED],
                        NewLine,
                    );
                }
            }

            let cert = state.config.ssl_cert_path.clone().expect("SSL cert path is required");
            let key = state.config.ssl_key_path.clone().expect("SSL key path is required");
            let rustls_config = match crate::utils::build_tls_config(&cert, &key).await {
                Ok(c) => RustlsConfig::from_config(c),
                Err(e) => {
                    print_colored(
                        &[
                            "Failed to load TLS certificate from ",
                            &cert,
                            " / ",
                            &key,
                            ": ",
                            &e.to_string(),
                        ],
                        &[ORANGE, VIOLET, ORANGE, VIOLET, ORANGE, RED],
                        NewLine,
                    );
                    std::process::exit(1);
                }
            };

            if state.config.acme_enabled {
                let cfg = state.config.clone();
                let store = state.acme_challenges.clone();
                let rc = rustls_config.clone();
                tokio::spawn(async move {
                    crate::acme::renewal_loop(cfg, store, rc).await;
                });
            }

            let ssl_listener = bind_with_backlog(&ssladdr)
                .await
                .expect("Failed to bind HTTPS port")
                .into_std()
                .expect("Failed to convert HTTPS listener");
            axum_server::tls_rustls::from_tcp_rustls(ssl_listener, rustls_config)
                .expect("Failed to create HTTPS server")
                .serve(app.into_make_service_with_connect_info::<SocketAddr>())
                .await
                .expect("HTTPS server failed");
        } else {
            let addr = format_address(
                state.config.scope.as_str(),
                state.config.ip.as_str(),
                state.config.port
            );
            let listener = bind_with_backlog(&addr).await.expect("Failed to bind HTTP port");
            axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
                .await
                .expect("HTTP server failed");
        }
    } else {
        generate_files().await;
    }
}
