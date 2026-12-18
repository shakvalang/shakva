use std::{
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
};

use indexmap::IndexMap;
use thiserror::Error;

use crate::source_file::{BytePos, FileSpan, SourceFile, SourceFileId, Span};

const LOCK_INVARIANT: &str = "source map writers must never panic while holding the lock";

#[derive(Debug)]
pub struct SourceMap {
    inner: RwLock<SourceMapImpl>,
}

impl SourceMap {
    pub fn new() -> Self {
        Self {
            inner: RwLock::new(SourceMapImpl::new()),
        }
    }

    pub fn load(&self, path: &Path) -> SourceMapResult<Arc<SourceFile>> {
        if let Some(src_file_ptr) = self.get_by_path(path) {
            return Ok(src_file_ptr);
        }

        let text =
            std::fs::read_to_string(path).map_err(|err| SourceMapError::UnableToReadFile {
                path: path.to_path_buf(),
                source: err,
            })?;

        let mut inner = self.inner.write().expect(LOCK_INVARIANT);
        inner.register(path, text)
    }

    pub fn get_by_id(&self, id: SourceFileId) -> Option<Arc<SourceFile>> {
        let inner = self.inner.read().expect(LOCK_INVARIANT);
        inner.get_by_id(id).cloned()
    }

    pub fn get_by_pos(&self, pos: BytePos) -> Option<Arc<SourceFile>> {
        let inner = self.inner.read().expect(LOCK_INVARIANT);
        inner.get_by_pos(pos).cloned()
    }

    pub fn get_by_path(&self, path: &Path) -> Option<Arc<SourceFile>> {
        let inner = self.inner.read().expect(LOCK_INVARIANT);
        inner.get_by_path(path).cloned()
    }

    pub fn resolve_span(&self, span: Span) -> Option<(Arc<SourceFile>, FileSpan)> {
        let file = self.get_by_pos(span.lo())?;
        let local_span = file.local_span(span)?;
        Some((file, local_span))
    }
}

#[derive(Debug)]
struct SourceMapImpl {
    files: IndexMap<PathBuf, Arc<SourceFile>>,
}

impl SourceMapImpl {
    fn new() -> Self {
        Self {
            files: IndexMap::new(),
        }
    }

    fn get_by_id(&self, id: SourceFileId) -> Option<&Arc<SourceFile>> {
        self.files.get_index(id.to_usize()).map(|it| it.1)
    }

    fn get_by_pos(&self, pos: BytePos) -> Option<&Arc<SourceFile>> {
        let n = self
            .files
            .as_slice()
            .partition_point(|_, f| f.span.lo() <= pos);
        self.files
            .get_index(n.checked_sub(1)?)
            .map(|(_, f)| f)
            .filter(|f| pos <= f.span.hi())
    }

    fn get_by_path(&self, path: &Path) -> Option<&Arc<SourceFile>> {
        self.files.get(path)
    }

    fn register(&mut self, path: &Path, text: String) -> SourceMapResult<Arc<SourceFile>> {
        if let Some(file) = self.get_by_path(path) {
            // Somebody added file while we were waiting for a write lock
            return Ok(Arc::clone(file));
        }

        let lo = match self.files.last() {
            Some((_, last)) => u32::from(last.span.hi())
                .checked_add(1)
                .ok_or(SourceMapError::AddressSpaceExhausted)?,
            None => 0,
        };
        let len = u32::try_from(text.len()).map_err(|_| SourceMapError::AddressSpaceExhausted)?;
        let hi = lo
            .checked_add(len)
            .ok_or(SourceMapError::AddressSpaceExhausted)?;

        let id = self.next_id();
        let span = Span::try_new(BytePos::from(lo), BytePos::from(hi))
            .expect("adding a checked file length preserves span order");
        let file = Arc::new(SourceFile::new(id, path.to_path_buf(), text, span));
        self.files.insert(path.to_path_buf(), file.clone());
        Ok(file)
    }

    fn next_id(&self) -> SourceFileId {
        SourceFileId::from_usize(self.files.len())
    }
}

impl Default for SourceMap {
    fn default() -> Self {
        Self::new()
    }
}

type SourceMapResult<T> = Result<T, SourceMapError>;

#[derive(Error, Debug)]
pub enum SourceMapError {
    #[error("unable to read `{path}`: {source}")]
    UnableToReadFile {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("address space exhausted")]
    AddressSpaceExhausted,
}

impl SourceFileId {
    fn from_usize(value: usize) -> Self {
        Self(value as u32)
    }

    fn to_usize(self) -> usize {
        self.0 as usize
    }
}
