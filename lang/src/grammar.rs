use std::fmt;

use chumsky::input::ValueInput;
use chumsky::prelude::*;
use logos::Lexer;

use crate::ast::*;
use crate::parser::*;

#[derive(Clone, PartialEq, Eq)]
pub struct Spanned<T>(T, SimpleSpan);

impl<T: fmt::Debug> fmt::Debug for Spanned<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.0.fmt(f)?;
        write!(f, "@{}..{}", self.1.start, self.1.end)
    }
}

macro_rules! leafs {
    ($(fn $fn:ident = $token:ident);* $(;)? ) => {
        $( fn $fn<'a, I>() -> impl CSTParser<'a, Spanned<()>, I>
             where I: ValueInput<'a, Token = Token, Span = SimpleSpan>,
           {
            just($token).ignored().map_with(|(), ext| Spanned((), ext.span()))
        } )*
    };
}

macro_rules! nodes {
    ($( $pub:vis fn $fn:ident: $ty:ty = $parser:expr);* $(;)? ) => {
        $( $pub fn $fn<'a, I>() -> impl CSTParser<'a, $ty, I>
             where I: ValueInput<'a, Token = Token, Span = SimpleSpan>,
        {
            $parser.map_with(|val, ext| Spanned(val, ext.span()))
        } )*
    };
}

// fn ws<'a>() -> impl CSTParser<'a> {
//     any::<_, CSTExtra<'a>>()
//         .filter(|c: &char| *c != '\n' && c.is_whitespace())
//         .repeated()
// }

// fn leaf<'a, O>(parser: impl CSTParser<'a, O>) -> impl CSTParser<'a, O> {
//     ws().ignore_then(parser)
// }

use Token::*;
leafs! {
    fn eq = Eq;
    fn nl = Nl;
    fn int = Int;
    fn colon = Colon;
    fn dollar = Dollar;
    fn alias_tok = Alias;
    fn enum_tok = Enum;
    fn ident = Ident;
    fn str = Str;
    fn comment = Comment;
    fn cell = Cell;
}

// AAA123
// fn cell<'a>() -> impl CSTParser<'a, Token> {
//     just(Token::Cell)
//     // any()
//     //     .filter(char::is_ascii_alphabetic)
//     //     .repeated()
//     //     .at_least(1)
//     //     .collect::<String>()
//     //     .then(
//     //         any()
//     //             .filter(char::is_ascii_digit)
//     //             .repeated()
//     //             .at_least(1)
//     //             .collect::<String>(),
//     //     )
//     //     .map(|(row, column)| Token::Cell(String::from(row) + &column))
// }

nodes! {
    fn literal: Literal = int().map(LiteralData::Int).or(str().map(LiteralData::Str));
    // A1:A3
    fn cell_range: CellRange = cell().then_ignore(colon()).then(cell()).map(|(start, end)| CellRangeData { start, end });
    // $foo
    fn alias_expr: AliasExpr = dollar().ignore_then(ident()).map(|ident| AliasExprData {ident});
    fn place: Place = choice((cell_range().map(PlaceData::CellRange), alias_expr().map(PlaceData::AliasExpr), cell().map(PlaceData::Cell)));
    fn enum_expr: EnumExpr = enum_tok().ignore_then(place()).map(|place| EnumExprData {
        place,
    });
    fn expr: Expr = choice((enum_expr().map(ExprData::EnumExpr), literal().map(ExprData::Literal), place().map(ExprData::Place)));
    // A1 = 3
    fn assign: Assign = place().then_ignore(eq()).then(expr()).map(|(place, expr)| AssignData {
        place, expr
    });
    // alias foo = A1
    fn alias_stmt: AliasStmt = alias_tok().ignore_then(ident()).then_ignore(eq()).then(place()).map(|(ident, place)| AliasStmtData {
        ident,
        place,
    });
    fn statement: Statement = choice((alias_stmt().map(StatementData::AliasStmt), assign().map(StatementData::Assign))).then_ignore(nl())
    ;
    // NOTE: does not allow blank newlines between comments
    fn commented_statement: CommentedStatement = comment().repeated().collect().then(statement()).map(|(comment, statement)| CommentedStatementData { comment, statement });
    pub fn file: SourceFile =
        commented_statement()
        .padded_by(nl().repeated())
        .repeated()
        .collect()
        .recover_with(via_parser(none_of(Nl).repeated().then_ignore(just(Nl)).to(vec![])))
        .map(|stmts| SourceFileData { commented_statements: stmts }).then_ignore(end());

}

#[cfg(test)]
mod test {
    use super::*;

    #[track_caller]
    fn ok<'a, O>(input: &'a str, parser: impl CSTParser<'a, O>) -> O {
        parse_node(input, parser).unwrap()
    }

    #[track_caller]
    fn err<'a, O>(
        input: &'a str,
        parser: impl CSTParser<'a, O>,
    ) -> ParseResult<O, Rich<'a, Token>> {
        let res = parse_node(input, parser);
        assert!(res.has_errors());
        res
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
        ok("\n", nl());
        ok("A1 = 5\n", assign().then_ignore(just(Nl)));
        ok("A1 = 5\n", statement());
    }

    #[test]
    fn error() {
        let recover = none_of(Nl)
            .repeated()
            .then_ignore(just(Nl))
            .to(Vec::<usize>::new())
            // .into_iter()
        ;
        ok("unknown = foo\n", recover);
        let res = err("A1 = 5\nunknown = foo", file());
        assert_eq!(res.output().unwrap(), &ok("A1 = 5\n", file()));
    }
}
