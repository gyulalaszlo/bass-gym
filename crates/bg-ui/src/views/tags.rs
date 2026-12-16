//! Tag lists typed as comma-separated text.

/// `"jazz, slow ,, jazz"` → `["jazz", "slow"]`.
pub fn parse_tags(text: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for t in text.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        if !tags.iter().any(|x| x == t) {
            tags.push(t.to_owned());
        }
    }
    tags
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_cleaned_and_deduplicated() {
        assert_eq!(parse_tags("jazz, slow ,, jazz"), ["jazz", "slow"]);
        assert!(parse_tags(" ").is_empty());
    }
}
