use std::path::{Path, PathBuf};

/// Normalize a directory path by trimming trailing separators.
pub fn normalize_dir_path(path: &str) -> PathBuf {
    let trimmed = path.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() {
        PathBuf::from(path)
    } else {
        PathBuf::from(trimmed)
    }
}

pub fn validate_directory(path: &Path) -> crate::error::Result<()> {
    if !path.exists() {
        return Err(crate::error::DifferError::NotFound(
            path.display().to_string(),
        ));
    }
    if !path.is_dir() {
        return Err(crate::error::DifferError::NotDirectory(
            path.display().to_string(),
        ));
    }
    Ok(())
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
