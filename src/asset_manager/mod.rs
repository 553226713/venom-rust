//! Asset Manager boundary for the media catalog, content verification, and delivery.
//!
//! The Director will select the asset set for each show revision and output node.
//! The Runner will prepare local media and report readiness for that revision.
//! The first distribution adapter will use Syncthing as described in the work plan.

mod archive;
pub use archive::archive_project;
mod catalog;
mod content_hash;
mod import;
mod publish;
mod storage;

pub use catalog::{AssetCatalog, AssetHealth, AssetStatus};
pub(crate) use content_hash::copy_with_hash;
pub use content_hash::{cache_filename, sha256};
pub use import::{AssetImporter, ImportEvent, ImportOutcome, ImportResult};
pub use publish::{AssetPublisher, Publication, PublicationIndex};
pub use storage::{ProjectAssetStore, StoredAsset};
