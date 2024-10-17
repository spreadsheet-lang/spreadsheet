use lalrpop_util::lalrpop_mod;

lalrpop_mod!(#[rustfmt::skip] grammar);

pub fn parse(input: &str) -> Vec<String> {
    input.lines().map(|l| l.to_string()).collect()
}
