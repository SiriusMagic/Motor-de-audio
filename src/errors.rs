//! Tipos de error para el motor MMPT

use std::fmt;
use std::io;

/// Error types para operaciones MMPT
#[derive(Debug)]
pub enum Error {
    /// Error de I/O del archivo
    Io(io::Error),
    /// Magic number inválido (esperado "MMPT")
    InvalidMagic,
    /// Versión de formato no soportada
    UnsupportedVersion(u8),
    /// Modo de compresión inválido
    InvalidCompressionMode(u8),
    /// CRC32 mismatch (data corrupted)
    CrcMismatch,
    /// Header incompleto o truncado
    TruncatedHeader,
    /// Offset de módulo inválido
    InvalidModuleOffset,
    /// Formato de módulo inválido
    InvalidModuleFormat,
    /// Buffer insuficiente
    BufferTooSmall,
    /// Datos inválidos/malformados
    InvalidData(String),
    /// Codec error
    CodecError(String),
    /// Módulo no encontrado
    ModuleNotFound,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "IO error: {}", e),
            Error::InvalidMagic => write!(f, "Invalid magic number (expected 'MMPT')"),
            Error::UnsupportedVersion(v) => write!(f, "Unsupported format version: {}", v),
            Error::InvalidCompressionMode(m) => write!(f, "Invalid compression mode: {}", m),
            Error::CrcMismatch => write!(f, "CRC32 checksum mismatch (data corrupted)"),
            Error::TruncatedHeader => write!(f, "Header truncated or incomplete"),
            Error::InvalidModuleOffset => write!(f, "Invalid module offset"),
            Error::InvalidModuleFormat => write!(f, "Invalid module format"),
            Error::BufferTooSmall => write!(f, "Buffer too small for operation"),
            Error::InvalidData(s) => write!(f, "Invalid data: {}", s),
            Error::CodecError(s) => write!(f, "Codec error: {}", s),
            Error::ModuleNotFound => write!(f, "Module not found in file"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

/// Result type para operaciones MMPT
pub type Result<T> = std::result::Result<T, Error>;
