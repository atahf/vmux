use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

use crate::platform::{MAX_PLATFORM_NAME_LENGTH, site_label_of};
use crate::web::html_tags::{attributes, tags_named};

static META_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)<meta\b[^>]*>").expect("a valid pattern"));
static TITLE_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<title\b[^>]*>(.*?)</title>").expect("a valid pattern"));
static ENTITY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)&(#x[\da-f]+|#\d+|[a-z]+);").expect("a valid pattern"));
static SEPARATORS_BETWEEN_A_PAGE_AND_ITS_SITE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s+[|–—·•-]\s+|:\s+").expect("a valid pattern"));

fn named_entity(name: &str) -> Option<&'static str> {
    match name.to_lowercase().as_str() {
        "amp" => Some("&"),
        "quot" => Some("\""),
        "apos" => Some("'"),
        "lt" => Some("<"),
        "gt" => Some(">"),
        "nbsp" => Some(" "),
        _ => None,
    }
}

fn decoded_entities(text: &str) -> Option<String> {
    let mut decoded = String::new();
    let mut copied_up_to = 0;
    for captures in ENTITY.captures_iter(text) {
        let whole = captures.get(0)?;
        decoded.push_str(&text[copied_up_to..whole.start()]);
        copied_up_to = whole.end();
        let body = &captures[1];
        let code_point = if let Some(hex) = body.strip_prefix("#x").or(body.strip_prefix("#X")) {
            Some(u32::from_str_radix(hex, 16).ok()?)
        } else if let Some(decimal) = body.strip_prefix('#') {
            Some(decimal.parse::<u32>().ok()?)
        } else {
            None
        };
        match code_point {
            Some(code_point) => decoded.push(char::from_u32(code_point)?),
            None => decoded.push_str(named_entity(body).unwrap_or(whole.as_str())),
        }
    }
    decoded.push_str(&text[copied_up_to..]);
    Some(decoded)
}

fn tidy(text: &str) -> Option<String> {
    let decoded = decoded_entities(text).unwrap_or_else(|| text.to_string());
    let one_line = decoded.split_whitespace().collect::<Vec<_>>().join(" ");
    (!one_line.is_empty()).then(|| one_line.chars().take(MAX_PLATFORM_NAME_LENGTH).collect())
}

fn meta_content(html: &str, wanted: impl Fn(&HashMap<String, String>) -> bool) -> Option<String> {
    let attrs = tags_named(&META_TAG, html)
        .map(attributes)
        .find(|attrs| wanted(attrs))?;
    tidy(attrs.get("content")?)
}

fn letters_and_digits(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|character| character.is_alphanumeric())
        .collect()
}

fn site_name_in_title(title: &str, page_url: &str) -> String {
    let parts: Vec<&str> = SEPARATORS_BETWEEN_A_PAGE_AND_ITS_SITE
        .split(title)
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    let label = letters_and_digits(&site_label_of(page_url).unwrap_or_default());
    let named_after_the_site = (!label.is_empty())
        .then(|| {
            parts.iter().find(|part| {
                let letters = letters_and_digits(part);
                !letters.is_empty() && (letters.contains(&label) || label.contains(&letters))
            })
        })
        .flatten();
    named_after_the_site
        .or(parts.first())
        .map_or_else(|| title.to_string(), |part| part.to_string())
}

fn attribute_is(attrs: &HashMap<String, String>, name: &str, wanted: &str) -> bool {
    attrs
        .get(name)
        .is_some_and(|value| value.eq_ignore_ascii_case(wanted))
}

pub fn name_from_page(html: &str, page_url: &str) -> Option<String> {
    let application_name = meta_content(html, |attrs| {
        attribute_is(attrs, "name", "application-name")
    });
    if application_name.is_some() {
        return application_name;
    }
    let site_name = meta_content(html, |attrs| {
        attribute_is(attrs, "property", "og:site_name")
    });
    if site_name.is_some() {
        return site_name;
    }
    let title = tidy(TITLE_TAG.captures(html)?.get(1)?.as_str())?;
    tidy(&site_name_in_title(&title, page_url))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NETFLIX: &str = "https://www.netflix.com/";

    #[test]
    fn prefers_the_application_name_then_the_site_name() {
        let html = r#"<meta name="application-name" content="Netflix">
      <meta property="og:site_name" content="Netflix Inc"><title>Home - Netflix</title>"#;
        assert_eq!(name_from_page(html, NETFLIX).as_deref(), Some("Netflix"));
        assert_eq!(
            name_from_page("<meta content='Netflix' property='og:site_name'>", NETFLIX).as_deref(),
            Some("Netflix")
        );
    }

    #[test]
    fn takes_the_part_of_the_title_named_after_the_site() {
        assert_eq!(
            name_from_page("<title>Netflix - Watch TV Shows Online</title>", NETFLIX).as_deref(),
            Some("Netflix")
        );
        assert_eq!(
            name_from_page(
                "<title>Home | Crunchyroll</title>",
                "https://www.crunchyroll.com/"
            )
            .as_deref(),
            Some("Crunchyroll")
        );
        assert_eq!(
            name_from_page(
                "<title>Prime Video: Watch movies, TV</title>",
                "https://www.primevideo.com/"
            )
            .as_deref(),
            Some("Prime Video")
        );
    }

    #[test]
    fn decodes_entities_and_keeps_names_with_dashes_inside_words() {
        assert_eq!(
            name_from_page("<title>Tom &amp; Jerry&#39;s TV</title>", "https://tj.tv/").as_deref(),
            Some("Tom & Jerry's TV")
        );
        assert_eq!(
            name_from_page("<title>Disney+</title>", "https://www.disneyplus.com/").as_deref(),
            Some("Disney+")
        );
    }

    #[test]
    fn says_nothing_when_the_page_has_no_name() {
        assert_eq!(name_from_page("<html><body></body></html>", NETFLIX), None);
        assert_eq!(name_from_page("<title>   </title>", NETFLIX), None);
    }
}
