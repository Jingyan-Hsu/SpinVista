pub(super) fn literal(key: &str) -> String {
    if key.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        key.to_owned()
    } else {
        serde_json::to_string(key).unwrap()
    }
}

pub(super) fn append_key(formula: &mut String, key: &str) {
    let end = formula.trim_end();
    if !end.is_empty() && !end.ends_with(['+', '-', '*', '/', '(']) {
        let last = end.rsplit(['+', '-', '*', '/', '(']).next().unwrap().trim();
        if last.parse::<f64>().is_ok() && last.starts_with(|c: char| c.is_ascii_digit() || c == '.')
        {
            formula.push('*');
        } else {
            formula.push_str(" + ");
        }
    }
    formula.push_str(key);
}

#[cfg(test)]
mod tests {
    #[test]
    fn inserting_key_handles_channel_numbers_and_weights() {
        let mut s = "X_1".to_owned();
        super::append_key(&mut s, "Y");
        assert_eq!(s, "X_1 + Y");
        s.push_str(" - 2");
        super::append_key(&mut s, "Z");
        assert_eq!(s, "X_1 + Y - 2*Z");
    }

    #[test]
    fn formula_key_literals() {
        assert_eq!(super::literal("X_1"), "X_1");
        assert_eq!(super::literal("3 axis"), "\"3 axis\"");
        assert_eq!(super::literal("X-Y"), "\"X-Y\"");
        assert_eq!(super::literal("a\"b"), "\"a\\\"b\"");
    }
}
