use solarized::{
    print_fancy,
    VIOLET, BLUE, CYAN, GREEN, GREY,
    BOLD,
    PrintMode::NewLine,
};

/// A heading line.
fn heading(text: &str) {
    print_fancy(&[(&format!("\n{text}"), GREEN, vec![BOLD])], NewLine);
}

/// One `name   description` row.
fn row(name: &str, desc: &str) {
    print_fancy(&[
        (&format!("  {name:<28}"), BLUE, vec![]),
        (desc, CYAN, vec![]),
    ], NewLine);
}

pub fn print_help(binaryname: String) {
    print_fancy(&[
        ("webify", VIOLET, vec![BOLD]),
        (": a single-binary web server configured entirely by ", CYAN, vec![]),
        ("config.toml", VIOLET, vec![]),
        (".\n", CYAN, vec![]),
    ], NewLine);
    print_fancy(&[
        (&format!("Usage: {binaryname}"), BLUE, vec![]),
        ("   run in a folder containing config.toml\n", GREY, vec![]),
        (&format!("       {binaryname} -h | --help"), BLUE, vec![]),
        ("   show this help", GREY, vec![]),
    ], NewLine);
    print_fancy(&[
        ("\nWith no config.toml in the current folder, webify offers to generate a\n", CYAN, vec![]),
        ("complete example site. Every generated page explains the config behind it,\n", CYAN, vec![]),
        ("and the generated config.toml is commented throughout. It also creates an\n", CYAN, vec![]),
        ("owner account (printed, and noted in config.toml): sign in at /admin/dashboard\n", CYAN, vec![]),
        ("and change its name and password before using scope = \"public\".", CYAN, vec![]),
    ], NewLine);

    heading("Main settings");
    row("scope", "\"localhost\" | \"lan\" (uses ip) | \"public\" (all addresses)");
    row("ip, port", "LAN address and the plain-HTTP port");
    row("domain", "public address, used in emailed links and the sitemap");
    row("allowed_hosts", "hostnames to answer for; others get 421");
    row("ssl_enabled, ssl_port", "HTTPS on a second port (must differ from port)");
    row("ssl_cert_path, ssl_key_path", "PEM certificate and key");
    row("http_mode", "\"serve\" | \"redirect\" | \"https_only\" (once HTTPS is on)");
    row("acme_enabled, acme_domains", "automatic Let's Encrypt certificates");
    row("acme_production", "false = staging certs while testing");
    row("upload_size_limit", "bytes per upload, or \"disabled\"");
    row("upload_storage_limit", "total bytes allowed in uploads/");
    row("slideshow_autoplay, _timer", "slideshow defaults");
    row("smtp_*, email_from", "mail for forum verification");
    row("google_client_id, _secret", "optional Google sign-in (adds to password sign-in)");
    row("google_redirect_url", "forum Google callback URL");
    row("guard_redirect_url", "sign-in callback URL for everything else");
    row("public_ip", "server IP for WebRTC streaming behind NAT");
    row("sitemap_exclude", "paths to keep out of sitemap.xml / robots.txt");
    row("[[admin_dashboard]]", "path + owners of the web admin dashboard");
    row("[[auth_guard]]", "Google sign-in gate for paths");
    row("[[file_guard]]", "key-file gate for paths (SHA-256)");
    row("[whitelist]", "IP allow-lists, server-wide or per host");
    row("[[permanent_rooms]]", "interaction rooms that always exist");
    row("config.secrets.toml", "optional file for secrets kept out of config.toml");

    heading("Routes  ([routes], or [routes.\"hostname\"] for a second site)");
    row("[\"page.html\"]", "render a template");
    row("[\"page.html\", \"dir\"]", "media gallery (add \"random\" to shuffle)");
    row("[\"dir\", \"static\"]", "serve a folder as plain files");
    row("[\"page.html\", \"file\", \"live\"]", "page that follows a growing file");
    row("[\"slideshow\", \"dir\"]", "Markdown slides");
    row("[\"unused\", \"forum\"]", "forum (categories in forum.toml)");
    row("[\"page.html\", \"lab\"]", "public developer tools");
    row("[\"page.html\", \"status\"]", "live server statistics");
    row("[\"page.html\", \"dir\", \"private\"]", "members-only media");
    row("[\"unused\", \"presentation\"]", "interactive presentations");
    row("[\"unused\", \"portal\"]", "client portal with Stripe billing");

    heading("Built in (no route needed)");
    row("/blog", "Markdown blog from static/posts/");
    row("/interaction", "real-time rooms");
    row("/live, /watch", "WebRTC streaming: broadcast / watch");
    row("/upload (POST), /thumbnail/", "upload endpoint, image thumbnails");
    row("/robots.txt, /sitemap.xml", "generated from your routes");

    heading("Files");
    row("static/", "templates (Tera) and public files under /static/");
    row("static/base.html", "shared layout every page extends");
    row("static/error.html", "404 page (sent as-is, not a template)");
    row("forum.db", "SQLite: accounts, sessions, rules, pastes (auto-created)");
    row("forum.toml", "forum categories and admins");
    print_fancy(&[("", CYAN, vec![])], NewLine);
}
