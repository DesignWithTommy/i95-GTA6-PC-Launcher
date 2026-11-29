//! Lighter graphics settings before each run (LMIII progress notes §27, the
//! idea of their apply-settings.ps1). The title writes its own settings back to
//! `settings.xml` in its persistent local storage when it exits, which puts
//! 3840x2160, ray-traced dynamic shadows, motion blur, SSR water reflections
//! and particle shadows back on. Each of those multiplies the pipelines the
//! title creates and the video memory it uses. Before each run the launcher
//! sets them to 1920x1080 and off. I95_SAFE_SETTINGS=0 keeps the
//! user's own settings.





#[cfg(test)]
mod tests {
    #[test]
    fn sets_only_differing_values() {
        let mut text = String::from(r#"<a value="1" /><resolutionFullscreen><width value="3840" /><height value="2160" />"#);
        assert_eq!(super::set(&mut text, 0, "a", "1"), None);
        let at = text.find("<resolutionFullscreen>").unwrap();
        assert_eq!(super::set(&mut text, at, "width", "1920").as_deref(), Some("3840"));
        assert!(text.contains(r#"<width value="1920" />"#));
    }
}
