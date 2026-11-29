//! xshader in-process: the shader compiler's cdylib (tuxbox_xshader.dll, its
//! lib.rs `tuxbox_xshader_translate`), built beside xshader.exe from the same
//! tree, is loaded once and called on the worker threads instead of starting
//! one xshader process per program (about 1 s a program per worker: the
//! 383176f prewarm took 97.7 s with 2 of 1338 programs through dxc).
//! The VIctory prewarm translates in-process the same way (apps/victory/src/
//! translate.rs:340-372, victory_shader::emit). A panic in the translator, or
//! no DLL, falls back to the xshader process. I95_XSHADER_INPROC=0 off.









