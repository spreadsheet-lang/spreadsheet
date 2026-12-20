#![allow(unused)]
include!(concat!(env!("OUT_DIR"), "/ast.rs"));

#[cfg(test)]
mod tests {
    use cstree::interning::TokenInterner;
    use logos::Logos;

    use super::*;
    use crate::{
        grammar::Token,
        parser::{Parse, SyntaxNode},
    };

    #[track_caller]
    fn ok(src: &str) -> Parse {
        let parse = crate::parse(src);
        assert_eq!(parse.errors, vec![]);
        parse
    }

    #[test]
    // this just verifies we can do basic operations with the AST
    fn basic() {
        let input = "A1 = 5\n";
        let parse = dbg!(ok(input));
        let root = parse.red_tree();
        let green_tree = root.green();
        assert_eq!(u32::from(green_tree.text_len()), input.len() as u32);
        assert_eq!(green_tree.children().len(), 1);

        let assign = root
            .descendants()
            .find_map(|node| Assign::cast(node.clone()))
            .unwrap();
        eprintln!("{}", assign.syntax.debug(&parse.interner, true));
        // dbg!(assign.syntax.children_with_toke

        let place = assign.place().unwrap();
        let cell = place
            .syntax()
            .children_with_tokens()
            // TODO: all the tokens should be SyntaxToken, not SyntaxNode.
            // unfortunately this messes up enums, again. we may have to ban
            // enums from directly containing a token?
            .find_map(|c| c.into_token())
            .unwrap();
        let ident = cell.display(&parse.interner);
        assert_eq!(ident, "A1");

        // TODO: add some more examples
    }
}
