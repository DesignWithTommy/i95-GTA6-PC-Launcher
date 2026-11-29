//! TB_ZTRX_SHADER (default on, =0 only our translator): a plain shader request
//! goes to the leaders' translator first (vendor/ztrx/victory-shader, copied
//! unmodified from VItoriaBr a93b052, the ztrx line, GPL-3.0-or-later, credit to
//! its authors). It writes SM 6.6 DXIL itself from structured control flow
//! (per-lane booleans, proven EXEC guards, its own fold/reuse/dead passes), so
//! no HLSL, no dxc and none of our flag dispatch that made the 4-4.5 MiB -O0
//! programs. What it refuses goes on to our HLSL + dxc path.
//!
//! Its binding ABI (victory-shader emit/mod.rs, module notes) is not ours: the
//! runtime binds such a program by `<key>.ztrx` beside `<key>.cso`, in the format
//! d3d12's ztrx_root::parse_sidecar reads (UTF-8, one item per line, fields
//! split by whitespace, unknown lines skipped), straight from HostShader:
//!   ztrx 1
//!   user <index> <slot> <root> <dword>      root: c Constants, d Descriptor, t Table,
//!                                          i ImmediateSampler, r ResourceHeap, s SamplerHeap, o<kind> Other
//!   sampler <filter> <u> <v> <w> <mip_lod_bias> <max_anisotropy> <comparison> <border> <min_lod> <max_lod>
//!                                          one per static sampler, in s<n> order
//!   cbv <slot> / srv <slot> / uav <slot>
//!   view <table_slot> <constant_slot> <constant_dword> <byte_offset> <shift>



