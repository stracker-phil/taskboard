//! A JSON file with its value in memory (Burrow's `json_store`): a change is saved before it takes effect, an
//! unchanged value is not saved, and `try_update` saves nothing when its change is refused.

pub use burrow_core::json_store::JsonStore;
