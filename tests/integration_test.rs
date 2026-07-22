use std::fs;
use std::path::PathBuf;

use differ::{Config, HashAlgorithm, run};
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
    let diff_paths: Vec<String> = result
        .diff_entries
        .iter()
        .map(|entry| match entry {
            differ::DiffEntry::NewDir(path) => path.clone(),
            differ::DiffEntry::NewFile { path, .. } => path.clone(),
            differ::DiffEntry::UpdatedFile { path, .. } => path.clone(),
        })
        .collect();

    assert!(diff_paths.contains(&"index.js".to_string()));
    assert!(diff_paths.contains(&"md/4.md".to_string()));
    assert!(diff_paths.contains(&"images/1358088901064.jpg".to_string()));

    let info: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&info_file).unwrap()).unwrap();
    assert_eq!(info["hash_algorithm"], "xxhash64");
    assert_eq!(info["hash"], result.package_hash);
    assert_eq!(info["size"].as_u64(), Some(result.package_size));

    let zip_file = fs::File::open(&output_zip).unwrap();
    let mut archive = ZipArchive::new(zip_file).unwrap();
    assert_eq!(archive.len(), 3);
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
