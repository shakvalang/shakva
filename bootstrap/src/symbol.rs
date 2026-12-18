#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Symbol(u32);

#[derive(Debug)]
pub struct SymbolInterner {}

impl SymbolInterner {
    pub fn new() -> Self {
        Self {}
    }
}
