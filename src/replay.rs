//! `i95 replay-shaders <capture dir> [--xshader <exe>] [--against <capture dir>]`:
//! translate every shader a captured frame bound (TUXBOX_CAPTURE_FRAME's
//! pipelines.jsonl), offline, with xshader and dxc, and diff the outcomes
//! against the previous replay of that capture (or `--against` another).
//! Translator fixes iterate in seconds; a run only confirms them.
//!
//! Each shader's DXBC comes from the shader cache's request archive
//! (%TEMP%\tuxbox_shader_cache\requests\<sha256>.dxbc) or its refusal corpus
//! (runtime\refused). Results go to <capture>/replay/: <key>.hlsl and
//! replay.jsonl with one line per shader (outcome, reason, HLSL digest, the
//! frame's ran/dropped counts of the pipelines using it). The previous
//! replay.jsonl is kept as replay.prev.jsonl. I95_REPLAY_DXC=0 stops
//! after xshader; I95_REPLAY_JOBS sets the worker count.












