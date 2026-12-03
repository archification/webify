---
title: Hello from Rust
date: 2026-01-02T12:00:00Z
---
This post is the Markdown file `static/posts/Rust.md`, and its URL comes from the file name: `/blog/Rust`.

The block at the top of the file (between the `---` lines) is **front matter**. It sets the title shown on the blog and the date used for sorting. You can add `image: /static/…` for a cover image.

webify itself is written in Rust:

```rust
fn main() {
    println!("Hello there.");
}
```

Markdown tables, ~~strikethrough~~ and fenced code blocks all work.
