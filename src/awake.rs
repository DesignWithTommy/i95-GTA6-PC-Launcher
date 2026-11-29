//! The displays stay on while the game runs.
//!
//! Cause (test121-130): with every monitor powered off, DWM paces flip-model
//! presents from a slow fallback clock (about 10 Hz). DXGI Present then
//! blocks ~92 ms, the GPU sits idle behind it, and the Bink loading movie
//! breaks up. test130, with the monitors woken, presented in ~4 ms. The user
//! watches over the feed while away, so the launcher must keep them on:
//!
//! - While the game runs, the launcher's main thread holds
//!   ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED, as a game or video
//!   player does, and releases it when the game exits (I95_KEEP_AWAKE=0
//!   off). That keeps an awake display on but does not wake one already off
//!   (test128).
//! - So the console display state is watched too (GUID_CONSOLE_DISPLAY_STATE):
//!   when it is off at launch or turns off during the run, one zero-delta
//!   mouse input wakes it (I95_WAKE_DISPLAY=0 off). Both are logged.








