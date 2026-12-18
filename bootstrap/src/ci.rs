use crate::{diag::DiagCtx, source_file::SourceMap};

pub fn run_ci<R>(cfg: Config, f: impl FnOnce(&CompilerInstance) -> R) -> R {
    let ci = CompilerInstance::new(cfg);
    f(&ci)
}

#[derive(Debug)]
pub struct CompilerInstance {
    pub sm: SourceMap,
    pub dctx: DiagCtx,
}

impl CompilerInstance {
    pub fn new(cfg: Config) -> Self {
        Self {
            sm: SourceMap::new(),
            dctx: DiagCtx::new(),
        }
    }
}

#[derive(Debug)]
pub struct Config {}
