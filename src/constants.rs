// Files written by the example-site generator (see generate.rs). Everything
// is embedded in the binary from src/templates/.

pub static IMAGE_DATA: &[u8] = include_bytes!("templates/static/media/qrcode.png");
pub static PDF_DATA: &[u8] = include_bytes!("templates/static/documents/example.pdf");

pub static EXAMPLE_CONFIG: &str = include_str!("templates/config.toml");
pub static EXAMPLE_FORUM_CONFIG: &str = include_str!("templates/forum.toml");
pub static EXAMPLE_LOG: &str = include_str!("templates/logs/demo.log");

// Layout and plain pages
pub static EXAMPLE_BASE: &str = include_str!("templates/static/base.html");
pub static EXAMPLE_HOME: &str = include_str!("templates/static/home.html");
pub static EXAMPLE_ERROR: &str = include_str!("templates/static/error.html");
pub static EXAMPLE_SECRET: &str = include_str!("templates/static/secret.html");
pub static EXAMPLE_WIKI: &str = include_str!("templates/static/wiki/index.html");
pub static EXAMPLE_DEMO_KEY: &str = include_str!("templates/static/downloads/demo-key.txt");

// Media galleries and the live file viewer
pub static EXAMPLE_STUFF: &str = include_str!("templates/static/stuff.html");
pub static EXAMPLE_THUMB: &str = include_str!("templates/static/thumb.html");
pub static EXAMPLE_PDF: &str = include_str!("templates/static/pdf.html");
pub static EXAMPLE_DOWNLOADS: &str = include_str!("templates/static/downloads.html");
pub static EXAMPLE_PLAYLISTS: &str = include_str!("templates/static/playlists.html");
pub static EXAMPLE_UPLOAD: &str = include_str!("templates/static/upload.html");
pub static EXAMPLE_UPLOADS: &str = include_str!("templates/static/uploads.html");
pub static EXAMPLE_WATCH: &str = include_str!("templates/static/watch.html");

// Blog
pub static EXAMPLE_BLOG: &str = include_str!("templates/static/blog.html");
pub static EXAMPLE_POST: &str = include_str!("templates/static/post.html");
pub static EXAMPLE_BLOG_EDITOR: &str = include_str!("templates/static/blog-editor.html");
pub static EXAMPLE_RUST_POST: &str = include_str!("templates/static/posts/Rust.md");
pub static EXAMPLE_PYTHON_POST: &str = include_str!("templates/static/posts/Python.md");

// Forum
pub static EXAMPLE_FORUM_INDEX: &str = include_str!("templates/static/forum_index.html");
pub static EXAMPLE_FORUM_CATEGORY: &str = include_str!("templates/static/forum_category.html");
pub static EXAMPLE_FORUM_NEW_TOPIC: &str = include_str!("templates/static/forum_new_topic.html");
pub static EXAMPLE_FORUM_TOPIC: &str = include_str!("templates/static/topic.html");
pub static EXAMPLE_FORUM_EDIT_POST: &str = include_str!("templates/static/forum_edit_post.html");
pub static EXAMPLE_FORUM_ADMIN: &str = include_str!("templates/static/forum_admin.html");

// Interaction rooms and streaming
pub static EXAMPLE_INTERACTION: &str = include_str!("templates/static/interaction.html");
pub static STREAM_DASHBOARD: &str = include_str!("templates/static/stream.html");
pub static STREAM_VIEWER: &str = include_str!("templates/static/view.html");

// Lab and status
pub static EXAMPLE_LAB: &str = include_str!("templates/static/lab.html");
pub static EXAMPLE_LAB_INSPECT: &str = include_str!("templates/static/lab-inspect.html");
pub static EXAMPLE_LAB_HOOKS: &str = include_str!("templates/static/lab-hooks.html");
pub static EXAMPLE_LAB_PASTE: &str = include_str!("templates/static/lab-paste.html");
pub static EXAMPLE_LAB_BOARD: &str = include_str!("templates/static/lab-board.html");
pub static EXAMPLE_LAB_CSS: &str = include_str!("templates/static/lab.css");
pub static EXAMPLE_STATUS: &str = include_str!("templates/static/status.html");

// Access control
pub static ADMIN_DASHBOARD: &str = include_str!("templates/static/admin_dashboard.html");
pub static FILE_GATE: &str = include_str!("templates/static/file-gate.html");
pub static PRIVATE_MEDIA: &str = include_str!("templates/static/private.html");
pub static PRIVATE_LOGIN: &str = include_str!("templates/static/private-login.html");

// Presentations
pub static PRESENT_ENGINE: &str = include_str!("templates/static/present-engine.js");
pub static PRESENT_CSS: &str = include_str!("templates/static/present.css");
pub static PRESENT_LOGIN: &str = include_str!("templates/static/present-login.html");
pub static PRESENT_INDEX: &str = include_str!("templates/static/present-index.html");
pub static PRESENT_EDIT: &str = include_str!("templates/static/present-edit.html");
pub static PRESENT_PLAY: &str = include_str!("templates/static/present-play.html");

// Example content
pub static EXAMPLE_MARKDOWN: &str = include_str!("templates/static/documents/example.md");
pub static EXAMPLE_FIRST_SLIDE: &str = include_str!("templates/static/slides/0.md");
pub static EXAMPLE_SECOND_SLIDE: &str = include_str!("templates/static/slides/1.md");
