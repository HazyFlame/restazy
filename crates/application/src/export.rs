//! Portable collection exports and atomic no-overwrite file publication.
//!
//! Serialization is delegated to the format adapter; filesystem work is blocking
//! and callers must schedule it away from their UI thread.

use std::{
    error::Error,
    fmt,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use restazy_core::Collection;
use restazy_postman::{
    PostmanExportError, PostmanExportWarning, export_postman_collection as export_postman_document,
};

/// Stable machine-readable name of the exported Postman collection format.
pub const POSTMAN_COLLECTION_FORMAT: &str = "postman_collection_v2_1";

/// Exported Postman collection JSON and its compatibility warnings.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PostmanCollectionExport {
    /// Stable format identifier.
    pub format: &'static str,
    /// Pretty-printed Postman Collection v2.1 JSON.
    pub json: String,
    /// Features the Postman collection format could not represent.
    pub warnings: Vec<PostmanExportWarning>,
}

/// Serializes a domain collection as an importable Postman Collection v2.1 file.
///
/// # Errors
///
/// Returns [`PostmanExportError`] when the JSON document cannot be serialized.
pub fn export_postman_collection(
    collection: &Collection,
) -> Result<PostmanCollectionExport, PostmanExportError> {
    let exported = export_postman_document(collection)?;
    Ok(PostmanCollectionExport {
        format: POSTMAN_COLLECTION_FORMAT,
        json: exported.json,
        warnings: exported.warnings,
    })
}

/// Failure to publish an exported file.
#[derive(Debug)]
pub enum ExportWriteError {
    /// The destination already exists and is never overwritten.
    AlreadyExists(PathBuf),
    /// The destination is a directory.
    IsDirectory(PathBuf),
    /// A filesystem operation failed.
    Io {
        /// Destination path.
        path: PathBuf,
        /// Underlying I/O failure.
        source: io::Error,
    },
}

impl fmt::Display for ExportWriteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyExists(path) => {
                write!(
                    formatter,
                    "refusing to overwrite existing file: {}",
                    path.display()
                )
            }
            Self::IsDirectory(path) => {
                write!(formatter, "cannot export to directory {}", path.display())
            }
            Self::Io { path, source } => {
                write!(formatter, "cannot write {}: {source}", path.display())
            }
        }
    }
}

impl Error for ExportWriteError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Durably writes `contents` to a previously nonexistent destination.
///
/// The final hard link is an atomic create-if-absent operation, so an existing
/// file is never replaced even when another process creates it concurrently.
///
/// # Errors
///
/// Returns [`ExportWriteError`] for existing files, directories, or I/O failures.
pub fn write_export_file(destination: &Path, contents: &str) -> Result<(), ExportWriteError> {
    if destination.is_dir() {
        return Err(ExportWriteError::IsDirectory(destination.to_owned()));
    }
    if let Some(parent) = destination.parent()
        && !parent.as_os_str().is_empty()
        && !parent.exists()
    {
        fs::create_dir_all(parent).map_err(|source| ExportWriteError::Io {
            path: destination.to_owned(),
            source,
        })?;
    }

    let (temporary_path, mut file) = create_unique_temporary_file(destination)?;
    let write_result = file
        .write_all(contents.as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    let write_result = write_result.and_then(|()| fs::hard_link(&temporary_path, destination));
    let cleanup_result = fs::remove_file(&temporary_path);

    match write_result {
        Ok(()) => {
            let _ = cleanup_result;
            Ok(())
        }
        Err(source) if source.kind() == io::ErrorKind::AlreadyExists => {
            let _ = cleanup_result;
            Err(ExportWriteError::AlreadyExists(destination.to_owned()))
        }
        Err(source) => {
            let _ = cleanup_result;
            Err(ExportWriteError::Io {
                path: destination.to_owned(),
                source,
            })
        }
    }
}

fn create_unique_temporary_file(
    destination: &Path,
) -> Result<(PathBuf, fs::File), ExportWriteError> {
    static NEXT_TEMPORARY_ID: AtomicU64 = AtomicU64::new(0);

    let parent = destination
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty());
    let directory = parent.unwrap_or_else(|| Path::new("."));
    let filename = destination
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("export.json");
    for _ in 0..128 {
        let id = NEXT_TEMPORARY_ID.fetch_add(1, Ordering::Relaxed);
        let candidate = directory.join(format!(
            ".{filename}.restazy-export-{}-{id}.tmp",
            std::process::id()
        ));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => return Ok((candidate, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(source) => {
                return Err(ExportWriteError::Io {
                    path: destination.to_owned(),
                    source,
                });
            }
        }
    }
    Err(ExportWriteError::Io {
        path: destination.to_owned(),
        source: io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not allocate a unique export temporary file",
        ),
    })
}
