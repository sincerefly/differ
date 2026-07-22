use std::collections::HashMap;
use std::path::Path;

use walkdir::WalkDir;

use crate::error::{DifferError, Result};
use crate::hash::{self, HashAlgorithm};
use crate::util;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectoryInfo {
    pub file_dict: HashMap<String, String>,
    pub dir_list: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanEntry {
    pub full_path: String,
    pub inner_path: String,
    pub is_dir: bool,
    pub hash: Option<String>,
}

pub fn scan_directory(base_dir: &Path, algorithm: HashAlgorithm) -> Result<DirectoryInfo> {
    util::validate_directory(base_dir)?;

    let base_dir_str = util::path_to_string(base_dir)?;
    let mut file_dict = HashMap::new();
    let mut dir_list = Vec::new();

    for entry in WalkDir::new(base_dir) {
        let entry = entry?;
        let entry_path = entry.path();
        let full_path = util::path_to_string(entry_path)?;
        let inner_path = Path::new(&full_path)
            .strip_prefix(base_dir)
            .map_err(|_| DifferError::StripPrefix {
                base: base_dir_str.clone(),
                path: full_path.clone(),
            })?
            .to_string_lossy()
            .into_owned();

        if entry_path.is_dir() {
            dir_list.push(inner_path);
        } else {
            let hash_str = hash::compute_file_hash(entry_path, &inner_path, algorithm)?;
            file_dict.insert(hash_str, inner_path);
        }
    }

    Ok(DirectoryInfo {
        file_dict,
        dir_list,
    })
}

pub fn scan_directory_entries(base_dir: &Path, algorithm: HashAlgorithm) -> Result<Vec<ScanEntry>> {
    util::validate_directory(base_dir)?;

    let base_dir_str = util::path_to_string(base_dir)?;
    let mut entries = Vec::new();

    for entry in WalkDir::new(base_dir) {
        let entry = entry?;
        let entry_path = entry.path();
        let full_path = util::path_to_string(entry_path)?;
        let inner_path = Path::new(&full_path)
            .strip_prefix(base_dir)
            .map_err(|_| DifferError::StripPrefix {
                base: base_dir_str.clone(),
                path: full_path.clone(),
            })?
            .to_string_lossy()
            .into_owned();

        if entry_path.is_dir() {
            entries.push(ScanEntry {
                full_path,
                inner_path,
                is_dir: true,
                hash: None,
            });
        } else {
            let hash_str = hash::compute_file_hash(entry_path, &inner_path, algorithm)?;
            entries.push(ScanEntry {
                full_path,
                inner_path,
                is_dir: false,
                hash: Some(hash_str),
            });
        }
    }

    Ok(entries)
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

        assert!(info.dir_list.contains(&String::new()));
        assert!(info.dir_list.contains(&"md".to_string()));
        assert_eq!(info.file_dict.len(), 2);
        assert!(info.file_dict.values().any(|path| path == "index.js"));
        assert!(info.file_dict.values().any(|path| path == "md/1.md"));
    }
}
