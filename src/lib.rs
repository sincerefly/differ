pub mod compress;
pub mod diff;
pub mod error;
pub mod hash;
pub mod scan;
pub mod util;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub use diff::{DiffEntry, PackageOutput};
pub use error::{DifferError, Result};
pub use hash::HashAlgorithm;
pub use scan::DirectoryInfo;

#[derive(Debug, Clone)]
pub struct Config {
    pub dirx: PathBuf,
    pub diry: PathBuf,
    pub algorithm: HashAlgorithm,
    pub output_dir: PathBuf,
    pub output_zip: PathBuf,
    pub info_file: PathBuf,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            dirx: PathBuf::new(),
            diry: PathBuf::new(),
            algorithm: HashAlgorithm::XxHash64,
            output_dir: PathBuf::from("__package"),
            output_zip: PathBuf::from("package.zip"),
            info_file: PathBuf::from("info.json"),
        }
    }
}

pub fn run(config: &Config) -> Result<Option<PackageOutput>> {
    let dirx_info = scan::scan_directory(&config.dirx, config.algorithm)?;
    let diry_info = scan::scan_directory(&config.diry, config.algorithm)?;
    let diff_entries = diff::diff_directory(&dirx_info, &diry_info);
    if diff_entries.is_empty() {
        return Ok(None);
    }

    let staging = StagingDir::create(&config.output_dir)?;
    let staging_path = config.output_dir.canonicalize()?;
    let zip_path = resolve_output(&config.output_zip)?;
    let info_path = resolve_output(&config.info_file)?;
    if zip_path.starts_with(&staging_path)
        || info_path.starts_with(&staging_path)
        || zip_path == info_path
    {
        return Err(DifferError::InvalidOutputPaths);
    }

    diff::collect_paths(
        diff_entries.iter().map(DiffEntry::path),
        &config.diry,
        &staging_path,
    )?;
    diff::create_package(&staging_path, &zip_path, zip::CompressionMethod::Deflated)?;
    let (package_hash, package_size) =
        diff::write_info_file(&zip_path, &info_path, config.algorithm)?;
    staging.close()?;

    Ok(Some(PackageOutput {
        diff_entries,
        package_zip: config.output_zip.clone(),
        info_file: config.info_file.clone(),
        package_hash,
        package_size,
    }))
}

fn parent_dir(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

fn resolve_output(path: &Path) -> Result<PathBuf> {
    match path.canonicalize() {
        Ok(resolved) => Ok(resolved),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let name = path.file_name().ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "expected an output filename")
            })?;
            Ok(parent_dir(path).canonicalize()?.join(name))
        }
        Err(error) => Err(error.into()),
    }
}

struct StagingDir<'a>(Option<&'a Path>);

impl<'a> StagingDir<'a> {
    fn create(path: &'a Path) -> Result<Self> {
        fs::create_dir_all(parent_dir(path))?;
        match fs::create_dir(path) {
            Ok(()) => Ok(Self(Some(path))),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                Err(DifferError::StagingExists(path.display().to_string()))
            }
            Err(error) => Err(error.into()),
        }
    }

    fn close(mut self) -> io::Result<()> {
        if let Some(path) = self.0.take() {
            fs::remove_dir_all(path)?;
        }
        Ok(())
    }
}

impl Drop for StagingDir<'_> {
    fn drop(&mut self) {
        if let Some(path) = self.0 {
            let _ = fs::remove_dir_all(path);
        }
    }
}

pub fn scan_with_entries(
    base_dir: &Path,
    algorithm: HashAlgorithm,
) -> Result<Vec<scan::ScanEntry>> {
    scan::scan_directory_entries(base_dir, algorithm)
}
