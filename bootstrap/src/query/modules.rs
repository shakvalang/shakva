use crate::{
    ci::CompilerInstance,
    diag::Diag,
    source_file::{BytePos, SourceFile},
    syntax::{MAX_DEPTH, ShakvaFile, Token, parse_file},
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

// Parse even unreachable imports, but run a file only at the import site.
// Canonical paths collapse ../ and symlink aliases for cycle detection.
#[derive(Default)]
pub(super) struct Files {
    pub roots: Vec<ShakvaFile>,
    pub modules: Vec<ShakvaFile>,
    pub edges: HashMap<BytePos, usize>,
    loaded: HashMap<PathBuf, usize>,
    stack: Vec<PathBuf>,
}

impl Files {
    pub fn load(ci: &CompilerInstance, sources: &[Arc<SourceFile>]) -> Result<Self, Diag> {
        let mut files = Self::default();
        for src in sources {
            let file = files.parse(ci, src)?;
            files.roots.push(file);
        }
        Ok(files)
    }

    fn parse(&mut self, ci: &CompilerInstance, src: &SourceFile) -> Result<ShakvaFile, Diag> {
        let file = parse_file(src, &ci.syms)?;
        self.stack
            .push(src.path.canonicalize().unwrap_or_else(|_| src.path.clone()));
        for &token in &file.imports {
            let text = ci.syms.spelling(token.sym);
            let dir = src.path.parent().unwrap_or_else(|| Path::new("."));
            let path = resolve(dir, &text, token)?;
            if self.stack.contains(&path) {
                return Err(Diag::error(
                    token.span,
                    format!("cyclic import of `{text}`"),
                ));
            }
            if self.stack.len() >= MAX_DEPTH {
                return Err(Diag::error(token.span, "import nesting limit exceeded"));
            }
            let id = if let Some(&id) = self.loaded.get(&path) {
                id
            } else {
                let input = ci
                    .sm
                    .load(&path)
                    .map_err(|e| Diag::error(token.span, e.to_string()))?;
                let loaded = self.parse(ci, &input)?;
                let id = self.modules.len();
                self.modules.push(loaded);
                self.loaded.insert(path, id);
                id
            };
            self.edges.insert(token.span.lo(), id);
        }
        self.stack.pop();
        Ok(file)
    }
}

fn resolve(dir: &Path, text: &str, token: Token) -> Result<PathBuf, Diag> {
    let path = dir.join(text);
    let selected = if text.ends_with(".shk") {
        path
    } else {
        let file = dir.join(format!("{text}.shk"));
        let module = path.join("mod.shk");
        match (file.is_file(), module.is_file()) {
            (true, true) => {
                return Err(Diag::error(
                    token.span,
                    format!("ambiguous import: both `{text}.shk` and `{text}/mod.shk` exist"),
                ));
            }
            (false, true) => module,
            _ => file,
        }
    };
    selected
        .canonicalize()
        .map_err(|_| Diag::error(token.span, format!("cannot resolve import `{text}`")))
}
