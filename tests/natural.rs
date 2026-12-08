//! Natural sort (story 28): numbers read as numbers, case ignored, and a total order.

use std::cmp::Ordering;

use tui_story::natural;

fn sorted(names: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = names.iter().map(|s| s.to_string()).collect();
    v.sort_by(|a, b| natural(a, b));
    v
}

#[test]
fn file2_sorts_before_file10() {
    assert_eq!(sorted(&["file10", "file2", "file1"]), ["file1", "file2", "file10"]);
}

#[test]
fn case_is_ignored() {
    assert_eq!(sorted(&["banana", "Apple", "cherry", "apple2"]), ["Apple", "apple2", "banana", "cherry"]);
    assert_eq!(sorted(&["Zeta.txt", "alpha.txt"]), ["alpha.txt", "Zeta.txt"]);
}

#[test]
fn numbers_compare_by_value_inside_names() {
    assert_eq!(
        sorted(&["Reel 10 v2", "Reel 9 v10", "Reel 9 v2", "Reel 100"]),
        ["Reel 9 v2", "Reel 9 v10", "Reel 10 v2", "Reel 100"]
    );
    assert_eq!(sorted(&["a10", "a2", "A1", "a02b", "b", "a"]), ["a", "A1", "a2", "a02b", "a10", "b"]);
}

#[test]
fn names_differing_only_in_case_or_zeros_still_have_one_order() {
    for (a, b) in [("a", "A"), ("file2", "file02"), ("Ä", "ä"), ("x 1", "x01")] {
        assert_ne!(natural(a, b), Ordering::Equal, "{a} vs {b}");
        assert_eq!(natural(a, b), natural(b, a).reverse(), "{a} vs {b}");
    }
}

#[test]
fn it_is_a_total_order() {
    let names = [
        "", "a", "A", "a1", "a01", "a1b", "a10", "a2", "A2", "b", "B10", "file 2", "file02", "file-2", "Ärger",
        "ärger", "zebra", "Zebra", "日本2", "日本10", "007", "7", "-", "_x", "x_", "1.10", "1.9", "ß", "SS", "x9y",
        "x10",
    ];
    for a in names {
        assert_eq!(natural(a, a), Ordering::Equal);
        for b in names {
            assert_eq!(natural(a, b), natural(b, a).reverse(), "antisymmetric: {a:?} {b:?}");
            if a != b {
                assert_ne!(natural(a, b), Ordering::Equal, "only equal names tie: {a:?} {b:?}");
            }
            for c in names {
                if natural(a, b) == Ordering::Less && natural(b, c) == Ordering::Less {
                    assert_eq!(natural(a, c), Ordering::Less, "transitive: {a:?} < {b:?} < {c:?}");
                }
            }
        }
    }
}
