use indexmap::IndexSet;
use std::sync::RwLock;

/// A name or literal within a compiler instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Symbol(usize);

/// Shares spellings across the files of a compilation.
#[derive(Debug, Default)]
pub struct SymbolInterner(RwLock<IndexSet<String>>);

impl SymbolInterner {
    /// Creates an empty symbol table.
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn intern(&self, text: &str) -> Symbol {
        let mut names = self.0.write().expect("symbol table lock is not poisoned");
        Symbol(
            names
                .get_index_of(text)
                .unwrap_or_else(|| names.insert_full(text.into()).0),
        )
    }

    pub(crate) fn spelling(&self, sym: Symbol) -> String {
        self.0.read().expect("symbol table lock is not poisoned")[sym.0].clone()
    }
}
