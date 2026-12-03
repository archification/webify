// Username/password accounts for the guard sign-in (/auth/login), so a site
// can use the admin dashboard and blog editor without setting up Google.
//
// The example-site generator creates one owner account with a random animal
// name and password. Until both are changed (on the dashboard's Account tab)
// webify refuses to start with scope = "public".
//
// A signed-in local account is identified as `local:<id>` wherever the rest of
// the code expects an email (guard sessions, roles, blog authorship), so
// renaming an account doesn't orphan anything. Owner status for those
// identities lives in the database and is cached here for the synchronous
// owner checks.

use crate::forum::ForumDb;
use chrono::Utc;
use rand::{Rng, distr::Alphanumeric, seq::IndexedRandom};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{LazyLock, Mutex, RwLock};
use std::time::{Duration, Instant};

pub const ID_PREFIX: &str = "local:";

const MIN_PASSWORD_LEN: usize = 12;
const MAX_FAILURES: u32 = 10;
const FAILURE_WINDOW: Duration = Duration::from_secs(15 * 60);

const ANIMALS: &[&str] = &[
    "aardvark", "albatross", "alpaca", "armadillo", "axolotl", "badger", "barracuda", "beaver",
    "bison", "bobcat", "capybara", "caracal", "chameleon", "cheetah", "chinchilla", "cormorant",
    "coyote", "dingo", "dolphin", "dormouse", "falcon", "ferret", "flamingo", "gazelle", "gecko",
    "gibbon", "heron", "hedgehog", "ibex", "iguana", "jackal", "jaguar", "kestrel", "kingfisher",
    "koala", "lemur", "leopard", "lynx", "manatee", "marmot", "meerkat", "mongoose", "narwhal",
    "ocelot", "okapi", "orca", "osprey", "otter", "pangolin", "panther", "pelican", "platypus",
    "puffin", "quokka", "raccoon", "raven", "salamander", "seahorse", "serval", "sloth", "stoat",
    "tapir", "tortoise", "toucan", "walrus", "wallaby", "weasel", "wolverine", "wombat", "yak",
];

struct Cached {
    username: String,
    owner: bool,
}

/// identity (`local:<id>`) -> username and owner flag.
static CACHE: LazyLock<RwLock<HashMap<String, Cached>>> = LazyLock::new(|| RwLock::new(HashMap::new()));

/// A real bcrypt hash to check against when the username doesn't exist.
static DUMMY_HASH: LazyLock<String> =
    LazyLock::new(|| bcrypt::hash("not-a-real-password", bcrypt::DEFAULT_COST).unwrap_or_default());

/// Failed sign-in attempts per IP: (count, window start).
static FAILURES: LazyLock<Mutex<HashMap<IpAddr, (u32, Instant)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn identity(id: i64) -> String {
    format!("{ID_PREFIX}{id}")
}

fn id_of(identity: &str) -> Option<i64> {
    identity.strip_prefix(ID_PREFIX)?.parse().ok()
}

pub async fn init_table(db: &ForumDb) {
    let _ = sqlx::query(
        "CREATE TABLE IF NOT EXISTS local_accounts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            username TEXT NOT NULL UNIQUE COLLATE NOCASE,
            password_hash TEXT NOT NULL,
            is_owner INTEGER NOT NULL DEFAULT 0,
            generated_username TEXT,
            password_changed INTEGER NOT NULL DEFAULT 1,
            created_at TEXT NOT NULL
        )",
    )
    .execute(&**db)
    .await;
    refresh_cache(db).await;
    let _ = tokio::task::spawn_blocking(|| LazyLock::force(&DUMMY_HASH)).await;
}

pub async fn refresh_cache(db: &ForumDb) {
    let rows: Vec<(i64, String, bool)> =
        sqlx::query_as("SELECT id, username, is_owner FROM local_accounts")
            .fetch_all(&**db)
            .await
            .unwrap_or_default();
    let mut cache = CACHE.write().unwrap();
    cache.clear();
    for (id, username, owner) in rows {
        cache.insert(identity(id), Cached { username, owner });
    }
}

/// Whether `identity` is a local account with the owner flag.
pub fn is_local_owner(identity: &str) -> bool {
    identity.starts_with(ID_PREFIX)
        && CACHE.read().unwrap().get(identity).is_some_and(|c| c.owner)
}

/// The username behind a `local:<id>` identity.
pub fn username(identity: &str) -> Option<String> {
    if !identity.starts_with(ID_PREFIX) {
        return None;
    }
    CACHE.read().unwrap().get(identity).map(|c| c.username.clone())
}

/// What to show for a signed-in identity: the username for local accounts,
/// otherwise the email itself.
pub fn display(identity: &str) -> String {
    username(identity).unwrap_or_else(|| identity.to_string())
}

pub fn random_username() -> String {
    ANIMALS.choose(&mut rand::rng()).unwrap_or(&"otter").to_string()
}

pub fn random_password() -> String {
    rand::rng().sample_iter(&Alphanumeric).take(20).map(char::from).collect()
}

async fn hash_password(password: &str) -> Result<String, String> {
    let password = password.to_string();
    tokio::task::spawn_blocking(move || bcrypt::hash(password, bcrypt::DEFAULT_COST))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

async fn check_password(password: &str, hash: &str) -> bool {
    let (password, hash) = (password.to_string(), hash.to_string());
    tokio::task::spawn_blocking(move || bcrypt::verify(password, &hash).unwrap_or(false))
        .await
        .unwrap_or(false)
}

/// Create the generated owner account. Its name and password count as
/// unchanged until the owner replaces both.
pub async fn create_generated_owner(db: &ForumDb, username: &str, password: &str) -> Result<(), String> {
    let hash = hash_password(password).await?;
    sqlx::query(
        "INSERT INTO local_accounts (username, password_hash, is_owner, generated_username, password_changed, created_at) \
         VALUES (?, ?, 1, ?, 0, ?)",
    )
    .bind(username)
    .bind(&hash)
    .bind(username)
    .bind(Utc::now().to_rfc3339())
    .execute(&**db)
    .await
    .map_err(|e| e.to_string())?;
    refresh_cache(db).await;
    Ok(())
}

/// Owner accounts still using a generated username or password.
pub async fn owners_with_generated_credentials(db: &ForumDb) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT username FROM local_accounts WHERE is_owner = 1 AND \
         (password_changed = 0 OR (generated_username IS NOT NULL AND username = generated_username COLLATE NOCASE))",
    )
    .fetch_all(&**db)
    .await
    .unwrap_or_default()
}

/// What the Account tab needs to know about one local account.
#[derive(serde::Serialize)]
pub struct AccountInfo {
    pub username: String,
    pub username_is_generated: bool,
    pub password_is_generated: bool,
}

pub async fn account_info(db: &ForumDb, identity: &str) -> Option<AccountInfo> {
    let id = id_of(identity)?;
    let (username, generated, password_changed): (String, Option<String>, bool) = sqlx::query_as(
        "SELECT username, generated_username, password_changed FROM local_accounts WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&**db)
    .await
    .ok()??;
    Some(AccountInfo {
        username_is_generated: generated.is_some_and(|g| g.eq_ignore_ascii_case(&username)),
        username,
        password_is_generated: !password_changed,
    })
}

// ─── Sign-in ─────────────────────────────────────────────────────────────────

/// Whether `ip` has failed too often recently to try again.
pub fn locked_out(ip: IpAddr) -> bool {
    let mut f = FAILURES.lock().unwrap();
    match f.get(&ip) {
        Some((_, start)) if start.elapsed() > FAILURE_WINDOW => {
            f.remove(&ip);
            false
        }
        Some((n, _)) => *n >= MAX_FAILURES,
        None => false,
    }
}

fn record_failure(ip: IpAddr) {
    let mut f = FAILURES.lock().unwrap();
    if f.len() > 10_000 {
        f.retain(|_, (_, start)| start.elapsed() <= FAILURE_WINDOW);
    }
    let entry = f.entry(ip).or_insert((0, Instant::now()));
    if entry.1.elapsed() > FAILURE_WINDOW {
        *entry = (0, Instant::now());
    }
    entry.0 += 1;
}

/// Check a username and password; returns the account's identity on success.
pub async fn verify(db: &ForumDb, ip: IpAddr, username: &str, password: &str) -> Option<String> {
    let row: Option<(i64, String)> =
        sqlx::query_as("SELECT id, password_hash FROM local_accounts WHERE username = ? COLLATE NOCASE")
            .bind(username.trim())
            .fetch_optional(&**db)
            .await
            .ok()
            .flatten();
    let ok = match &row {
        Some((_, hash)) => check_password(password, hash).await,
        None => {
            // Hash something even for unknown names so timing doesn't reveal which exist.
            check_password(password, &DUMMY_HASH).await;
            false
        }
    };
    if ok {
        FAILURES.lock().unwrap().remove(&ip);
        row.map(|(id, _)| identity(id))
    } else {
        record_failure(ip);
        None
    }
}

// ─── Changing credentials ────────────────────────────────────────────────────

fn valid_username(name: &str) -> bool {
    (3..=32).contains(&name.len())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

/// Change a local account's username and/or password. `new_password` empty
/// keeps the current one. Requires the current password.
pub async fn change_credentials(
    db: &ForumDb,
    identity: &str,
    current_password: &str,
    new_username: &str,
    new_password: &str,
) -> Result<&'static str, &'static str> {
    let id = id_of(identity).ok_or("Not a local account")?;
    let (username, hash): (String, String) =
        sqlx::query_as("SELECT username, password_hash FROM local_accounts WHERE id = ?")
            .bind(id)
            .fetch_optional(&**db)
            .await
            .ok()
            .flatten()
            .ok_or("Account not found")?;
    if !check_password(current_password, &hash).await {
        return Err("Current password is incorrect");
    }
    let new_username = new_username.trim();
    if !valid_username(new_username) {
        return Err("Usernames are 3-32 letters, digits, '_', '-' or '.'");
    }
    let changing_password = !new_password.is_empty();
    if changing_password {
        if new_password.chars().count() < MIN_PASSWORD_LEN {
            return Err("The new password must be at least 12 characters");
        }
        if new_password.eq_ignore_ascii_case(new_username) {
            return Err("The password can't be the username");
        }
        if check_password(new_password, &hash).await {
            return Err("The new password must differ from the current one");
        }
    }
    if new_username == username && !changing_password {
        return Err("Nothing to change");
    }

    if new_username != username {
        let taken: bool = sqlx::query_scalar(
            "SELECT COUNT(*) > 0 FROM local_accounts WHERE username = ? COLLATE NOCASE AND id != ?",
        )
        .bind(new_username)
        .bind(id)
        .fetch_one(&**db)
        .await
        .unwrap_or(true);
        if taken {
            return Err("That username is taken");
        }
        sqlx::query("UPDATE local_accounts SET username = ? WHERE id = ?")
            .bind(new_username)
            .bind(id)
            .execute(&**db)
            .await
            .map_err(|_| "Could not save the username")?;
    }
    if changing_password {
        let new_hash = hash_password(new_password).await.map_err(|_| "Could not save the password")?;
        sqlx::query("UPDATE local_accounts SET password_hash = ?, password_changed = 1 WHERE id = ?")
            .bind(&new_hash)
            .bind(id)
            .execute(&**db)
            .await
            .map_err(|_| "Could not save the password")?;
    }
    refresh_cache(db).await;
    Ok(match (new_username != username, changing_password) {
        (true, true) => "Username and password changed",
        (true, false) => "Username changed",
        _ => "Password changed",
    })
}
