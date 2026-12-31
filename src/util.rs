use std::borrow::Cow;
use std::path::{Path, PathBuf};

use crate::error::{DifferError, Result};

/// Normalize a directory path by trimming trailing separators.
pub fn normalize_dir_path(path: &str) -> PathBuf {
    let trimmed = path.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() {
        PathBuf::from(path)
    } else {
        PathBuf::from(trimmed)
    }
}

pub fn validate_directory(path: &Path) -> Result<()> {
    match path.metadata() {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(DifferError::NotDirectory(path.display().to_string())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Err(DifferError::NotFound(path.display().to_string()))
        }
        Err(error) => Err(error.into()),
    }
}

pub(crate) fn relative_path<'a>(path: &'a Path, base: &Path) -> Result<Cow<'a, str>> {
    let relative = path
        .strip_prefix(base)
        .map_err(|_| DifferError::StripPrefix {
            base: base.display().to_string(),
            path: path.display().to_string(),
        })?;
    let relative = relative
        .to_str()
        .ok_or_else(|| DifferError::InvalidPath(path.display().to_string()))?;
    if cfg!(windows) && relative.contains('\\') {
        Ok(Cow::Owned(relative.replace('\\', "/")))
    } else {
        Ok(Cow::Borrowed(relative))
    }
}

pub fn path_to_string(path: &Path) -> crate::error::Result<String> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| crate::error::DifferError::InvalidPath(path.display().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_dir_path_trims_unix_separator() {
        assert_eq!(normalize_dir_path("test01/"), PathBuf::from("test01"));
    }

    #[test]
    fn normalize_dir_path_trims_windows_separator() {
        assert_eq!(normalize_dir_path("test01\\"), PathBuf::from("test01"));
    }

    #[test]
    fn normalize_dir_path_keeps_plain_path() {
        assert_eq!(normalize_dir_path("test01"), PathBuf::from("test01"));
    }
}
