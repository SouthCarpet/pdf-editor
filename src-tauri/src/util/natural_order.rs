//! The order that a person expects: "row 2" stands before "row 10".

/// A number comes before a text. A number with more digits is higher.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Number(usize, String),
    Text(String),
}

/// Sorts texts with their numbers as numbers. "07" and "7" are equal here, so
/// a sort also needs the text itself.
pub fn natural_key(text: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let is_number = first.is_ascii_digit();
        let end = rest.find(|c: char| c.is_ascii_digit() != is_number);
        let (part, left) = rest.split_at(end.unwrap_or(rest.len()));
        let digits = part.trim_start_matches('0');
        parts.push(match is_number {
            true => Part::Number(digits.len(), digits.into()),
            false => Part::Text(part.into()),
        });
        rest = left;
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::natural_key;

    #[test]
    fn numbers_in_a_text_count_as_numbers() {
        let mut names = [
            "row 10",
            "row 2",
            "row 2 b",
            "Date",
            "row 1.10",
            "row 1.9",
            "12",
            "row 007",
            "",
            "žeton 1",
            // More digits than any number type holds.
            "row 99999999999999999999999999999999999999999",
        ];
        names.sort_by_key(|name| natural_key(name));
        assert_eq!(
            names,
            [
                "",
                "12",
                "Date",
                "row 1.9",
                "row 1.10",
                "row 2",
                "row 2 b",
                "row 007",
                "row 10",
                "row 99999999999999999999999999999999999999999",
                "žeton 1",
            ]
        );
    }
}
