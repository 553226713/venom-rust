//! Storage and validation for editable show files.

mod assets;
mod storage;
mod validation;

pub(crate) use assets::check_asset;
pub use assets::{asset_path, check_assets, relink_asset, source_reference};
pub use storage::{create, load, save};
pub use storage::{export_preset, load_preset};
pub use validation::validate;
pub(crate) use validation::validate_preset;

#[cfg(test)]
mod tests;
