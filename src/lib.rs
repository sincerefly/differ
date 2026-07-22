pub mod compress;
pub mod diff;
pub mod error;
pub mod hash;
pub mod scan;
pub mod util;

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
    util::validate_directory(&config.dirx)?;
    util::validate_directory(&config.diry)?;

    let dirx_info = scan::scan_directory(&config.dirx, config.algorithm)?;
    let diry_info = scan::scan_directory(&config.diry, config.algorithm)?;
    let diff_entries = diff::diff_directory(&dirx_info, &diry_info);

    if diff_entries.is_empty() {
        return Ok(None);
    }

    let diff_paths = diff::diff_paths(&diff_entries);
    diff::collect_diff(&diff_paths, &config.diry, &config.output_dir)?;
    diff::create_package(
        &config.output_dir,
        &config.output_zip,
        zip::CompressionMethod::Deflated,
    )?;

    diff::create_info_file(&config.output_zip, &config.info_file, config.algorithm)?;

    let buffer = std::fs::read(&config.output_zip)?;
    let package_hash = hash::compute_buffer_hash(&buffer, config.algorithm);
    let package_size = std::fs::metadata(&config.output_zip)?.len();

    if config.output_dir.exists() {
        std::fs::remove_dir_all(&config.output_dir)?;
    }

    Ok(Some(PackageOutput {
        diff_entries,
        package_zip: config.output_zip.clone(),
        info_file: config.info_file.clone(),
        package_hash,
        package_size,
    }))
}

pub fn scan_with_entries(
    base_dir: &Path,
    algorithm: HashAlgorithm,
) -> Result<Vec<scan::ScanEntry>> {
    scan::scan_directory_entries(base_dir, algorithm)
}
