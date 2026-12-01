//! Bulk lists that are downloaded about once a day and then queried locally:
//! LoTW user activity, eQSL Authenticity Guaranteed members, AD1C country file.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use crate::{Ctx, LookupError};

pub struct BulkFile {
    pub url: &'static str,
    pub file_name: &'static str,
    pub max_age: Duration,
}

impl BulkFile {
    fn path(&self, dir: &Path) -> PathBuf {
        dir.join(self.file_name)
    }

    fn age(&self, dir: &Path) -> Option<Duration> {
        let modified = std::fs::metadata(self.path(dir)).ok()?.modified().ok()?;
        SystemTime::now().duration_since(modified).ok()
    }

    /// Path to an up-to-date copy. Downloads when missing or too old; if the
    /// download fails, an old copy is still used (offline-friendly).
    pub async fn ensure(&self, ctx: &Ctx<'_>) -> Result<PathBuf, LookupError> {
        let dir = &ctx.config.data_dir;
        let path = self.path(dir);
        let fresh = self.age(dir).is_some_and(|a| a < self.max_age);
        if fresh || (ctx.config.offline && path.exists()) {
            return Ok(path);
        }
        if ctx.config.offline {
            return Err(LookupError::Service("offline and no local copy".into()));
        }
        match self.download(ctx, &path).await {
            Ok(()) => Ok(path),
            Err(e) if path.exists() => {
                let _ = e;
                Ok(path)
            }
            Err(e) => Err(e),
        }
    }

    async fn download(&self, ctx: &Ctx<'_>, path: &Path) -> Result<(), LookupError> {
        let resp = ctx.http.get(self.url).send().await?.error_for_status()?;
        let bytes = resp.bytes().await?;
        if bytes.len() < 100 {
            return Err(LookupError::Parse(format!(
                "{} is suspiciously small",
                self.url
            )));
        }
        tokio::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).await?;
        let tmp = path.with_extension("download");
        tokio::fs::write(&tmp, &bytes).await?;
        tokio::fs::rename(&tmp, path).await?;
        Ok(())
    }
}

/// A parsed bulk list kept in memory, reloaded when the file on disk changes.
pub struct Loaded<T> {
    inner: Mutex<Option<(SystemTime, std::sync::Arc<T>)>>,
}

impl<T> Default for Loaded<T> {
    fn default() -> Self {
        Self {
            inner: Mutex::new(None),
        }
    }
}

impl<T> Loaded<T> {
    pub fn get_or_load(
        &self,
        path: &Path,
        parse: impl FnOnce(&[u8]) -> Result<T, LookupError>,
    ) -> Result<std::sync::Arc<T>, LookupError> {
        let modified = std::fs::metadata(path)?.modified()?;
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((stamp, data)) = guard.as_ref() {
            if *stamp == modified {
                return Ok(data.clone());
            }
        }
        let bytes = std::fs::read(path)?;
        let data = std::sync::Arc::new(parse(&bytes)?);
        *guard = Some((modified, data.clone()));
        Ok(data)
    }
}
