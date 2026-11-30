//! Lighter graphics settings before each run (LMIII progress notes §27, the
//! idea of their apply-settings.ps1). The title writes its own settings back to
//! `settings.xml` in its persistent local storage when it exits, which puts
//! 3840x2160, ray-traced dynamic shadows, motion blur, SSR water reflections
//! and particle shadows back on. Each of those multiplies the pipelines the
//! title creates and the video memory it uses. Before each run the launcher
//! sets them to 1920x1080 and off. I95_SAFE_SETTINGS=0 keeps the
//! user's own settings.
