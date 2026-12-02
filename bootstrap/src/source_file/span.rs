use crate::source_file::{BytePos, FileBytePos};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    lo: BytePos,
    hi: BytePos,
}

impl Span {
    pub fn try_new(lo: BytePos, hi: BytePos) -> Option<Self> {
        (lo <= hi).then_some(Self { lo, hi })
    }

    pub fn empty(at: BytePos) -> Self {
        Self { lo: at, hi: at }
    }

    pub fn lo(self) -> BytePos {
        self.lo
    }

    pub fn hi(self) -> BytePos {
        self.hi
    }

    pub fn contains(&self, other: Span) -> bool {
        other.lo >= self.lo && other.hi <= self.hi
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileSpan {
    lo: FileBytePos,
    hi: FileBytePos,
}

impl FileSpan {
    pub fn try_new(lo: FileBytePos, hi: FileBytePos) -> Option<Self> {
        (lo <= hi).then_some(Self { lo, hi })
    }

    pub fn empty(at: FileBytePos) -> Self {
        Self { lo: at, hi: at }
    }

    pub fn lo(self) -> FileBytePos {
        self.lo
    }

    pub fn hi(self) -> FileBytePos {
        self.hi
    }

    pub fn contains(&self, other: FileSpan) -> bool {
        other.lo >= self.lo && other.hi <= self.hi
    }
}

#[derive(Debug)]
pub struct FileSpanned<T> {
    pub value: T,
    pub span: FileSpan,
}
