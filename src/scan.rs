use std::collections::{HashMap, HashSet};
use std::path::Path;

use walkdir::WalkDir;

use crate::error::{DifferError, Result};
use crate::hash::{self, HashAlgorithm};
use crate::util;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectoryInfo {
    /// File hashes keyed by relative path.
    pub files: HashMap<String, String>,
    pub directories: HashSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanEntry {
    pub full_path: String,
    pub inner_path: String,
    pub is_dir: bool,
    pub hash: Option<String>,
}

pub fn scan_directory(base_dir: &Path, algorithm: HashAlgorithm) -> Result<DirectoryInfo> {
    let mut files = HashMap::new();
    let mut directories = HashSet::new();

    visit_entries(base_dir, algorithm, |_, path, hash| {
        if let Some(hash) = hash {
            files.insert(path, hash);
        } else {
            directories.insert(path);
        }
        Ok(())
    })?;

    Ok(DirectoryInfo { files, directories })
}

pub fn scan_directory_entries(base_dir: &Path, algorithm: HashAlgorithm) -> Result<Vec<ScanEntry>> {
    let mut entries = Vec::new();
    visit_entries(base_dir, algorithm, |full_path, inner_path, hash| {
        entries.push(ScanEntry {
            full_path: util::path_to_string(full_path)?,
            inner_path,
            is_dir: hash.is_none(),
            hash,
        });
        Ok(())
    })?;
    Ok(entries)
}

fn visit_entries(
    base: &Path,
    algorithm: HashAlgorithm,
    mut visit: impl FnMut(&Path, String, Option<String>) -> Result<()>,
) -> Result<()> {
    util::validate_directory(base)?;
    for entry in WalkDir::new(base) {
        let entry = entry?;
        let path = entry.path();
        let relative = util::relative_path(path, base)?;
        let kind = entry.file_type();
        let hash = if kind.is_file() {
            Some(hash::compute_file_hash(path, &relative, algorithm)?)
        } else if kind.is_dir() {
            None
        } else {
            return Err(DifferError::UnsupportedFileType(path.display().to_string()));
        };
        visit(path, relative.into_owned(), hash)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn scan_directory_collects_files_and_dirs() {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join("md")).unwrap();
        fs::write(dir.path().join("index.js"), b"hello").unwrap();
        fs::write(dir.path().join("md/1.md"), b"# title").unwrap();

        let info = scan_directory(dir.path(), HashAlgorithm::XxHash64).unwrap();

        assert!(info.directories.contains("md"));
        assert_eq!(info.files.len(), 2);
        assert_eq!(
            info.files["md/1.md"],
            hash::compute_content_hash(b"# title", "md/1.md", HashAlgorithm::XxHash64)
        );
    }

    #[cfg(unix)]
    #[test]
    fn scan_rejects_symlink_entries() {
        let dir = tempdir().unwrap();
        std::os::unix::fs::symlink("missing", dir.path().join("link")).unwrap();
        assert!(matches!(
            scan_directory(dir.path(), HashAlgorithm::XxHash64),
            Err(DifferError::UnsupportedFileType(_))
        ));
    }
}
