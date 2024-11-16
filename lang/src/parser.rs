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

use chumsky::{
    input::{BoxedStream, SpannedInput, Stream, ValueInput},
    prelude::*,
    span::Span,
};
use logos::{Lexer, Logos};

use crate::{
    ast::{self, Token},
    grammar::Spanned,
};

pub(crate) type CSTError<'a> = Rich<'a, Token>;
pub(crate) type CSTExtra<'a> = extra::Err<CSTError<'a>>;
pub(crate) trait CSTParser<
    'a,
    O,
    I: ValueInput<'a, Token = Token, Span = SimpleSpan> = SpannedInput<
        Token,
        SimpleSpan,
        BoxedStream<'a, (Token, SimpleSpan)>,
    >,
>: chumsky::Parser<'a, I, O, CSTExtra<'a>>
{
}
impl<'a, I, O, T> CSTParser<'a, O, I> for T
where
    T: chumsky::Parser<'a, I, O, CSTExtra<'a>>,
    I: ValueInput<'a, Token = Token, Span = SimpleSpan>,
{
}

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
        if let Some(root) = &self.root {
            writeln!(f, "{:?}", root)?;
        }
        Ok(())
    }
}

pub fn parse(text: &str) -> Parse {
    let (root, errors) = parse_node(text, crate::grammar::file()).into_output_errors();
    Parse { root, errors }
}

pub(crate) fn parse_node<'a, O, P>(text: &'a str, parser: P) -> ParseResult<O, CSTError<'a>>
where
    P: CSTParser<'a, O>,
{
    let tokens = Token::lexer(text).spanned().map(|(tok, span)| match tok {
        Ok(tok) => (tok, span.into()),
        Err(()) => (Token::Error, span.into()),
    });
    let stream = Stream::from_iter(tokens)
        .boxed()
        .spanned(SimpleSpan::splat(text.len()));
    parser.parse(stream)
}
