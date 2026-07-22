use std::fs::File;
use std::hash::Hasher;
use std::io::Read;
use std::path::Path;

use twox_hash::XxHash64;

use crate::error::Result;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HashAlgorithm {
    Md5,
    XxHash64,
}

impl HashAlgorithm {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "md5" => Some(HashAlgorithm::Md5),
            "xxhash" | "xxhash64" => Some(HashAlgorithm::XxHash64),
            _ => None,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            HashAlgorithm::Md5 => "md5",
            HashAlgorithm::XxHash64 => "xxhash64",
        }
    }
}

pub fn compute_file_hash(
    file_path: &Path,
    inner_path: &str,
    algorithm: HashAlgorithm,
) -> Result<String> {
    let mut buffer = Vec::new();
    File::open(file_path)?.read_to_end(&mut buffer)?;
    Ok(compute_content_hash(&buffer, inner_path, algorithm))
}

pub fn compute_content_hash(buffer: &[u8], inner_path: &str, algorithm: HashAlgorithm) -> String {
    match algorithm {
        HashAlgorithm::Md5 => {
            let digest = md5::compute(buffer);
            let file_hash = format!("{:x}", digest);
            let combined = (file_hash + inner_path).into_bytes();
            let id_digest = md5::compute(&combined);
            format!("{:x}", id_digest)
        }
        HashAlgorithm::XxHash64 => {
            let mut hasher = XxHash64::default();
            hasher.write(buffer);
            let file_hash = hasher.finish();

            let mut id_hasher = XxHash64::default();
            id_hasher.write(&file_hash.to_le_bytes());
            id_hasher.write(inner_path.as_bytes());

            format!("{:016x}", id_hasher.finish())
        }
    }
}

pub fn compute_buffer_hash(buffer: &[u8], algorithm: HashAlgorithm) -> String {
    match algorithm {
        HashAlgorithm::Md5 => {
            let digest = md5::compute(buffer);
            format!("{:x}", digest)
        }
        HashAlgorithm::XxHash64 => {
            let mut hasher = XxHash64::default();
            hasher.write(buffer);
            format!("{:016x}", hasher.finish())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::path::PathBuf;
    use tempfile::NamedTempFile;

    #[test]
    fn from_str_parses_supported_algorithms() {
        assert_eq!(HashAlgorithm::parse("md5"), Some(HashAlgorithm::Md5));
        assert_eq!(
            HashAlgorithm::parse("xxhash"),
            Some(HashAlgorithm::XxHash64)
        );
        assert_eq!(
            HashAlgorithm::parse("XXHASH64"),
            Some(HashAlgorithm::XxHash64)
        );
        assert_eq!(HashAlgorithm::parse("unknown"), None);
    }

    #[test]
    fn compute_buffer_hash_xxhash64_is_stable() {
        let hash = compute_buffer_hash(b"hello", HashAlgorithm::XxHash64);
        assert_eq!(hash, "26c7827d889f6da3");
    }

    #[test]
    fn compute_buffer_hash_md5_is_stable() {
        let hash = compute_buffer_hash(b"hello", HashAlgorithm::Md5);
        assert_eq!(hash, "5d41402abc4b2a76b9719d911017c592");
    }

    #[test]
    fn compute_content_hash_xxhash64_matches_fixture_file() {
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("test02/index.js");
        let content = std::fs::read(fixture).unwrap();
        let hash = compute_content_hash(&content, "index.js", HashAlgorithm::XxHash64);
        assert_eq!(hash, "0b279002a376ce0f");
    }

    #[test]
    fn compute_file_hash_matches_content_hash() {
        let mut file = NamedTempFile::new().unwrap();
        file.write_all(b"hello world!").unwrap();

        let from_file =
            compute_file_hash(file.path(), "index.js", HashAlgorithm::XxHash64).unwrap();
        let from_content =
            compute_content_hash(b"hello world!", "index.js", HashAlgorithm::XxHash64);

        assert_eq!(from_file, from_content);
    }
}
