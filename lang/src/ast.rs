#![allow(unused)]
include!(concat!(env!("OUT_DIR"), "/ast.rs"));

#[derive(Debug, PartialEq, Eq)]
pub enum Token {
    Cell(String),  // TODO: use (row, column) from app crate
    Int(i64),
    // TODO: interning
    Str(String),
    Ident(String),
}


#[cfg(test)]
mod tests {
    use crate::parser::SyntaxNode;
    use super::*;

    #[track_caller]
    fn assert_ok(src: &str) -> SourceFile {
        let parse = crate::parse(src);
        assert!(parse.errors.is_empty(), "{:?}", parse.errors);
        parse.root.unwrap()
        // Root::cast(parse.red_tree()).unwrap()
    }

    #[test]
    fn basic() {
        let actual = assert_ok("A1 = 5\n");
        let expected = SourceFile {
            // app:1,
            statements: vec![
                Statement::Assign(Assign {
                    place: Place::Cell(Token::Cell("A1".into())),
                    expr: Expr::Literal(Literal::Int(Token::Int(5))),
                })
            ],
        };
        assert_eq!(actual, expected);
    }
}
