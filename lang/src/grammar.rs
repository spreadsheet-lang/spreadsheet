use chumsky::prelude::*;

use crate::ast::*;
use crate::parser::*;

macro_rules! leafs {
    ($(fn $fn:ident: $ty:ty = $parser:expr);* $(;)? ) => {
        $( fn $fn<'a>() -> impl CSTParser<'a, $ty> {
            leaf($parser)
        } )*
    };
}

macro_rules! nodes {
    ($(fn $fn:ident: $ty:ty = $parser:expr);* $(;)? ) => {
        $( fn $fn<'a>() -> impl CSTParser<'a, $ty> {
            $parser
        } )*
    };
}

fn ws<'a>() -> impl CSTParser<'a> {
    any::<_, CSTExtra<'a>>()
        .filter(|c: &char| *c != '\n' && c.is_whitespace())
        .repeated()
}

fn leaf<'a, O>(parser: impl CSTParser<'a, O>) -> impl CSTParser<'a, O> {
    ws().ignore_then(parser)
}

leafs! {
    fn eq: () = just('=').ignored();
    fn nl: () = just('\n').ignored();
    fn int: i64 = text::int(10).from_str().unwrapped();
    fn colon: () = just(':').ignored();
    fn dollar: () = just('$').ignored();
    fn alias_tok: () = just("alias").ignored();
    fn enum_tok: () = just("enum").ignored();
    fn ident: Token = chumsky::text::ident().map(|s: &str| Token::Ident(s.into()));
    // note that we don't have any string escapes
    fn str: String = none_of('"').repeated().collect().delimited_by(just('"'), just('"'));
    fn comment: () = just("//").then(none_of('\n').repeated()).then(nl()).ignored();
}

// AAA123
fn cell<'a>() -> impl CSTParser<'a, Token> {
    any()
        .filter(char::is_ascii_alphabetic)
        .repeated()
        .at_least(1)
        .collect::<String>()
        .then(
            any()
                .filter(char::is_ascii_digit)
                .repeated()
                .at_least(1)
                .collect::<String>(),
        )
        .map(|(row, column)| Token::Cell(String::from(row) + &column))
}

nodes! {
    fn literal: Literal = int().map(|i| Literal::Int(Token::Int(i))).or(str().map(|s| Literal::Str(Token::Str(s))));
    // A1:A3
    fn cell_range: CellRange = cell().then_ignore(colon()).then(cell()).map(|(start, end)| CellRange { start, end });
    // $foo
    fn alias_expr: AliasExpr = dollar().ignore_then(ident()).map(|ident| AliasExpr {ident});
    fn place: Place = choice((cell_range().map(Place::CellRange), alias_expr().map(Place::AliasExpr), cell().map(Place::Cell)));
    fn enum_expr: EnumExpr = enum_tok().ignore_then(place()).map(|place| EnumExpr {
        place,
    });
    fn expr: Expr = choice((enum_expr().map(Expr::EnumExpr), literal().map(Expr::Literal), place().map(Expr::Place)));
    // A1 = 3
    fn assign: Assign = place().then_ignore(eq()).then(expr()).map(|(place, expr)| Assign {
        place, expr
    });
    // alias foo = A1
    fn alias_stmt: AliasStmt = alias_tok().ignore_then(ident()).then_ignore(eq()).then(place()).map(|(ident, place)| AliasStmt {
        ident,
        place,
    });
    fn statement: Statement = choice((alias_stmt().map(Statement::AliasStmt), assign().map(Statement::Assign))).then_ignore(nl());
}

#[rustfmt::skip]
pub(crate) fn parser<'a>() -> impl CSTParser<'a, SourceFile> {
    statement().padded_by(comment().or(ws().then_ignore(nl())).repeated())
    .repeated().collect().map(|statements| SourceFile { statements }).then_ignore(end())
}

#[cfg(test)]
mod test {
    use super::*;

    #[track_caller]
    fn ok<'a, O>(input: &'a str, parser: impl CSTParser<'a, O>) {
        parser.parse(input).unwrap();
    }

    #[test]
    fn simple_str() {
        ok(r#""abc""#, str());
    }

    #[test]
    fn simple_comment() {
        ok("// foo\n", comment());
    }

    #[test]
    fn simple_cell() {
        ok("A1", cell());
        ok("A1 = 5", assign());
        ok("A1 = 5\n", statement());
    }
}
