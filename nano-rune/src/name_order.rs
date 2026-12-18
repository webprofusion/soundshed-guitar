//! The order names are listed in, the same in all three UIs: the web's is `compareNames`
//! (`core/ui/ts/resourceBrowser/nameOrder.ts`) and Nano Q's `CompareNames`
//! (`core/src/uiclient/NameOrder.h`). Leading and trailing spaces do not count, ASCII letters
//! compare without case, and a run of digits compares as a number, so "Amp 2" comes before
//! "Amp 10". Everything else compares by character code. `core/ui/data/logic-cases.json` holds
//! all three to the same answers.

use std::cmp::Ordering;

fn is_space(c: u8) -> bool {
    c == b' ' || (b'\t'..=b'\r').contains(&c)
}

fn trimmed(text: &str) -> &[u8] {
    let bytes = text.as_bytes();
    let start = bytes.iter().position(|&c| !is_space(c)).unwrap_or(bytes.len());
    let end = bytes.iter().rposition(|&c| !is_space(c)).map_or(start, |i| i + 1);
    &bytes[start..end]
}

/// The run of digits at the start of `text` without its leading zeros, and what follows it.
fn take_number(text: &[u8]) -> (&[u8], &[u8]) {
    let digits = text.iter().take_while(|c| c.is_ascii_digit()).count();
    let zeros = text[..digits].iter().take_while(|&&c| c == b'0').count();
    (&text[zeros..digits], &text[digits..])
}

pub fn compare_names(left: &str, right: &str) -> Ordering {
    let (mut a, mut b) = (trimmed(left), trimmed(right));

    while let (Some(&ca), Some(&cb)) = (a.first(), b.first()) {
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            let (number_a, rest_a) = take_number(a);
            let (number_b, rest_b) = take_number(b);
            let order = number_a.len().cmp(&number_b.len()).then_with(|| number_a.cmp(number_b));

            if order != Ordering::Equal {
                return order;
            }

            (a, b) = (rest_a, rest_b);
            continue;
        }

        let order = ca.to_ascii_lowercase().cmp(&cb.to_ascii_lowercase());

        if order != Ordering::Equal {
            return order;
        }

        (a, b) = (&a[1..], &b[1..]);
    }

    a.len().cmp(&b.len())
}
