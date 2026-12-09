//! Storage layer: Container-agnostic modular media versioning
//! Supports FLAC (audio) and MKV (video+audio) with zero-copy metadata injection

pub mod flac_handler;
pub mod mkv_handler;
pub mod metadata;
pub mod versioning;

pub use flac_handler::FlacContainer;
pub use mkv_handler::MkvContainer;
pub use metadata::MetadataBlock;
pub use versioning::{VersionedMedia, Commit, Delta};

/// Container type for media storage
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContainerType {
    Flac,
    Mkv,
}

/// Generic container interface
pub trait MediaContainer {
    fn container_type(&self) -> ContainerType;
    fn inject_metadata(&mut self, block: MetadataBlock) -> Result<(), String>;
    fn read_metadata(&self, block_id: u32) -> Result<Option<MetadataBlock>, String>;
    fn zero_copy_write(&mut self) -> Result<(), String>;
}
