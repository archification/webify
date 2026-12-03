use crate::constants::*;

//use std::path::{Path, PathBuf};
use std::path::Path;
//use std::io::BufReader;
use std::env;
//use std::fs::{self, File};
use std::io;
use std::fs;
//use zip::ZipArchive;
use solarized::{
    print_fancy, clear,
    VIOLET, BLUE, CYAN, GREEN, YELLOW, ORANGE, RED,
    PrintMode::NewLine,
};

pub async fn generate_files() {
    fn check_file_exists<P: AsRef<Path>>(path: P, filename: &str) -> bool {
        if path.as_ref().exists() {
            print_fancy(&[
                (filename, VIOLET, vec![]),
                (" already exists", YELLOW, vec![]),
            ], NewLine);
            true
        } else {
            false
        }
    }
    print_fancy(&[
        ("Failed to read configuration\n", ORANGE, vec![]),
        ("Example environment can be created in the current active directory.\n", CYAN, vec![]),
        ("Would you like to create an example environment?\n", CYAN, vec![]),
        ("(", VIOLET, vec![]), ("y", BLUE, vec![]),
        ("/", VIOLET, vec![]),
        ("n", RED, vec![]),
        (")", VIOLET, vec![]),
    ], NewLine);
    let mut input = String::new();
    io::stdin().read_line(&mut input).unwrap();
    let input = input.trim().to_lowercase();
    if input == "y" || input == "yes" {
        clear();
        let owner_username = crate::local_accounts::random_username();
        let owner_password = crate::local_accounts::random_password();
        let config_text = EXAMPLE_CONFIG
            .replace("__OWNER_USERNAME__", &owner_username)
            .replace("__OWNER_PASSWORD__", &owner_password);
        let config_path = Path::new("config.toml");
        if !check_file_exists(config_path, "config.toml") {
            match fs::write(config_path, &config_text) {
                Ok(_) => {
                    print_fancy(&[
                        ("Example ", CYAN, vec![]),
                        ("config.toml", VIOLET, vec![]),
                        (" file has been ", CYAN, vec![]),
                        ("created", GREEN, vec![]),
                        (".", CYAN, vec![]),
                    ], NewLine);
                }
                Err(e) => {
                    print_fancy(&[
                        ("Failed to create example config.toml file: ", ORANGE, vec![]),
                        (&format!("{}", &e), RED, vec![]),
                    ], NewLine);
                }
            }
        }
        let directories = [
            ("uploads", "uploads folder"),
            ("logs", "logs folder"),
            ("private/image", "private/image folder"),
            ("private/video", "private/video folder"),
            ("private/audio", "private/audio folder"),
            ("static", "static folder"),
            ("static/audio", "static/audio folder"),
            ("static/media", "static/media folder"),
            ("static/downloads", "static/downloads folder"),
            ("static/documents", "static/documents folder"),
            ("static/slides", "static/slides folder"),
            ("static/posts", "static/posts folder"),
            ("static/wiki", "static/wiki folder"),
        ];
        for (dir, description) in directories.iter() {
            let dir_path = Path::new(dir);
            if !dir_path.exists() {
                match fs::create_dir_all(dir_path) {
                    Ok(_) => {
                        print_fancy(&[
                            ("The ", CYAN, vec![]),
                            (description, VIOLET, vec![]),
                            (" has been ", CYAN, vec![]),
                            ("created", GREEN, vec![]),
                            (".", CYAN, vec![]),
                        ], NewLine);
                    }
                    Err(e) => {
                        print_fancy(&[
                            (&format!("Error creating {}: ", &description), ORANGE, vec![]),
                            (&format!("{}", &e), RED, vec![]),
                        ], NewLine);
                    }
                }
            } else {
                print_fancy(&[
                    (&format!("{} already exists", &description), YELLOW, vec![]),
                ], NewLine);
            }
        }
        let text_files = [
            ("forum.toml", EXAMPLE_FORUM_CONFIG, "forum.toml"),
            ("logs/demo.log", EXAMPLE_LOG, "demo.log"),
            // Layout and plain pages
            ("static/base.html", EXAMPLE_BASE, "base.html"),
            ("static/home.html", EXAMPLE_HOME, "home.html"),
            ("static/error.html", EXAMPLE_ERROR, "error.html"),
            ("static/secret.html", EXAMPLE_SECRET, "secret.html"),
            ("static/wiki/index.html", EXAMPLE_WIKI, "wiki/index.html"),
            ("static/downloads/demo-key.txt", EXAMPLE_DEMO_KEY, "demo-key.txt"),
            // Media galleries and the live file viewer
            ("static/stuff.html", EXAMPLE_STUFF, "stuff.html"),
            ("static/thumb.html", EXAMPLE_THUMB, "thumb.html"),
            ("static/pdf.html", EXAMPLE_PDF, "pdf.html"),
            ("static/downloads.html", EXAMPLE_DOWNLOADS, "downloads.html"),
            ("static/playlists.html", EXAMPLE_PLAYLISTS, "playlists.html"),
            ("static/upload.html", EXAMPLE_UPLOAD, "upload.html"),
            ("static/uploads.html", EXAMPLE_UPLOADS, "uploads.html"),
            ("static/watch.html", EXAMPLE_WATCH, "watch.html"),
            // Blog
            ("static/blog.html", EXAMPLE_BLOG, "blog.html"),
            ("static/post.html", EXAMPLE_POST, "post.html"),
            ("static/blog-editor.html", EXAMPLE_BLOG_EDITOR, "blog-editor.html"),
            ("static/posts/Rust.md", EXAMPLE_RUST_POST, "Rust.md"),
            ("static/posts/Python.md", EXAMPLE_PYTHON_POST, "Python.md"),
            // Forum
            ("static/forum_index.html", EXAMPLE_FORUM_INDEX, "forum_index.html"),
            ("static/forum_category.html", EXAMPLE_FORUM_CATEGORY, "forum_category.html"),
            ("static/forum_new_topic.html", EXAMPLE_FORUM_NEW_TOPIC, "forum_new_topic.html"),
            ("static/topic.html", EXAMPLE_FORUM_TOPIC, "topic.html"),
            ("static/forum_edit_post.html", EXAMPLE_FORUM_EDIT_POST, "forum_edit_post.html"),
            ("static/forum_admin.html", EXAMPLE_FORUM_ADMIN, "forum_admin.html"),
            // Interaction rooms and streaming
            ("static/interaction.html", EXAMPLE_INTERACTION, "interaction.html"),
            ("static/stream.html", STREAM_DASHBOARD, "stream.html"),
            ("static/view.html", STREAM_VIEWER, "view.html"),
            // Lab and status
            ("static/lab.html", EXAMPLE_LAB, "lab.html"),
            ("static/lab-inspect.html", EXAMPLE_LAB_INSPECT, "lab-inspect.html"),
            ("static/lab-hooks.html", EXAMPLE_LAB_HOOKS, "lab-hooks.html"),
            ("static/lab-paste.html", EXAMPLE_LAB_PASTE, "lab-paste.html"),
            ("static/lab-board.html", EXAMPLE_LAB_BOARD, "lab-board.html"),
            ("static/lab.css", EXAMPLE_LAB_CSS, "lab.css"),
            ("static/status.html", EXAMPLE_STATUS, "status.html"),
            // Access control
            ("static/admin_dashboard.html", ADMIN_DASHBOARD, "admin_dashboard.html"),
            ("static/file-gate.html", FILE_GATE, "file-gate.html"),
            ("static/private.html", PRIVATE_MEDIA, "private.html"),
            ("static/private-login.html", PRIVATE_LOGIN, "private-login.html"),
            // Presentations
            ("static/present-engine.js", PRESENT_ENGINE, "present-engine.js"),
            ("static/present.css", PRESENT_CSS, "present.css"),
            ("static/present-login.html", PRESENT_LOGIN, "present-login.html"),
            ("static/present-index.html", PRESENT_INDEX, "present-index.html"),
            ("static/present-edit.html", PRESENT_EDIT, "present-edit.html"),
            ("static/present-play.html", PRESENT_PLAY, "present-play.html"),
            // Example content
            ("static/documents/example.md", EXAMPLE_MARKDOWN, "example.md"),
            ("static/slides/0.md", EXAMPLE_FIRST_SLIDE, "0.md"),
            ("static/slides/1.md", EXAMPLE_SECOND_SLIDE, "1.md"),
        ];
        for (file_path, contents, filename) in text_files.iter() {
            let path = Path::new(file_path);
            if !check_file_exists(path, filename) {
                match fs::write(path, *contents) {
                    Ok(_) => {
                        print_fancy(&[
                            ("Example ", CYAN, vec![]),
                            (filename, VIOLET, vec![]),
                            (" file has been ", CYAN, vec![]),
                            ("created", GREEN, vec![]),
                            (".", CYAN, vec![]),
                        ], NewLine);
                    }
                    Err(e) => {
                        print_fancy(&[
                            ("Failed to create example ", ORANGE, vec![]),
                            (filename, VIOLET, vec![]),
                            (" file: ", ORANGE, vec![]),
                            (&format!("{}", &e), RED, vec![]),
                        ], NewLine);
                    }
                }
            }
        }
        let binary_files = [
            ("static/media/qrcode.png", IMAGE_DATA, "qrcode.png"),
            ("static/documents/example.pdf", PDF_DATA, "example.pdf"),
            ("private/image/qrcode.png", IMAGE_DATA, "private/image/qrcode.png"),
        ];
        for (file_path, contents, filename) in binary_files.iter() {
            let path = Path::new(file_path);
            if !check_file_exists(path, filename) {
                match fs::write(path, *contents) {
                    Ok(_) => {
                        print_fancy(&[
                            ("Example ", CYAN, vec![]),
                            (filename, VIOLET, vec![]),
                            (" file has been ", CYAN, vec![]),
                            ("created", GREEN, vec![]),
                            (".", CYAN, vec![]),
                        ], NewLine);
                    }
                    Err(e) => {
                        print_fancy(&[
                            ("Failed to create example ", ORANGE, vec![]),
                            (filename, VIOLET, vec![]),
                            (" file: ", ORANGE, vec![]),
                            (&format!("{}", &e), RED, vec![]),
                        ], NewLine);
                    }
                }
            }
        }
        // The owner account, so the dashboard and blog work without Google sign-in.
        let db = crate::forum::init_db().await;
        crate::local_accounts::init_table(&db).await;
        match crate::local_accounts::create_generated_owner(&db, &owner_username, &owner_password).await {
            Ok(()) => print_fancy(&[
                ("\nOwner account created", GREEN, vec![]),
                (" (also noted at the top of config.toml)\n", CYAN, vec![]),
                ("  username: ", CYAN, vec![]),
                (&owner_username, VIOLET, vec![]),
                ("\n  password: ", CYAN, vec![]),
                (&owner_password, VIOLET, vec![]),
                ("\nSign in at /admin/dashboard and change both on the Account tab.", CYAN, vec![]),
            ], NewLine),
            Err(e) => print_fancy(&[
                ("Failed to create the owner account: ", ORANGE, vec![]),
                (&e, RED, vec![]),
            ], NewLine),
        }
        db.close().await;

        let path = env::current_dir().expect("Failed to get current directory");
        print_fancy(&[
            ("\nSetup in ", CYAN, vec![]),
            (&format!("{}", path.display()), VIOLET, vec![]),
            (" is ", CYAN, vec![]),
            ("complete", GREEN, vec![]),
            (".\n", CYAN, vec![]),
            ("Run webify again to start the example site, then open ", CYAN, vec![]),
            ("http://127.0.0.1:12345", VIOLET, vec![]),
            (".\nEach page explains itself; ", CYAN, vec![]),
            ("config.toml", VIOLET, vec![]),
            (" is commented throughout.", CYAN, vec![]),
        ], NewLine);
    }
}
