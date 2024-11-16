use std::{collections::HashSet, path::Path};

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::parse2;
use ungrammar::{Grammar, Node, Rule, Token};

fn main() {
    let grammar: Grammar = include_str!("ast.ungram").parse().unwrap();
    let mut walker = GrammarWalker {
        ast: AstSrc::default(),
    };
    for n in grammar.iter() {
        walker.lower_node(&grammar, n);
    }
    println!("{:?}", walker.ast.nodes);
    let src = generate(walker.ast);
    println!("{src}");
    let pretty = prettyplease::unparse(&parse2(src).unwrap());
    println!("{pretty}");
    let dst = Path::new(&std::env::var("OUT_DIR").unwrap()).join("ast.rs");
    std::fs::write(dst, pretty).unwrap();
}

/// It's hard to generate tokens as-we-go. Instead add an IR for items in the ungrammar.
///
/// I really wish this were part of `ungrammar` itself...
#[derive(Default, Debug)]
struct AstSrc {
    tokens: HashSet<String>,
    nodes: Vec<AstItem>,
}

#[derive(Debug)]
struct AstItem {
    name: String,
    kind: AstItemKind,
}

#[derive(Debug)]
enum AstItemKind {
    Struct(Vec<Field>),
    Enum(Vec<Variant>),
}

#[derive(Debug)]
enum Variant {
    Token(String),
    Node(String),
}

#[derive(Debug)]
enum Field {
    Token {
        label: String,
        cardinality: Cardinality,
    },
    Node {
        label: String,
        ty: String,
        cardinality: Cardinality,
    },
}

#[derive(Debug)]
enum Cardinality {
    Optional,
    Single,
    Many,
}

use Cardinality::*;

struct GrammarWalker {
    ast: AstSrc,
}

impl GrammarWalker {
    fn lower_node(&mut self, grammar: &Grammar, n: Node) {
        let mut acc = vec![];
        let node = &grammar[n];
        self.lower_rule(grammar, &mut acc, &node.rule, &node.name, None);
        if acc.is_empty() {
            return; // this was an enum
        }
        self.ast.nodes.push(AstItem {
            name: node.name.clone(),
            kind: AstItemKind::Struct(acc),
        });
    }

    fn lower_token(
        &mut self,
        grammar: &Grammar,
        t: Token,
        label: Option<&str>,
        cardinality: Cardinality,
    ) -> Option<Field> {
        let token = &grammar[t];
        let Some(kind) = token.name.strip_prefix('#') else {
            return None;
        };
        let name = match label {
            Some(s) => s.into(),
            None => to_lower_snake_case(kind),
        };
        self.ast.tokens.insert(kind.to_owned());
        Some(Field::Token {
            cardinality,
            label: name,
        })
    }

    fn lower_rule(
        &mut self,
        grammar: &Grammar,
        acc: &mut Vec<Field>,
        rule: &Rule,
        name: &str,
        label: Option<&str>,
    ) {
        let field = match *rule {
            Rule::Labeled {
                ref label,
                ref rule,
            } => {
                self.lower_rule(grammar, acc, rule, name, Some(label));
                return;
            }
            Rule::Node(n) => {
                let nested = &grammar[n];
                let name = match label {
                    Some(s) => s.into(),
                    None => to_lower_snake_case(&nested.name),
                };
                Field::Node {
                    label: name,
                    ty: nested.name.clone(),
                    cardinality: Single,
                }
            }
            Rule::Token(t) => match self.lower_token(grammar, t, label, Cardinality::Single) {
                Some(field) => field,
                None => return,
            },
            Rule::Rep(ref inner) => match **inner {
                Rule::Node(n) => {
                    let ty = &grammar[n].name;
                    let name = match label {
                        Some(s) => s.into(),
                        None => pluralize(&to_lower_snake_case(&ty)),
                    };
                    Field::Node {
                        label: name,
                        ty: ty.into(),
                        cardinality: Many,
                    }
                }
                Rule::Token(t) => {
                    let Some(field) = self.lower_token(grammar, t, label, Cardinality::Many) else {
                        return;
                    };
                    field
                }
                _ => panic!(
                    "{}: unhandled Rule::Rep (repeated with '*'): {:?}\nInner: {:?}",
                    name, rule, inner
                ),
            },
            Rule::Alt(ref rules) => {
                let mut variants = vec![];
                for rule in rules {
                    match *rule {
                        Rule::Node(n) => {
                            let ty = &grammar[n].name;
                            variants.push(Variant::Node(ty.clone()));
                        }
                        Rule::Token(n) => {
                            let ty = &grammar[n].name;
                            if let Some(data) = ty.strip_prefix('#') {
                                self.ast.tokens.insert(data.to_owned());
                                variants.push(Variant::Token(to_pascal_case(data)));
                            }
                        }
                        _ => panic!("unhandled variant {rule:?} for enum {name}"),
                    }
                }
                self.ast.nodes.push(AstItem {
                    name: name.into(),
                    kind: AstItemKind::Enum(variants),
                });
                return;
            }
            Rule::Opt(ref rule) => return self.lower_rule(grammar, acc, rule, name, label),
            Rule::Seq(ref rules) => {
                for rule in rules {
                    self.lower_rule(grammar, acc, rule, name, label);
                }
                return;
            }
        };
        acc.push(field);
    }
}

// const EXCLUDED: &[&str] = &[
//     "int",
// ];

fn generate(ast: AstSrc) -> TokenStream {
    let mut acc = quote! {
        use crate::grammar::Spanned;
    };
    for node in ast.nodes {
        let name = format_ident!("{}", node.name);
        let data = format_ident!("{}Data", node.name);
        let kind = format_ident!("{}", to_upper_snake_case(&node.name));
        let item = match node.kind {
            AstItemKind::Struct(fields) => {
                let fields = fields.iter().map(|f| match f {
                    Field::Token { label, cardinality } => {
                        // let ty = format_ident!("{}", to_pascal_case(label));
                        let name = format_ident!("{label}");
                        let ty = match cardinality {
                            Cardinality::Single => quote! { Spanned<()> },
                            Cardinality::Optional => quote! { Option<Spanned<()>> },
                            Cardinality::Many => quote! { Vec<Spanned<()>> },
                        };
                        quote! {
                            pub #name: #ty,
                        }
                    }
                    Field::Node {
                        label: name,
                        ty,
                        cardinality,
                    } => {
                        let name = format_ident!("{name}");
                        let ty = format_ident!("{ty}");
                        let (ret_ty, mapper) = match cardinality {
                            Many => (quote! { Vec<#ty> }, quote! { .collect() }),
                            Single => (quote! { #ty }, quote! {.next().unwrap() }),
                            Optional => (quote! { Option<#ty> }, quote! { .next() }),
                        };
                        quote! {
                           pub #name: #ret_ty,
                        }
                    }
                });
                let debug = to_upper_snake_case(&node.name);
                quote! {
                    #[derive(Clone, PartialEq, Eq)]
                   pub struct #data {
                       #(#fields)*
                   }
                   pub type #name = Spanned<#data>;
                   impl std::fmt::Debug for #data {
                       fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                           f.write_str(#debug)
                       }
                   }
                }
            }
            AstItemKind::Enum(variants) => {
                let (variants, names): (Vec<_>, Vec<_>) = variants
                    .iter()
                    .map(|v| match v {
                        Variant::Node(name) => {
                            let kind = format_ident!("{}", to_upper_snake_case(name));
                            let name = format_ident!("{name}");
                            let variant = quote! {
                                #name(#name)
                            };
                            (variant, (name, kind))
                        }
                        Variant::Token(name) => {
                            let kind = format_ident!("{}", to_upper_snake_case(name));
                            let ty = format_ident!("{}", to_pascal_case(name));
                            let name = format_ident!("{name}");
                            let variant = quote! {
                                #name(Spanned<()>)
                            };
                            (variant, (name, kind))
                        }
                    })
                    .unzip();
                let (names, kinds): (Vec<_>, Vec<_>) = names.into_iter().unzip();
                quote! {
                    #[derive(Clone, Debug, PartialEq, Eq)]
                    pub enum #data {
                        #(#variants),*
                    }
                   pub type #name = Spanned<#data>;
                }
            }
        };
        acc.extend(item);
    }

    let tokens = ast
        .tokens
        .into_iter()
        .map(|t| format_ident!("{}", to_pascal_case(&t)));
    acc
}

// blatently taken from rust-analyzer
fn pluralize(s: &str) -> String {
    format!("{s}s")
}

fn to_lower_snake_case(s: &str) -> String {
    let mut buf = String::with_capacity(s.len());
    let mut prev = false;
    for c in s.chars() {
        if c.is_ascii_uppercase() && prev {
            buf.push('_')
        }
        prev = true;

        buf.push(c.to_ascii_lowercase());
    }
    buf
}

fn to_upper_snake_case(s: &str) -> String {
    let mut buf = String::with_capacity(s.len());
    let mut prev = false;
    for c in s.chars() {
        if c.is_ascii_uppercase() && prev {
            buf.push('_')
        }
        prev = true;

        buf.push(c.to_ascii_uppercase());
    }
    buf
}

fn to_pascal_case(s: &str) -> String {
    let mut buf = String::with_capacity(s.len());
    let mut prev_is_underscore = true;
    for c in s.chars() {
        if c == '_' {
            prev_is_underscore = true;
        } else if prev_is_underscore {
            buf.push(c.to_ascii_uppercase());
            prev_is_underscore = false;
        } else {
            buf.push(c.to_ascii_lowercase());
        }
    }
    buf
}
