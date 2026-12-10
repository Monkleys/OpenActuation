//! The settings page and its images, built into the binary (see build.rs).

include!(concat!(env!("OUT_DIR"), "/assets.rs"));

pub fn get(path: &str) -> Option<(&'static [u8], &'static str)> {
    let path = path.trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    FILES
        .iter()
        .find(|(p, _, _)| *p == path)
        .map(|(_, bytes, mime)| (*bytes, *mime))
}

pub const ICON_ACTIVE_32: &[u8] = include_bytes!("../ui/assets/icon-active-32.rgba");
pub const ICON_PAUSED_32: &[u8] = include_bytes!("../ui/assets/icon-paused-32.rgba");
pub const ICON_ACTIVE_64: &[u8] = include_bytes!("../ui/assets/icon-active-64.rgba");
pub const ICON_TEMPLATE_32: &[u8] = include_bytes!("../ui/assets/icon-template-32.rgba");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_page_and_art() {
        assert_eq!(get("/").unwrap().1, "text/html; charset=utf-8");
        assert_eq!(get("/assets/case.webp").unwrap().1, "image/webp");
        assert!(get("/nope").is_none());
    }

    #[test]
    fn every_file_in_art_json_is_built_in() {
        let meta: serde_json::Value =
            serde_json::from_slice(get("assets/art.json").unwrap().0).unwrap();
        let mut files: Vec<String> = Vec::new();
        for size in meta["sizes"].as_object().unwrap().values() {
            files.push(size["ivory"].as_str().unwrap().into());
            files.push(size["slate"].as_str().unwrap().into());
        }
        files.push(meta["case"]["file"].as_str().unwrap().into());
        for file in files {
            assert!(
                get(&format!("assets/{file}")).is_some(),
                "{file} is not built in"
            );
        }
    }

    /// The page names its images and fonts in CSS and HTML; a renamed or deleted file would only
    /// show up as a missing picture in the running app.
    #[test]
    fn every_asset_the_page_uses_is_built_in() {
        let page = std::str::from_utf8(get("/").unwrap().0).unwrap();
        let mut seen = 0;
        for (i, _) in page.match_indices("assets/") {
            let path: String = page[i..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || "/._-".contains(*c))
                .collect();
            // a path built in script, such as `assets/${size}`
            if path.ends_with('/') || !path.contains('.') {
                continue;
            }
            assert!(get(&path).is_some(), "{path} is not built in");
            seen += 1;
        }
        assert!(seen > 10, "found only {seen} asset paths in the page");
    }

    #[test]
    fn icons_have_the_right_size() {
        assert_eq!(ICON_ACTIVE_32.len(), 32 * 32 * 4);
        assert_eq!(ICON_PAUSED_32.len(), 32 * 32 * 4);
        assert_eq!(ICON_ACTIVE_64.len(), 64 * 64 * 4);
        assert_eq!(ICON_TEMPLATE_32.len(), 32 * 32 * 4);
    }
}
