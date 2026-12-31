use thiserror::Error;

#[derive(Debug, Error)]
pub enum DifferError {
    #[error("path is not a directory: {0}")]
    NotDirectory(String),

    #[error("path does not exist: {0}")]
    NotFound(String),

    #[error("invalid path encoding: {0}")]
    InvalidPath(String),

    #[error("unsupported file type: {0}")]
    UnsupportedFileType(String),

    #[error("staging directory already exists: {0}")]
    StagingExists(String),

    #[error("package and metadata must be distinct files outside the staging directory")]
    InvalidOutputPaths,

    #[error("failed to strip prefix {base} from {path}")]
    StripPrefix { base: String, path: String },

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("zip error: {0}")]
    Zip(#[from] zip::result::ZipError),

    #[error("walkdir error: {0}")]
    WalkDir(#[from] walkdir::Error),
}

pub type Result<T> = std::result::Result<T, DifferError>;
