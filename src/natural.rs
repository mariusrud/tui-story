//! Natural sort: the one name order every listing uses. Runs of digits compare by value (`file2`
//! before `file10`), letters compare without case, and names that still tie (`a` and `A`, `2` and
//! `02`) fall back to their bytes, so only equal names are equal and the order is total.

use std::cmp::Ordering;

/// One piece of a name: a run of ASCII digits (leading zeros dropped) or one lower-cased character.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Token<'a> {
    /// A character that sorts before the digits (space, punctuation below `0`).
    Before(char),
    /// A number, ordered by its length and then its digits, which is its value.
    Number(usize, &'a str),
    /// Any other character.
    After(char),
}

fn tokens(s: &str) -> Vec<Token<'_>> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        if c.is_ascii_digit() {
            let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
            let digits = rest[..end].trim_start_matches('0');
            out.push(Token::Number(digits.len(), digits));
            rest = &rest[end..];
        } else {
            out.extend(c.to_lowercase().map(|l| if l < '0' { Token::Before(l) } else { Token::After(l) }));
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// The natural order of two names.
pub fn natural(a: &str, b: &str) -> Ordering {
    tokens(a).cmp(&tokens(b)).then_with(|| a.cmp(b))
}
