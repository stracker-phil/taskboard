//! One private JSON file on disk (Burrow's `json_file` and `fs`): atomic saves, defaults when missing,
//! corrupt files moved aside. A `SaveError` becomes an `AppError` through `From`.

pub use burrow_core::fs::create_private_dir;
pub use burrow_core::json_file::{JsonFile, SaveError};
