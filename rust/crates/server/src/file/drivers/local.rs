use std::path::Component;
use std::path::Path;
use std::path::PathBuf;
use std::time::UNIX_EPOCH;

use axum::body::Body;
use tokio::fs::File;
use tokio::io::AsyncReadExt;
use tokio::io::AsyncSeekExt;
use tokio::io::AsyncWriteExt;
use tokio::io::SeekFrom;
use tokio_util::io::ReaderStream;
use uuid::Uuid;

use crate::file::storage::StorageError;
use crate::file::storage::StoredFile;
use crate::file::validation::assert_storage_path_is_safe;

#[cfg(unix)]
fn stat_checksum(metadata: &std::fs::Metadata) -> String {
    use std::os::unix::fs::MetadataExt;

    format!(
        "{}-{}-{}",
        metadata.ino(),
        metadata.len(),
        modified_nanoseconds(metadata)
    )
}

#[cfg(not(unix))]
fn stat_checksum(metadata: &std::fs::Metadata) -> String {
    format!("{}", modified_nanoseconds(metadata))
}

fn modified_nanoseconds(metadata: &std::fs::Metadata) -> u128 {
    metadata
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default()
}

#[derive(Debug, Clone)]
pub struct LocalDriver {
    root: PathBuf,
}

impl LocalDriver {
    pub fn new(root: impl AsRef<Path>) -> Self {
        Self {
            root: root.as_ref().to_path_buf(),
        }
    }

    fn canonical_root(&self) -> Result<PathBuf, StorageError> {
        std::fs::canonicalize(&self.root).map_err(|_| StorageError::FileNotFound)
    }

    fn writable_root(&self) -> Result<PathBuf, StorageError> {
        std::fs::create_dir_all(&self.root)
            .map_err(|error| StorageError::Backend(error.to_string()))?;
        std::fs::canonicalize(&self.root).map_err(|error| StorageError::Backend(error.to_string()))
    }

    fn safe_parts<'a>(&self, file_path: &'a str) -> Result<Vec<&'a str>, StorageError> {
        assert_storage_path_is_safe(file_path).map_err(StorageError::InvalidPath)?;
        let parts = Path::new(file_path)
            .components()
            .map(|component| match component {
                Component::Normal(value) => value.to_str().ok_or_else(|| {
                    StorageError::InvalidPath(String::from("Storage path is not UTF-8"))
                }),
                _ => Err(StorageError::InvalidPath(String::from(
                    "Storage path contains an unsafe component",
                ))),
            })
            .collect::<Result<Vec<_>, _>>()?;

        if parts.len() < 4 {
            return Err(StorageError::InvalidPath(String::from(
                "Storage path must include a workspace, application, folder and file name",
            )));
        }

        Ok(parts)
    }

    fn readable_scope(&self, parts: &[&str]) -> Result<PathBuf, StorageError> {
        let root = self.canonical_root()?;
        let expected = root.join(parts[0]).join(parts[1]).join(parts[2]);
        let resolved = expected
            .canonicalize()
            .map_err(|_| StorageError::FileNotFound)?;

        if resolved != expected {
            return Err(StorageError::AccessDenied);
        }

        Ok(resolved)
    }

    fn writable_scope(&self, parts: &[&str]) -> Result<PathBuf, StorageError> {
        let root = self.writable_root()?;
        let mut current = root;

        for segment in &parts[..3] {
            current.push(segment);
            match std::fs::symlink_metadata(&current) {
                Ok(metadata) if metadata.file_type().is_symlink() => {
                    return Err(StorageError::AccessDenied);
                }
                Ok(metadata) if metadata.is_dir() => {}
                Ok(_) => {
                    return Err(StorageError::Backend(String::from(
                        "A storage scope component is not a directory",
                    )));
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    std::fs::create_dir(&current)
                        .map_err(|error| StorageError::Backend(error.to_string()))?;
                }
                Err(error) => return Err(StorageError::Backend(error.to_string())),
            }
        }

        let resolved = current
            .canonicalize()
            .map_err(|error| StorageError::Backend(error.to_string()))?;

        if resolved != current {
            return Err(StorageError::AccessDenied);
        }

        Ok(resolved)
    }

    fn assert_within_scope(resolved: &Path, scope: &Path) -> Result<PathBuf, StorageError> {
        if resolved == scope || !resolved.starts_with(scope) {
            return Err(StorageError::AccessDenied);
        }

        Ok(resolved.to_path_buf())
    }

    fn resolve_readable(&self, file_path: &str) -> Result<PathBuf, StorageError> {
        let parts = self.safe_parts(file_path)?;
        let scope = self.readable_scope(&parts)?;
        let resolved = self
            .root
            .join(file_path)
            .canonicalize()
            .map_err(|_| StorageError::FileNotFound)?;

        Self::assert_within_scope(&resolved, &scope)
    }

    fn resolve_writable(&self, file_path: &str) -> Result<PathBuf, StorageError> {
        let parts = self.safe_parts(file_path)?;
        let scope = self.writable_scope(&parts)?;
        let mut current = scope.clone();

        for segment in &parts[3..parts.len() - 1] {
            current.push(segment);
            match std::fs::symlink_metadata(&current) {
                Ok(metadata) if metadata.file_type().is_symlink() => {
                    let resolved = current
                        .canonicalize()
                        .map_err(|error| StorageError::Backend(error.to_string()))?;
                    current = Self::assert_within_scope(&resolved, &scope)?;
                }
                Ok(metadata) if metadata.is_dir() => {}
                Ok(_) => {
                    return Err(StorageError::Backend(String::from(
                        "A storage path component is not a directory",
                    )));
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    std::fs::create_dir(&current)
                        .map_err(|error| StorageError::Backend(error.to_string()))?;
                }
                Err(error) => return Err(StorageError::Backend(error.to_string())),
            }
        }

        let target = current.join(parts[parts.len() - 1]);

        if std::fs::symlink_metadata(&target)
            .map(|metadata| metadata.file_type().is_symlink())
            .unwrap_or(false)
        {
            return Err(StorageError::AccessDenied);
        }

        Ok(target)
    }

    fn resolve_move_source(&self, file_path: &str) -> Result<PathBuf, StorageError> {
        let lexical = self.root.join(file_path);

        if std::fs::symlink_metadata(&lexical)
            .map(|metadata| metadata.file_type().is_symlink())
            .unwrap_or(false)
        {
            return Err(StorageError::AccessDenied);
        }

        self.resolve_readable(file_path)
    }

    fn resolve_deletable(&self, file_path: &str) -> Result<Option<PathBuf>, StorageError> {
        let parts = self.safe_parts(file_path)?;
        let scope = match self.readable_scope(&parts) {
            Ok(scope) => scope,
            Err(StorageError::FileNotFound) => return Ok(None),
            Err(error) => return Err(error),
        };
        let mut current = scope.clone();

        for segment in &parts[3..parts.len() - 1] {
            current.push(segment);
            match std::fs::symlink_metadata(&current) {
                Ok(metadata) if metadata.file_type().is_symlink() => {
                    current = current
                        .canonicalize()
                        .map_err(|error| StorageError::Backend(error.to_string()))?;
                    Self::assert_within_scope(&current, &scope)?;
                }
                Ok(metadata) if metadata.is_dir() => {}
                Ok(_) => {
                    return Err(StorageError::Backend(String::from(
                        "A storage path component is not a directory",
                    )));
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(error) => return Err(StorageError::Backend(error.to_string())),
            }
        }

        Ok(Some(current.join(parts[parts.len() - 1])))
    }

    async fn open_readable(&self, file_path: &str) -> Result<(File, PathBuf), StorageError> {
        let resolved = self.resolve_readable(file_path)?;
        let file = File::open(&resolved)
            .await
            .map_err(|_| StorageError::FileNotFound)?;
        let opened = file
            .metadata()
            .await
            .map_err(|error| StorageError::Backend(error.to_string()))?;
        let current = std::fs::metadata(&resolved).map_err(|_| StorageError::FileNotFound)?;

        if !opened.is_file() || !same_file(&opened, &current) {
            return Err(StorageError::FileNotFound);
        }

        Ok((file, resolved))
    }

    pub fn start_write(&self, file_path: &str) -> Result<LocalWriter, StorageError> {
        let target = self.resolve_writable(file_path)?;
        let partial = target
            .parent()
            .unwrap_or(Path::new("/"))
            .join(format!(".{}.part", Uuid::new_v4()));
        let file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&partial)
            .map_err(|error| StorageError::Backend(error.to_string()))?;

        Ok(LocalWriter {
            file: File::from_std(file),
            partial,
            target,
        })
    }

    pub async fn metadata(&self, file_path: &str) -> Result<Option<StoredFile>, StorageError> {
        let resolved = match self.resolve_readable(file_path) {
            Ok(resolved) => resolved,
            Err(StorageError::FileNotFound) => return Ok(None),
            Err(error) => return Err(error),
        };
        let metadata = tokio::fs::metadata(&resolved)
            .await
            .map_err(|error| StorageError::Backend(error.to_string()))?;

        if !metadata.is_file() {
            return Ok(None);
        }

        Ok(Some(StoredFile {
            size: metadata.len(),
            checksum: Some(stat_checksum(&metadata)),
        }))
    }

    pub async fn read_prefix(
        &self,
        file_path: &str,
        byte_count: u64,
    ) -> Result<Vec<u8>, StorageError> {
        let (file, _) = self.open_readable(file_path).await?;
        let length = usize::try_from(byte_count).unwrap_or(usize::MAX);
        let mut buffer = Vec::with_capacity(length.min(1024 * 1024));

        file.take(byte_count)
            .read_to_end(&mut buffer)
            .await
            .map_err(|error| StorageError::Backend(error.to_string()))?;

        Ok(buffer)
    }

    pub async fn open_read(
        &self,
        file_path: &str,
        start: u64,
        length: u64,
    ) -> Result<Body, StorageError> {
        let (mut file, _) = self.open_readable(file_path).await?;

        if start != 0 {
            file.seek(SeekFrom::Start(start))
                .await
                .map_err(|error| StorageError::Backend(error.to_string()))?;
        }

        Ok(Body::from_stream(ReaderStream::new(file.take(length))))
    }

    pub async fn rename(
        &self,
        from: &str,
        to: &str,
        if_match_checksum: Option<&str>,
    ) -> Result<(), StorageError> {
        let source = self.resolve_move_source(from)?;
        let target = self.resolve_writable(to)?;

        match if_match_checksum {
            Some(checksum) => {
                self.rename_preconditioned(source, to, target, checksum)
                    .await
            }
            None => tokio::fs::rename(&source, &target)
                .await
                .map_err(|error| rename_error(&error)),
        }
    }

    async fn rename_preconditioned(
        &self,
        source: PathBuf,
        to: &str,
        target: PathBuf,
        expected_checksum: &str,
    ) -> Result<(), StorageError> {
        let claim = source
            .parent()
            .unwrap_or(Path::new("/"))
            .join(format!(".{}.promoting", Uuid::new_v4()));

        tokio::fs::rename(&source, &claim)
            .await
            .map_err(|error| rename_error(&error))?;
        let metadata = match tokio::fs::metadata(&claim).await {
            Ok(metadata) => metadata,
            Err(error) => {
                let _ = tokio::fs::rename(&claim, &source).await;

                return Err(rename_error(&error));
            }
        };

        if stat_checksum(&metadata) != expected_checksum {
            let _ = tokio::fs::rename(&claim, &source).await;

            return Err(StorageError::PreconditionFailed(format!(
                "Object {} changed since it was inspected",
                target
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or_default()
            )));
        }

        let current_target = match self.resolve_writable(to) {
            Ok(target) => target,
            Err(error) => {
                let _ = tokio::fs::rename(&claim, &source).await;

                return Err(error);
            }
        };

        if let Err(error) = tokio::fs::rename(&claim, &current_target).await {
            let _ = tokio::fs::rename(&claim, &source).await;

            return Err(rename_error(&error));
        }

        Ok(())
    }

    pub async fn delete(&self, file_path: &str) -> Result<(), StorageError> {
        let Some(resolved) = self.resolve_deletable(file_path)? else {
            return Ok(());
        };
        let metadata = match std::fs::symlink_metadata(&resolved) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(StorageError::Backend(error.to_string())),
        };

        if metadata.is_dir() && !metadata.file_type().is_symlink() {
            tokio::fs::remove_dir_all(&resolved)
                .await
                .map_err(|error| StorageError::Backend(error.to_string()))
        } else {
            match tokio::fs::remove_file(&resolved).await {
                Ok(()) => Ok(()),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(error) => Err(StorageError::Backend(error.to_string())),
            }
        }
    }
}

#[cfg(unix)]
fn same_file(left: &std::fs::Metadata, right: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;

    left.dev() == right.dev() && left.ino() == right.ino()
}

#[cfg(not(unix))]
fn same_file(_left: &std::fs::Metadata, _right: &std::fs::Metadata) -> bool {
    true
}

pub struct LocalWriter {
    file: File,
    partial: PathBuf,
    target: PathBuf,
}

impl LocalWriter {
    pub async fn write(&mut self, chunk: &[u8]) -> Result<(), StorageError> {
        self.file
            .write_all(chunk)
            .await
            .map_err(|error| StorageError::Backend(error.to_string()))
    }

    pub async fn finish(mut self) -> Result<(), StorageError> {
        if let Err(error) = self.file.flush().await {
            let _ = tokio::fs::remove_file(&self.partial).await;

            return Err(StorageError::Backend(error.to_string()));
        }

        if let Err(error) = self.file.shutdown().await {
            let _ = tokio::fs::remove_file(&self.partial).await;

            return Err(StorageError::Backend(error.to_string()));
        }

        if let Err(error) = tokio::fs::rename(&self.partial, &self.target).await {
            let _ = tokio::fs::remove_file(&self.partial).await;

            return Err(StorageError::Backend(error.to_string()));
        }

        Ok(())
    }

    pub async fn abort(mut self) {
        let _ = self.file.shutdown().await;
        let _ = tokio::fs::remove_file(&self.partial).await;
    }
}

impl Drop for LocalWriter {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.partial);
    }
}

fn rename_error(error: &std::io::Error) -> StorageError {
    if error.kind() == std::io::ErrorKind::NotFound {
        return StorageError::FileNotFound;
    }

    StorageError::Backend(error.to_string())
}
