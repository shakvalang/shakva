use crate::source_file::SourceMap;

pub fn run_ci<R>(cfg: Config, f: impl FnOnce(&CompilerInstance) -> R) -> R {
    let ci = CompilerInstance::new(cfg);
    f(&ci)
}

#[derive(Debug)]
pub struct CompilerInstance {
    source_map: SourceMap,
}

impl CompilerInstance {
    pub fn new(cfg: Config) -> Self {
        Self {
            source_map: SourceMap::new(),
        }
    }
}

#[derive(Debug)]
pub struct Config {}
