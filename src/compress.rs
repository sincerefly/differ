use std::fs::File;
use std::io::{Read, Seek, Write};
use std::path::Path;

use walkdir::DirEntry;
use zip::write::SimpleFileOptions;

use crate::error::Result;

pub fn zip_dir<T>(
    it: &mut dyn Iterator<Item = DirEntry>,
    prefix: &Path,
    writer: T,
    method: zip::CompressionMethod,
) -> Result<()>
where
    T: Write + Seek,
{
    let mut zip = zip::ZipWriter::new(writer);
    let options = SimpleFileOptions::default()
        .compression_method(method)
        .unix_permissions(0o755);

    let mut buffer = Vec::new();
    for entry in it {
        let path = entry.path();
        let name = path
            .strip_prefix(prefix)
            .map_err(|_| crate::error::DifferError::StripPrefix {
                base: prefix.display().to_string(),
                path: path.display().to_string(),
            })?
            .to_str()
            .ok_or_else(|| crate::error::DifferError::InvalidPath(path.display().to_string()))?;

        if path.is_file() {
            zip.start_file(name, options)?;
            let mut file = File::open(path)?;
            file.read_to_end(&mut buffer)?;
            zip.write_all(&buffer)?;
            buffer.clear();
        }
    }
    zip.finish()?;
    Ok(())
}
