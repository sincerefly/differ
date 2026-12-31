use std::fs::{self, File};
use std::io::{self, Write};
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

impl DiffEntry {
    pub fn path(&self) -> &str {
        match self {
            Self::NewDir(path) | Self::NewFile { path, .. } | Self::UpdatedFile { path, .. } => {
                path
            }
        }
    }
}

pub fn diff_directory(dirx_info: &DirectoryInfo, diry_info: &DirectoryInfo) -> Vec<DiffEntry> {
    let mut entries: Vec<_> = diry_info
        .directories
        .difference(&dirx_info.directories)
        .map(|path| DiffEntry::NewDir(path.clone()))
        .collect();

    for (path, hash) in &diry_info.files {
        match dirx_info.files.get(path) {
            Some(old_hash) if old_hash == hash => {}
            Some(_) => entries.push(DiffEntry::UpdatedFile {
                hash: hash.clone(),
                path: path.clone(),
            }),
            None => entries.push(DiffEntry::NewFile {
                hash: hash.clone(),
                path: path.clone(),
            }),
        }
    }

    entries.sort_unstable_by(|a, b| a.path().cmp(b.path()));
    entries
}

pub fn diff_paths(entries: &[DiffEntry]) -> Vec<String> {
    entries
        .iter()
        .map(|entry| entry.path().to_owned())
        .collect()
}

pub fn collect_diff(diff_info: &[String], base_diry: &Path, outer_dir: &Path) -> Result<()> {
    collect_paths(diff_info.iter().map(String::as_str), base_diry, outer_dir)
}

pub(crate) fn collect_paths<'a>(
    paths: impl IntoIterator<Item = &'a str>,
    base: &Path,
    staging: &Path,
) -> Result<()> {
    for path in paths {
        let target = staging.join(path);
        let source = base.join(path);
        let kind = source.symlink_metadata()?.file_type();
        if kind.is_dir() {
            fs::create_dir_all(&target)?;
        } else if kind.is_file() {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&source, &target)?;
        } else {
            return Err(DifferError::UnsupportedFileType(
                source.display().to_string(),
            ));
        }
    }
    Ok(())
}

pub fn create_package(
    outer_dir: &Path,
    outer_zip: &Path,
    method: zip::CompressionMethod,
) -> Result<()> {
    crate::util::validate_directory(outer_dir)?;
    let file = File::create(outer_zip)?;
    let entries = WalkDir::new(outer_dir).sort_by_file_name();
    compress::zip_dir(entries, outer_dir, file, method)
}

pub fn create_info_file(
    outer_zip: &Path,
    info_file: &Path,
    algorithm: HashAlgorithm,
) -> Result<()> {
    write_info_file(outer_zip, info_file, algorithm)?;
    Ok(())
}

pub(crate) fn write_info_file(
    outer_zip: &Path,
    info_file: &Path,
    algorithm: HashAlgorithm,
) -> Result<(String, u64)> {
    let (hash, size) = hash::package_hash(outer_zip, algorithm)?;
    let mut output = io::BufWriter::new(File::create(info_file)?);
    serde_json::to_writer(
        &mut output,
        &serde_json::json!({"hash": hash, "hash_algorithm": algorithm.name(), "size": size}),
    )
    .map_err(io::Error::other)?;
    output.flush()?;
    Ok((hash, size))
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
            directories: dirs.iter().map(|dir| (*dir).to_string()).collect(),
            files: files
                .iter()
                .map(|(path, hash)| ((*path).to_string(), (*hash).to_string()))
                .collect(),
        }
    }

    #[test]
    fn diff_directory_detects_new_dir_and_file() {
        let dirx = dir_info(&[], &[("index.js", "hash-a")]);
        let diry = dir_info(
            &["images"],
            &[("index.js", "hash-a"), ("images/new.jpg", "hash-a")],
        );

        assert_eq!(
            diff_directory(&dirx, &diry),
            [
                DiffEntry::NewDir("images".into()),
                DiffEntry::NewFile {
                    hash: "hash-a".into(),
                    path: "images/new.jpg".into()
                },
            ]
        );
    }

    #[test]
    fn diff_directory_skips_unchanged_files() {
        let dirx = dir_info(&[], &[("index.js", "hash-a"), ("removed.txt", "hash-b")]);
        let diry = dir_info(&[], &[("index.js", "hash-a")]);

        assert!(diff_directory(&dirx, &diry).is_empty());
    }

    #[test]
    fn diff_directory_detects_updated_file() {
        let dirx = dir_info(&[], &[("index.js", "hash-old")]);
        let diry = dir_info(&[], &[("index.js", "hash-new")]);

        assert_eq!(
            diff_directory(&dirx, &diry),
            vec![DiffEntry::UpdatedFile {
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
