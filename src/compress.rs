use std::fs::File;
use std::io::{self, Seek, Write};
use std::path::Path;

use walkdir::DirEntry;
use zip::write::SimpleFileOptions;

use crate::error::{DifferError, Result};
use crate::util::relative_path;

pub fn zip_dir<T>(
    entries: impl IntoIterator<Item = std::result::Result<DirEntry, walkdir::Error>>,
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

    let mut entries = entries.into_iter().peekable();
    while let Some(entry) = entries.next() {
        let entry = entry?;
        let path = entry.path();
        let name = relative_path(path, prefix)?;
        let kind = entry.file_type();
        if kind.is_file() {
            let mut file = File::open(path)?;
            let options = options.large_file(file.metadata()?.len() >= u64::from(u32::MAX));
            zip.start_file(name, options)?;
            io::copy(&mut file, &mut zip)?;
        } else if kind.is_dir() {
            let has_children = entries
                .peek()
                .and_then(|entry| entry.as_ref().ok())
                .is_some_and(|next| next.depth() > entry.depth());
            if !name.is_empty() && !has_children {
                zip.add_directory(name, options)?;
            }
        } else {
            return Err(DifferError::UnsupportedFileType(path.display().to_string()));
        }
    }
    zip.finish()?;
    Ok(())
}
