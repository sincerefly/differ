use std::fs::File;
use std::hash::Hasher;
use std::io::{self, Read, Write};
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
        if s.eq_ignore_ascii_case("md5") {
            Some(Self::Md5)
        } else if s.eq_ignore_ascii_case("xxhash") || s.eq_ignore_ascii_case("xxhash64") {
            Some(Self::XxHash64)
        } else {
            None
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
    let (digest, _) = hash_reader(File::open(file_path)?, algorithm)?;
    Ok(digest.file_id(inner_path))
}

pub fn compute_content_hash(buffer: &[u8], inner_path: &str, algorithm: HashAlgorithm) -> String {
    let mut digest = Digest::new(algorithm);
    digest.update(buffer);
    digest.file_id(inner_path)
}

pub fn compute_buffer_hash(buffer: &[u8], algorithm: HashAlgorithm) -> String {
    let mut digest = Digest::new(algorithm);
    digest.update(buffer);
    digest.hex()
}

pub(crate) fn package_hash(path: &Path, algorithm: HashAlgorithm) -> Result<(String, u64)> {
    let (digest, size) = hash_reader(File::open(path)?, algorithm)?;
    Ok((digest.hex(), size))
}

fn hash_reader(mut reader: impl Read, algorithm: HashAlgorithm) -> io::Result<(Digest, u64)> {
    let mut digest = Digest::new(algorithm);
    let size = io::copy(&mut reader, &mut digest)?;
    Ok((digest, size))
}

enum Digest {
    Md5(md5::Context),
    XxHash64(XxHash64),
}

impl Digest {
    fn new(algorithm: HashAlgorithm) -> Self {
        match algorithm {
            HashAlgorithm::Md5 => Self::Md5(md5::Context::new()),
            HashAlgorithm::XxHash64 => Self::XxHash64(XxHash64::default()),
        }
    }

    fn update(&mut self, bytes: &[u8]) {
        match self {
            Self::Md5(context) => context.consume(bytes),
            Self::XxHash64(hasher) => hasher.write(bytes),
        }
    }

    fn hex(self) -> String {
        match self {
            Self::Md5(context) => format!("{:x}", context.finalize()),
            Self::XxHash64(hasher) => format!("{:016x}", hasher.finish()),
        }
    }

    fn file_id(self, path: &str) -> String {
        match self {
            Self::Md5(context) => {
                let mut id = md5::Context::new();
                id.consume(format!("{:x}", context.finalize()));
                id.consume(path.as_bytes());
                format!("{:x}", id.finalize())
            }
            Self::XxHash64(hasher) => {
                let mut id = XxHash64::default();
                id.write(&hasher.finish().to_le_bytes());
                id.write(path.as_bytes());
                format!("{:016x}", id.finish())
            }
        }
    }
}

impl Write for Digest {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.update(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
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
        let contents: Vec<_> = (0..32_768).flat_map(u16::to_le_bytes).collect();
        file.write_all(&contents).unwrap();

        for algorithm in [HashAlgorithm::Md5, HashAlgorithm::XxHash64] {
            let from_file = compute_file_hash(file.path(), "index.js", algorithm).unwrap();
            assert_eq!(
                from_file,
                compute_content_hash(&contents, "index.js", algorithm)
            );
        }
    }

    #[test]
    fn md5_file_id_preserves_digest_then_path_format() {
        assert_eq!(
            compute_content_hash(b"hello", "index.js", HashAlgorithm::Md5),
            format!(
                "{:x}",
                md5::compute(b"5d41402abc4b2a76b9719d911017c592index.js")
            )
        );
    }
}
