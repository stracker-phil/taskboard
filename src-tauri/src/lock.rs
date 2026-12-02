//! Lock access that survives poisoning (Burrow's `lock`): panics unwind (ADR 0005), so a panic while a
//! guard is held must not break every later access.

pub use burrow_core::lock::*;
