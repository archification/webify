# Webify

A single-binary web server for running a whole community site: pages, media galleries, a blog, a forum, live streaming, real-time rooms, members-only areas and more, all configured from one `config.toml`.

## Quick start

1. Put the `webify` binary in an empty folder and run it.
2. With no `config.toml` present, webify offers to generate an example site. Answer `y`.
3. Run `webify` again and open <http://127.0.0.1:12345>.

The generator also creates an **owner account** with a random animal name and password, printed in the terminal and noted at the top of `config.toml`. Sign in at `/admin/dashboard` and change both on the Account tab; webify refuses to start with `scope = "public"` until you have.

The example site demonstrates every feature. Each page has a **How this page works** panel showing the `config.toml` lines behind it and how to change them, and the generated `config.toml` is commented throughout. webify reads its config and templates once at startup, so restart it after changing either.

Run `webify --help` for a summary of every option.

## Features

### Server
* **Routing from config:** map URL paths to templates, galleries, folders and built-in apps under `[routes]`.
* **Several sites on one server:** a `[routes."hostname"]` table replaces `[routes]` for requests to that hostname.
* **HTTPS:** rustls with separate HTTP (`port`) and HTTPS (`ssl_port`) listeners. `http_mode` makes the HTTP listener serve the full site, redirect to HTTPS (308), or answer only certificate challenges.
* **Automatic Let's Encrypt:** `acme_enabled` obtains certificates using the HTTP-01 challenge and renews them in the background. Staging and production are both supported.
* **Host allow-list:** `allowed_hosts` answers only for your own hostnames. Other domains pointed at your IP get a 421.
* **IP allow-lists:** `[whitelist]` restricts the whole server, or one hostname, to listed IPs.
* **Security headers:** every response gets `X-Content-Type-Options`, `X-Frame-Options`, `Referrer-Policy`, `Permissions-Policy`, `Cross-Origin-Opener-Policy` and a light `Content-Security-Policy`. `Strict-Transport-Security` is added once TLS is on. Routes that set stricter values keep their own.
* **robots.txt and sitemap.xml:** generated for each hostname from your routes. Private, gated and tool paths are left out; add more with `sitemap_exclude`. A route at `/robots.txt` or `/sitemap.xml` replaces the generated one.
* **Smooth media over HTTP/2:** open-ended range requests from `<video>`/`<audio>` are answered in bounded chunks, so a playing video can't hold up the rest of the page. `server/90-webify-net.conf` holds matching kernel network settings (see Technical notes).
* **Scope shortcuts:** `scope = "localhost"`, `"lan"` or `"public"` binds to `127.0.0.1`, the configured `ip`, or every address (`[::]`).

### Pages and media
* **Tera templates:** pages are [Tera](https://keats.github.io/tera/) templates (similar to Jinja2) that extend a shared `base.html`. They receive `port` and `domain` from the config.
* **Media galleries:** a template plus a folder lists its files on every request, sorted by name or shuffled with `"random"`. The template decides how to show them, so the same mode drives image galleries, PDF viewers, download lists and audio playlists.
* **Thumbnails:** `/thumbnail/<path>` returns a cached thumbnail no larger than 150×150.
* **Static folders:** the `"static"` mode serves a folder as plain files, for docs, exported sites and the like.
* **Live file viewer:** the `"live"` mode shows a file in the browser as it grows, via htmx polling.
* **Slideshows:** Markdown slides with syntax highlighting, keyboard navigation and optional autoplay.
* **Uploads:** a built-in `POST /upload` endpoint with a per-file size limit and a total storage quota for `uploads/`.

### Blog
* Markdown posts in `static/posts/`, with optional front matter (`title`, `date`, `image`), served at `/blog/<name>`.
* A browser editor with drafts and image uploads, for accounts with the **Writer** role. Writers edit only their own posts. Owners are always writers and grant the role to others from the dashboard.

### Forum
* Categories, threads and replies, configured in `forum.toml`.
* Accounts with username and password plus email verification, or Google sign-in. The first account registered becomes the owner.
* Roles (Member, Admin, Owner), reply restrictions per thread, and an admin panel for bans, roles, categories, post editing and locking.

### Email
* Forum accounts confirm their address by email. Fill in `smtp_server`, `smtp_port`, `smtp_username`, `smtp_password` and `email_from` with any SMTP account (Gmail with an app password, your host's mail service, Brevo, Mailgun, SES, …). The generated `config.toml` walks through common setups.
* Port 465 uses implicit TLS; other ports use STARTTLS; `localhost:25` with no login uses plain SMTP to a local mail server.
* Until mail works, webify prints each verification link in its terminal so accounts can still be verified.
* Some hosts block outgoing mail ports on new servers (DigitalOcean blocks 25, 465 and 587 until support unblocks them). "Connection refused" or a timeout usually means that.

### Live streaming (WebRTC)
* Broadcast from the browser at `/live` (WHIP) and watch at `/watch` (WHEP), with live status polling.
* Only forum accounts with the Admin or Owner role can broadcast; each gets its own stream key.
* `public_ip` sets the address used for WebRTC connections when the server is behind NAT.

### Interaction rooms
* Real-time rooms at `/interaction` with chat, colour signals from controllers to doers, file sharing and opt-in voice.
* Shared files are held in the room's memory and never written to disk; rooms vanish when empty.
* `[[permanent_rooms]]` defines rooms that always exist, optionally with a password.
* Slash commands such as `/countdown`, added in `src/commands.rs`.

### Lab and status
* **Lab** (`"lab"` mode): a request inspector, webhook catcher, expiring pastebin and shared live pixel canvas. All of them are anonymous, rate-limited per IP and size-capped.
* **Status** (`"status"` mode): live request counts, status codes and response times, plus a JSON snapshot. Nothing is recorded about individual visitors.

### Members-only areas
* **Private media** (`"private"` mode): media folders outside `static/`, sent only to signed-in members. Owners create username/password accounts on the dashboard; there is no sign-up and no email. Each account opens only the areas ticked for it. webify refuses to mount a folder that a public route could also serve.
* **Interactive presentations** (`"presentation"` mode): branching pages of image or video with audio, buttons, timers, variables and conditions, built in a visual editor or a plain-text script format. Accounts are invite-only and created on the dashboard.

### Access control
* **Sign-in:** `/auth/login` takes a username and password for local accounts, and adds "Continue with Google" once Google sign-in is configured. Failed attempts are rate-limited per IP.
* **Owner account:** created by the example-site generator, stored in `forum.db`, and changeable from the dashboard's Account tab. webify won't start with `scope = "public"` while its generated username or password is still in use.
* **Admin dashboard:** a web UI for owners (the owner account, plus any Google emails listed in `[[admin_dashboard]] owners`) and editors they grant. From it they manage editors, the Writer role, sign-in rules, file gates, private-media accounts and presentation accounts.
* **Google sign-in gates:** `[[auth_guard]]` limits paths to listed emails or whole email domains, per hostname if needed. Rules can also be added at runtime from the dashboard.
* **File gates:** `[[file_guard]]` opens paths to anyone who uploads a key file with the right SHA-256 hash. The file is never stored.
* **Secrets file:** `google_client_secret`, `smtp_password`, `stripe_secret_key` and `stripe_webhook_secret` can live in a separate `config.secrets.toml`, so `config.toml` can be shared or committed.

### Experimental
* **Client portal** (`"portal"` mode): customer accounts with email verification, password reset, a document locker and Stripe subscription billing. Its `portal-*.html` templates are not generated yet.

## Routes

Routes go under `[routes]` in `config.toml`, as `"path" = [values]`:

| Values | Type |
|--------|------|
| `["static/page.html"]` | Render a template |
| `["static/page.html", "dir"]` | Media gallery, sorted by name |
| `["static/page.html", "dir", "random"]` | Media gallery, shuffled (`"alphanumeric"` sorts by name) |
| `["dir", "static"]` | Serve a folder as plain files |
| `["static/page.html", "file", "live"]` | Page that follows a growing file |
| `["slideshow", "dir"]` | Markdown slideshow |
| `["unused", "forum"]` | Forum |
| `["static/page.html", "lab"]` | Lab tools |
| `["static/page.html", "status"]` | Status page |
| `["static/page.html", "dir", "private"]` | Members-only media |
| `["unused", "presentation"]` | Interactive presentations |
| `["unused", "portal"]` | Client portal (experimental) |

A gallery template receives `media_files` (file names), `media_route` (the path without its leading slash) and `media_dir`. The folder is served at `/static/<media_route>/<file>`.

### Built-in routes

These exist on every site. A config route at the same path replaces them.

* `/blog`, `/blog/<post>`, `/blog/new`, `/blog/edit/<post>`: the blog
* `/interaction`: rooms
* `/live`, `/watch`: streaming
* `/upload` (POST): file upload endpoint
* `/thumbnail/<path>`: thumbnails
* `/robots.txt`, `/sitemap.xml`
* `/auth/*`: sign-in (password and Google) and file-gate pages
* `/.well-known/acme-challenge/<token>`: certificate challenges

## Files

| Path | Purpose |
|------|---------|
| `config.toml` | All settings |
| `config.secrets.toml` | Optional secrets, kept out of `config.toml` |
| `forum.toml` | Forum categories and admins |
| `static/` | Templates, plus public files served at `/static/…` |
| `static/base.html` | Layout shared by every page |
| `static/error.html` | 404 page, sent as-is (not a template) |
| `static/posts/` | Blog posts |
| `drafts/` | Unpublished blog drafts |
| `uploads/` | Files sent to `/upload` |
| `forum.db` | SQLite database (owner and other accounts, sessions, roles, rules, pastes), created automatically |

Every `.html` file under `static/` is loaded as a template at startup. A plain HTML file containing Tera-like syntax there can stop webify from starting, so keep such files in a folder outside `static/`.

## Screenshots

Program not detecting a present config file.
![screenshot](https://github.com/archification/webify/blob/main/images/noconfig.png)

Output of the running program.
![screenshot](https://github.com/archification/webify/blob/main/images/running.png)

## Technical notes

* **Two listeners:** with SSL enabled, HTTP and HTTPS run on separate ports (`port` and `ssl_port`). In production, forward `:80 -> port` and `:443 -> ssl_port` (with iptables, for example).
* **SQLite:** `forum.db` uses WAL mode. Back up `forum.db`, `forum.db-wal` and `forum.db-shm` together.
* **Server network tuning:** `server/90-webify-net.conf` holds kernel settings (BBR, `fq`, `tcp_notsent_lowat`) that stop large media downloads from stalling other requests on the same HTTP/2 connection. Install it as `/etc/sysctl.d/90-webify-net.conf`; the file explains why, how to install it and how to undo it.

## Building

* `cross` builds a statically linked musl binary for Linux; it needs Docker running.
* `xwin` builds with MSVC for Windows.
* See `build.sh` for details.
