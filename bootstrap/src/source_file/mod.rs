mod pos;
mod source_map;
mod span;

use std::path::PathBuf;

pub use pos::*;
pub use source_map::*;
pub use span::*;

#[derive(Debug)]
pub struct SourceFile {
    pub id: SourceFileId,
    pub path: PathBuf,
    pub text: String,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceFileId(u32);

impl SourceFile {
    pub fn new(id: SourceFileId, path: PathBuf, text: String, span: Span) -> Self {
        Self {
            id,
            path,
            text,
            span,
        }
    }

    pub fn global_span(&self, local: FileSpan) -> Option<Span> {
        let base = u32::from(self.span.lo());
        let lo = u32::from(local.lo());
        let hi = u32::from(local.hi());

        if hi > u32::from(self.span.hi()) - base {
            return None;
        }

        Span::try_new(BytePos::from(base + lo), BytePos::from(base + hi))
    }

    pub fn local_span(&self, global: Span) -> Option<FileSpan> {
        if !self.span.contains(global) {
            return None;
        }

        let base = u32::from(self.span.lo());
        let lo = FileBytePos::from(u32::from(global.lo()) - base);
        let hi = FileBytePos::from(u32::from(global.hi()) - base);
        FileSpan::try_new(lo, hi)
    }
}
