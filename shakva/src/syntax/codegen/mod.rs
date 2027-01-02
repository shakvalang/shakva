mod kind;
mod lower;
mod schema;

use lower::*;
use schema::*;
use ungrammar::Grammar;

pub fn generate() -> GeneratedSyntax {
    let grammar = include_str!("shakva.ungram").parse::<Grammar>().unwrap();
    let schema = lower(&grammar);

    GeneratedSyntax {
        kind: kind::generate(&schema),
    }
}

#[derive(Debug)]
pub struct GeneratedSyntax {
    pub kind: String,
}
