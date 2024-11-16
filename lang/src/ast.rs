#![allow(unused)]
include!(concat!(env!("OUT_DIR"), "/ast.rs"));

// leafs! {
//     fn eq: () = just('=').ignored();
//     fn nl: () = just('\n').ignored();
//     fn int: i64 = text::int(10).from_str().unwrapped();
//     fn colon: () = just(':').ignored();
//     fn dollar: () = just('$').ignored();
//     fn alias_tok: () = just("alias").ignored();
//     fn enum_tok: () = just("enum").ignored();
//     fn ident: Token = chumsky::text::ident().map(|s: &str| Token::Ident(s.into()));
//     // note that we don't have any string escapes
//     fn str: String = none_of('"').repeated().collect().delimited_by(just('"'), just('"'));
//     fn comment: () = just("//").then(none_of('\n').repeated()).then(nl()).ignored();
// }

use logos::Logos;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Logos)]
#[logos(skip r"[ \t\f]+")]
pub enum Token {
    Error,

    #[token("=")]
    Eq,
    #[token("\n")]
    Nl,
    #[token("$")]
    Dollar,
    #[token(":")]
    Colon,
    #[token("alias")]
    Alias,
    #[token("enum")]
    Enum,
    #[regex(r#"//[^\n]*\n"#)]
    Comment,
    // note that we don't have any string escapes
    #[regex(r#""[^"]*""#)]
    Str,
    #[regex(r#"\p{XID_Start}\p{XID_Continue}*"#)]
    Ident,
    #[regex("[a-zA-Z]+[0-9]+")]
    Cell, // TODO: use (row, column) from app crate
    #[regex("[0-9]+")]
    Int,
    // TODO: interning
    // Str(String),
    // Ident(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn assert_ok(src: &str) -> SourceFile {
        let parse = crate::parse(src);
        assert!(parse.errors.is_empty(), "{:?}", parse.errors);
        parse.root.unwrap()
    }

    // #[test]
    // fn basic() {
    //     let actual = assert_ok("A1 = 5\n");
    //     let expected = SourceFile {
    //         statements: vec![Statement::Assign(Assign {
    //             place: Place::Cell(Token::Cell("A1".into())),
    //             expr: Expr::Literal(Literal::Int(Token::Int(5))),
    //         })],
    //     };
    //     assert_eq!(actual, expected);
    // }
}
