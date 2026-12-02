use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use thiserror::Error;

use crate::source_file::{BytePos, FileSpan, SourceFile, SourceFileId, Span};

#[derive(Debug)]
pub struct SourceMap {
    files: IndexMap<PathBuf, SourceFile>,
}

impl SourceMap {
    pub fn new() -> Self {
        Self {
            files: IndexMap::new(),
        }
    }

    pub fn add(&mut self, path: &Path) -> SourceMapResult<SourceFileId> {
        if let Some(src_file) = self.get_by_path(path) {
            return Ok(src_file.id);
        }

        let text =
            std::fs::read_to_string(path).map_err(|err| SourceMapError::UnableToReadFile {
                path: path.to_path_buf(),
                source: err,
            })?;

        self.register(path, text)
    }

    pub fn get_by_id(&self, id: SourceFileId) -> Option<&SourceFile> {
        self.files.get_index(id.to_usize()).map(|it| it.1)
    }

    pub fn get_by_pos(&self, pos: BytePos) -> Option<&SourceFile> {
        let n = self
            .files
            .as_slice()
            .partition_point(|_, f| f.span.lo() <= pos);
        self.files
            .get_index(n.checked_sub(1)?)
            .map(|(_, f)| f)
            .filter(|f| pos <= f.span.hi())
    }

    pub fn get_by_path(&self, path: &Path) -> Option<&SourceFile> {
        self.files.get(path)
    }

    pub fn resolve_span(&self, span: Span) -> Option<(&SourceFile, FileSpan)> {
        let file = self.get_by_pos(span.lo())?;
        Some((file, file.local_span(span)?))
    }

    fn register(&mut self, path: &Path, text: String) -> SourceMapResult<SourceFileId> {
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
        let file = SourceFile::new(id, path.to_path_buf(), text, span);
        self.files.insert(path.to_path_buf(), file);
        Ok(id)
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
