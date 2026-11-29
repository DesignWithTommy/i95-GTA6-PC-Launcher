//! `--watch-hang SPEC` (I95_WATCH_HANG): samples title globals every
//! 100 ms from outside the game process and logs them as they change, and a
//! watched value that stands still for 5, 15 and 25 s. Ported from five-star
//! FiveStar.Loader/Diagnostics/GameHangWatch.cs (45f5ca8, GPL-3.0-or-later,
//! with credit): the same poll, change log and stall ladder, read with
//! ReadProcessMemory instead of in-process, and with the addresses given
//! rather than built in (five-star's are for the PC 1.0.2.1 exe). Thread
//! stacks and fence-wait registers stay with the runtime's own hang dump.
//!
//! SPEC is a comma list of `RVA[:size][=name]`: RVA is hex from the game
//! module's base (game+0x...), size 1, 2, 4 or 8 bytes (default 8), e.g.
//! `--watch-hang 0x71b6338:8=heartbeat*,0x71273b0:2=state`. A name ending in
//! `*` is a heartbeat: only its stalls are logged, not each move.





