//! Asset Manager boundary for the media catalog, content verification, and delivery.
//!
//! The Director will select the asset set for each show revision and output node.
//! The Runner will prepare local media and report readiness for that revision.
//! The first distribution adapter will use Syncthing as described in the work plan.

mod content_hash;

pub(crate) use content_hash::{cache_filename, sha256};
