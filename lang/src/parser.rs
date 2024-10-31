//! We use a concrete syntax tree (CST) represented by a rowan red-green tree
//! and parsed with chumsky.
//!
//! Unlike most ASTs, CSTs preserve comments and whitespace. Additionally,
//! Rowan particularly does not distinguish trivia from regular nodes, and uses
//! the same enum for both leaf nodes (tokens) and composite nodes (trees).
//!
//! This module is "glue code" between rowan and chumsky.
//! The actual parser lives in `grammar.rs`.

use std::fmt;

use chumsky::prelude::*;

use crate::ast;

pub(crate) type CSTError<'a> = Rich<'a, char>;
pub(crate) type CSTExtra<'a> = extra::Err<CSTError<'a>>;
pub(crate) trait CSTParser<'a, O = ()>:
    chumsky::Parser<'a, &'a str, O, CSTExtra<'a>>
{
}
impl<'a, O, T> CSTParser<'a, O> for T where T: chumsky::Parser<'a, &'a str, O, CSTExtra<'a>> {}

pub struct Parse<'a> {
    pub root: Option<ast::SourceFile>,
    // interner: TokenInterner,
    pub errors: Vec<CSTError<'a>>,
}

impl<'a> fmt::Debug for Parse<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.errors.is_empty() {
            writeln!(f, "error: {:?}", self.errors)?;
        }
        writeln!(f, "{:?}", self.root)
    }
}

pub fn parse(text: &str) -> Parse {
    let (root, errors) = crate::grammar::parser().parse(text).into_output_errors();
    Parse { root, errors }
}
