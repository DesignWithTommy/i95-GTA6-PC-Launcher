//! A short, readable timeline beside each run log (`<log>.timeline.txt`), one
//! line per milestone: `[t=12.3 s] first present`. Milestones come from the
//! game's own stderr lines: a line carrying `TIMELINE: <text>` (the runtime's
//! tag for milestones without another line: title window, Tux screen, auto A
//! presses, the first pipeline, the movie closing, the loading screen, the
//! first gameplay frame) becomes `<text>`, and a few existing lines are read
//! directly (first PresentX, BinkOpen, watch-hang state, the fps every 30 s,
//! the exit). The time is the line's own `[t=…]` (seconds since the game
//! process started) where it has one, else the launcher's clock. Each text is
//! written once, except auto A presses, watch-hang changes and fps samples.
//! I95_TIMELINE=0 writes no timeline.









