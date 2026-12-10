//! Builds the table of files under `ui/` (see src/assets.rs) and embeds the Windows icon.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .expect("read ui/")
        .flatten()
        .map(|e| e.path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            walk(&path, out);
        } else {
            out.push(path);
        }
    }
}

fn mime(path: &Path) -> Option<&'static str> {
    Some(match path.extension()?.to_str()? {
        "html" => "text/html; charset=utf-8",
        "json" => "application/json",
        "webp" => "image/webp",
        "png" => "image/png",
        "css" => "text/css",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "js" => "text/javascript",
        _ => return None, // .ico and raw icons are not served
    })
}

fn main() {
    // at run time: `env!` would keep the path from when this script was compiled, which goes
    // stale if the checkout moves and cargo reuses the compiled script
    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"))
        .join("ui");
    println!("cargo:rerun-if-changed=ui");
    let mut files = Vec::new();
    walk(&root, &mut files);
    let mut table = String::from("static FILES: &[(&str, &[u8], &str)] = &[\n");
    for path in &files {
        let Some(mime) = mime(path) else { continue };
        let rel = path
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        writeln!(
            table,
            "    ({rel:?}, include_bytes!({:?}), {mime:?}),",
            path.display().to_string()
        )
        .unwrap();
    }
    table.push_str("];\n");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("assets.rs");
    std::fs::write(out, table).unwrap();

    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("ui/assets/app.ico");
        res.set("ProductName", "openactuation");
        res.set("FileDescription", "openactuation");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not embed the app icon: {e}");
        }
    }
}
