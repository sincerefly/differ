use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::compress;
use crate::error::{DifferError, Result};
use crate::hash::{self, HashAlgorithm};
use crate::scan::DirectoryInfo;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffEntry {
    NewDir(String),
    NewFile { hash: String, path: String },
    UpdatedFile { hash: String, path: String },
}

pub fn diff_directory(dirx_info: &DirectoryInfo, diry_info: &DirectoryInfo) -> Vec<DiffEntry> {
    let mut entries = Vec::new();

    for inner_dirname in &diry_info.dir_list {
        if !dirx_info.dir_list.contains(inner_dirname) {
            entries.push(DiffEntry::NewDir(inner_dirname.clone()));
        }
    }

    for (key, value) in &diry_info.file_dict {
        let dirx_contains = dirx_info.file_dict.contains_key(key);
        let same_path = dirx_info
            .file_dict
            .get(key)
            .is_some_and(|existing| existing == value);

        if !(dirx_contains && same_path) {
            if dirx_contains {
                entries.push(DiffEntry::UpdatedFile {
                    hash: key.clone(),
                    path: value.clone(),
                });
            } else {
                entries.push(DiffEntry::NewFile {
                    hash: key.clone(),
                    path: value.clone(),
                });
            }
        }
    }

    entries
}

pub fn diff_paths(entries: &[DiffEntry]) -> Vec<String> {
    entries
        .iter()
        .map(|entry| match entry {
            DiffEntry::NewDir(path) | DiffEntry::NewFile { path, .. } => path.clone(),
            DiffEntry::UpdatedFile { path, .. } => path.clone(),
        })
        .collect()
}

pub fn collect_diff(diff_info: &[String], base_diry: &Path, outer_dir: &Path) -> Result<()> {
    for relative_path in diff_info {
        let output_path = outer_dir.join(relative_path);
        let source_path = base_diry.join(relative_path);

        if source_path.is_dir() {
            fs::create_dir_all(&output_path)?;
        } else {
            if let Some(parent_path) = output_path.parent()
                && !parent_path.exists()
            {
                fs::create_dir_all(parent_path)?;
            }
            fs::copy(&source_path, &output_path)?;
        }
    }

    Ok(())
}

pub fn create_package(
    outer_dir: &Path,
    outer_zip: &Path,
    method: zip::CompressionMethod,
) -> Result<()> {
    if !outer_dir.is_dir() {
        return Err(DifferError::NotDirectory(outer_dir.display().to_string()));
    }

    let file = File::create(outer_zip)?;
    let walkdir = WalkDir::new(outer_dir);
    let it = walkdir.into_iter();

    compress::zip_dir(&mut it.filter_map(|e| e.ok()), outer_dir, file, method)?;
    Ok(())
}

pub fn create_info_file(
    outer_zip: &Path,
    info_file: &Path,
    algorithm: HashAlgorithm,
) -> Result<()> {
    let buffer = fs::read(outer_zip)?;
    let hash_value = hash::compute_buffer_hash(&buffer, algorithm);
    let file_size = fs::metadata(outer_zip)?.len();

    let info = serde_json::json!({
        "hash": hash_value,
        "hash_algorithm": algorithm.name(),
        "size": file_size,
    });

    let mut output = File::create(info_file)?;
    output.write_all(info.to_string().as_bytes())?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct PackageOutput {
    pub diff_entries: Vec<DiffEntry>,
    pub package_zip: PathBuf,
    pub info_file: PathBuf,
    pub package_hash: String,
    pub package_size: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::DirectoryInfo;

    fn dir_info(dirs: &[&str], files: &[(&str, &str)]) -> DirectoryInfo {
        DirectoryInfo {
            dir_list: dirs.iter().map(|dir| (*dir).to_string()).collect(),
            file_dict: files
                .iter()
                .map(|(hash, path)| ((*hash).to_string(), (*path).to_string()))
                .collect(),
        }
    }

    #[test]
    fn diff_directory_detects_new_dir_and_file() {
        let dirx = dir_info(&[""], &[("hash-a", "index.js")]);
        let diry = dir_info(
            &["", "images"],
            &[("hash-a", "index.js"), ("hash-b", "images/new.jpg")],
        );

        let diff = diff_directory(&dirx, &diry);

        assert!(diff.contains(&DiffEntry::NewDir("images".to_string())));
        assert!(diff.contains(&DiffEntry::NewFile {
            hash: "hash-b".to_string(),
            path: "images/new.jpg".to_string(),
        }));
    }

    #[test]
    fn diff_directory_skips_unchanged_files() {
        let dirx = dir_info(&[""], &[("hash-a", "index.js")]);
        let diry = dir_info(&[""], &[("hash-a", "index.js")]);

        assert!(diff_directory(&dirx, &diry).is_empty());
    }

    #[test]
    fn diff_directory_detects_updated_file() {
        let dirx = dir_info(&[""], &[("hash-old", "index.js")]);
        let diry = dir_info(&[""], &[("hash-new", "index.js")]);

        assert_eq!(
            diff_directory(&dirx, &diry),
            vec![DiffEntry::NewFile {
                hash: "hash-new".to_string(),
                path: "index.js".to_string(),
            }]
        );
    }

    #[test]
    fn collect_diff_copies_files_and_creates_dirs() {
        let base = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();

        fs::create_dir_all(base.path().join("md")).unwrap();
        fs::write(base.path().join("index.js"), b"hello").unwrap();
        fs::write(base.path().join("md/4.md"), b"new").unwrap();

        collect_diff(
            &[
                "md".to_string(),
                "index.js".to_string(),
                "md/4.md".to_string(),
            ],
            base.path(),
            output.path(),
        )
        .unwrap();

        assert!(output.path().join("md").is_dir());
        assert_eq!(
            fs::read_to_string(output.path().join("index.js")).unwrap(),
            "hello"
        );
        assert_eq!(
            fs::read_to_string(output.path().join("md/4.md")).unwrap(),
            "new"
        );
    }
}
