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

    /// The page names its images and fonts in its HTML, CSS and script; a renamed or deleted file
    /// would only show up as a missing picture in the running app.
    #[test]
    fn every_asset_the_page_uses_is_built_in() {
        let page: String = ["/", "/app.css", "/app.js"]
            .iter()
            .map(|f| std::str::from_utf8(get(f).unwrap().0).unwrap())
            .collect();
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

    fn page() -> &'static str {
        std::str::from_utf8(get("/").unwrap().0).unwrap()
    }

    #[test]
    fn the_page_has_a_strict_content_security_policy() {
        let html = page();
        let start = html
            .find(r#"http-equiv="Content-Security-Policy" content=""#)
            .expect("a CSP meta tag");
        let csp = html[start..].split('"').nth(3).unwrap();
        assert!(csp.starts_with("default-src 'none';"), "{csp}");
        assert!(
            !csp.contains("unsafe-inline") && !csp.contains("unsafe-eval"),
            "{csp}"
        );
        assert!(!csp.contains('*') && !csp.contains("http:") && !csp.contains("https:"));
    }

    /// The CSP blocks inline code and styles, so the page must not rely on them.
    #[test]
    fn the_page_has_no_inline_scripts_styles_or_handlers() {
        let html = page();
        assert!(!html.contains("<style"));
        assert!(!html.contains(" style="));
        assert!(html.contains(r#"<script src="app.js"></script>"#));
        assert_eq!(html.matches("<script").count(), 1);
        let lower = html.to_ascii_lowercase();
        let handler = lower
            .split(|c: char| c.is_whitespace())
            .find(|w| w.starts_with("on") && w.contains('='));
        assert_eq!(handler, None);
    }

    #[test]
    fn serves_the_script_and_styles() {
        assert_eq!(get("/app.js").unwrap().1, "text/javascript");
        assert_eq!(get("/app.css").unwrap().1, "text/css");
    }

    #[test]
    fn icons_have_the_right_size() {
        assert_eq!(ICON_ACTIVE_32.len(), 32 * 32 * 4);
        assert_eq!(ICON_PAUSED_32.len(), 32 * 32 * 4);
        assert_eq!(ICON_ACTIVE_64.len(), 64 * 64 * 4);
        assert_eq!(ICON_TEMPLATE_32.len(), 32 * 32 * 4);
    }
}
