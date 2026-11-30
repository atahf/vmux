use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

static ATTRIBUTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)([a-z][\w:-]*)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+))"#)
        .expect("a valid pattern")
});

pub fn attributes(tag: &str) -> HashMap<String, String> {
    let mut found = HashMap::new();
    for captures in ATTRIBUTE.captures_iter(tag) {
        let name = captures[1].to_lowercase();
        let value = (2..=4)
            .find_map(|group| captures.get(group))
            .map_or("", |value| value.as_str());
        found.entry(name).or_insert_with(|| value.to_string());
    }
    found
}

pub fn tags_named<'a>(pattern: &'a Regex, html: &'a str) -> impl Iterator<Item = &'a str> {
    pattern.find_iter(html).map(|tag| tag.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_quoted_and_bare_attributes_keeping_the_first_of_each() {
        let found = attributes(r#"<link REL="icon" href='/a.png' sizes=32x32 href="/b.png">"#);
        assert_eq!(found.get("rel").map(String::as_str), Some("icon"));
        assert_eq!(found.get("href").map(String::as_str), Some("/a.png"));
        assert_eq!(found.get("sizes").map(String::as_str), Some("32x32"));
    }
}
