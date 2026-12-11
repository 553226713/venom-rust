//! Storage and validation for editable show files.

mod assets;
mod storage;
mod validation;

pub(crate) use assets::check_asset;
pub use assets::{asset_path, check_assets, relink_asset, source_reference};
pub use storage::{create, load, save};
pub use validation::validate;

#[cfg(test)]
mod tests;
