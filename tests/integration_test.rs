use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

use differ::{Config, DiffEntry, DifferError, HashAlgorithm, run};
use zip::ZipArchive;

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(name)
}

#[test]
fn test01_to_test02_produces_expected_diff() {
    let output_dir = tempfile::tempdir().unwrap();
    let output_zip = output_dir.path().join("package.zip");
    let info_file = output_dir.path().join("info.json");
    let staging_dir = output_dir.path().join("__package");

    let config = Config {
        dirx: fixture_path("test01"),
        diry: fixture_path("test02"),
        algorithm: HashAlgorithm::XxHash64,
        output_dir: staging_dir,
        output_zip: output_zip.clone(),
        info_file: info_file.clone(),
    };

    let result = run(&config)
        .expect("run should succeed")
        .expect("diff should exist");
    assert!(result.diff_entries.iter().any(|entry| matches!(
        entry, DiffEntry::UpdatedFile { path, .. } if path == "index.js"
    )));

    let info: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&info_file).unwrap()).unwrap();
    assert_eq!(info["hash_algorithm"], "xxhash64");
    assert_eq!(info["hash"], result.package_hash);
    assert_eq!(info["size"].as_u64(), Some(result.package_size));

    let zip_file = fs::File::open(&output_zip).unwrap();
    let mut archive = ZipArchive::new(zip_file).unwrap();
    assert_eq!(archive.len(), 3);
    for path in ["images/1358088901064.jpg", "index.js", "md/4.md"] {
        let mut contents = Vec::new();
        archive
            .by_name(path)
            .unwrap()
            .read_to_end(&mut contents)
            .unwrap();
        assert_eq!(
            contents,
            fs::read(fixture_path("test02").join(path)).unwrap()
        );
    }
    let bytes = fs::read(&output_zip).unwrap();
    assert_eq!(
        result.package_hash,
        differ::hash::compute_buffer_hash(&bytes, config.algorithm)
    );
    assert_eq!(result.package_size, bytes.len() as u64);
    assert!(!config.output_dir.exists());
}

#[test]
fn identical_directories_produce_no_package() {
    let output_dir = tempfile::tempdir().unwrap();

    let config = Config {
        dirx: fixture_path("test01"),
        diry: fixture_path("test01"),
        algorithm: HashAlgorithm::XxHash64,
        output_dir: output_dir.path().join("__package"),
        output_zip: output_dir.path().join("package.zip"),
        info_file: output_dir.path().join("info.json"),
    };

    let result = run(&config).expect("run should succeed");
    assert!(result.is_none());
    assert!(!output_dir.path().join("package.zip").exists());
}

fn sample_config(root: &Path) -> Config {
    let dirx = root.join("old");
    let diry = root.join("new");
    fs::create_dir(&dirx).unwrap();
    fs::create_dir(&diry).unwrap();
    fs::write(diry.join("added.txt"), b"new").unwrap();

    Config {
        dirx,
        diry,
        output_dir: root.join("staging"),
        output_zip: root.join("package.zip"),
        info_file: root.join("info.json"),
        ..Config::default()
    }
}

#[test]
fn archives_empty_directories_and_is_reproducible() {
    let root = tempfile::tempdir().unwrap();
    let config = sample_config(root.path());
    fs::create_dir_all(config.diry.join("empty/nested")).unwrap();

    run(&config).unwrap().unwrap();
    let first = fs::read(&config.output_zip).unwrap();
    let mut archive = ZipArchive::new(std::io::Cursor::new(&first)).unwrap();
    assert!(archive.by_name("empty/nested/").unwrap().is_dir());

    run(&config).unwrap().unwrap();
    assert_eq!(first, fs::read(config.output_zip).unwrap());
}

#[test]
fn rejects_existing_staging_without_touching_its_contents() {
    let root = tempfile::tempdir().unwrap();
    let config = sample_config(root.path());
    fs::create_dir(&config.output_dir).unwrap();
    let marker = config.output_dir.join("keep.txt");
    fs::write(&marker, b"keep").unwrap();

    assert!(matches!(run(&config), Err(DifferError::StagingExists(_))));
    assert_eq!(fs::read(marker).unwrap(), b"keep");
    assert!(!config.output_zip.exists());
}

#[test]
fn removes_owned_staging_if_zip_cannot_be_created() {
    let root = tempfile::tempdir().unwrap();
    let config = sample_config(root.path());
    fs::create_dir(&config.output_zip).unwrap();

    assert!(matches!(run(&config), Err(DifferError::Io(_))));
    assert!(!config.output_dir.exists());
    assert!(config.output_zip.is_dir());
    assert!(!config.info_file.exists());
}

#[test]
fn refuses_to_write_metadata_over_archive_or_inside_staging() {
    let root = tempfile::tempdir().unwrap();
    let mut config = sample_config(root.path());
    for path in [
        config.output_zip.clone(),
        config.output_dir.join("info.json"),
    ] {
        config.info_file = path;
        assert!(matches!(run(&config), Err(DifferError::InvalidOutputPaths)));
        assert!(!config.output_dir.exists());
        assert!(!config.output_zip.exists());
    }
}

#[test]
fn cli_packages_with_md5_and_custom_paths() {
    let root = tempfile::tempdir().unwrap();
    let config = sample_config(root.path());
    let output = Command::new(env!("CARGO_BIN_EXE_differ"))
        .current_dir(root.path())
        .args(["old", "new", "--hash", "md5", "--output-dir", "staging"])
        .args(["--output-zip", "delta.zip", "--info-file", "delta.json"])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let info: serde_json::Value =
        serde_json::from_slice(&fs::read(root.path().join("delta.json")).unwrap()).unwrap();
    let archive = fs::read(root.path().join("delta.zip")).unwrap();
    assert_eq!(info["hash_algorithm"], "md5");
    assert_eq!(info["hash"], format!("{:x}", md5::compute(&archive)));
    assert!(!config.output_dir.exists());
}

#[test]
fn cli_reports_missing_option_value() {
    let output = Command::new(env!("CARGO_BIN_EXE_differ"))
        .args(["old", "new", "--hash", "--info-file", "metadata.json"])
        .output()
        .unwrap();

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--hash requires a value"));
}
