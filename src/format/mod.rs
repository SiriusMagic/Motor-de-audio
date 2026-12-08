//! MPT4.5 file format specification and parsing

pub mod header;
pub mod metadata;
pub mod frame;

pub use header::FileHeader;
pub use metadata::Metadata;
pub use frame::Frame;

/// MPT4.5 file structure
pub struct MptFile {
    pub header: FileHeader,
    pub metadata: Metadata,
    pub frames: Vec<Frame>,
}

impl MptFile {
    /// Create new MPT file
    pub fn new(header: FileHeader, metadata: Metadata) -> Self {
        Self {
            header,
            metadata,
            frames: Vec::new(),
        }
    }

    /// Total duration in samples
    pub fn total_samples(&self) -> u32 {
        self.header.total_samples
    }
}
