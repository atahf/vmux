use std::sync::LazyLock;

use base64::Engine;
use regex::Regex;
use tauri::Url;

use crate::web::html_tags::{attributes, tags_named};

const SIZE_SHARP_IN_THE_SIDEBAR_ON_2X_SCREENS: u32 = 64;
const TOUCH_ICONS_AFTER_ALL_FAVICONS: u32 = 10;

static LINK_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)<link\b[^>]*>").expect("a valid pattern"));
static SIZE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(\d+)x(\d+)").expect("a valid pattern"));
static ENTITY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)&(amp|#x2f|#47|quot);").expect("a valid pattern"));
static SVG_ADDRESS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\.svg(?:$|[?#])").expect("a valid pattern"));

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconCandidate {
    pub url: String,
    pub size: Option<u32>,
    pub scalable: bool,
    pub touch: bool,
}

fn decoded_entities(text: &str) -> String {
    ENTITY
        .replace_all(text, |entity: &regex::Captures<'_>| {
            match entity[1].to_ascii_lowercase().as_str() {
                "amp" => "&",
                "quot" => "\"",
                _ => "/",
            }
        })
        .into_owned()
}

fn largest_size(sizes: &str) -> Option<u32> {
    SIZE.captures_iter(sizes)
        .filter_map(|size| {
            let width: u32 = size[1].parse().ok()?;
            let height: u32 = size[2].parse().ok()?;
            Some(width.max(height))
        })
        .max()
}

pub fn resolve_http_url(href: &str, base_url: &str) -> Option<String> {
    let url = Url::parse(base_url).ok()?.join(href).ok()?;
    matches!(url.scheme(), "https" | "http").then(|| url.to_string())
}

pub fn parse_icon_links(html: &str, base_url: &str) -> Vec<IconCandidate> {
    tags_named(&LINK_TAG, html)
        .filter_map(|tag| {
            let attrs = attributes(tag);
            let rel = attrs
                .get("rel")
                .map(|rel| rel.to_lowercase())
                .unwrap_or_default();
            let rel: Vec<&str> = rel.split_whitespace().collect();
            let touch = rel
                .iter()
                .any(|token| token.starts_with("apple-touch-icon"));
            let is_single_colour_silhouette = rel.contains(&"mask-icon");
            let is_icon = rel.contains(&"icon") || touch;
            if is_single_colour_silhouette || !is_icon {
                return None;
            }
            let href = decoded_entities(attrs.get("href").map_or("", String::as_str));
            let href = href.trim();
            if href.is_empty() {
                return None;
            }
            let url = resolve_http_url(href, base_url)?;
            let sizes = attrs
                .get("sizes")
                .map(|sizes| sizes.to_lowercase())
                .unwrap_or_default();
            let kind = attrs
                .get("type")
                .map(|kind| kind.to_lowercase())
                .unwrap_or_default();
            let scalable =
                sizes.contains("any") || kind == "image/svg+xml" || SVG_ADDRESS.is_match(&url);
            Some(IconCandidate {
                url,
                size: largest_size(&sizes),
                scalable,
                touch,
            })
        })
        .collect()
}

fn sort_key(icon: &IconCandidate) -> (u32, i64) {
    const SCALABLE: u32 = 0;
    const BIG_ENOUGH: u32 = 1;
    const TOO_SMALL: u32 = 2;
    const UNKNOWN_SIZE: u32 = 3;
    let kind = if icon.touch {
        TOUCH_ICONS_AFTER_ALL_FAVICONS
    } else {
        0
    };
    if icon.scalable {
        return (kind + SCALABLE, 0);
    }
    let Some(size) = icon.size else {
        return (kind + UNKNOWN_SIZE, 0);
    };
    let smallest_first = i64::from(size);
    let largest_first = -i64::from(size);
    if size >= SIZE_SHARP_IN_THE_SIDEBAR_ON_2X_SCREENS {
        (kind + BIG_ENOUGH, smallest_first)
    } else {
        (kind + TOO_SMALL, largest_first)
    }
}

pub fn rank_icons(candidates: &[IconCandidate]) -> Vec<IconCandidate> {
    let mut ranked = candidates.to_vec();
    ranked.sort_by_key(sort_key);
    ranked
}

pub fn favicon_candidates(html: &str, page_url: &str) -> Vec<String> {
    let mut urls: Vec<String> = rank_icons(&parse_icon_links(html, page_url))
        .into_iter()
        .map(|icon| icon.url)
        .collect();
    urls.extend(resolve_http_url("/favicon.ico", page_url));
    let mut seen = std::collections::HashSet::new();
    urls.retain(|url| seen.insert(url.clone()));
    urls
}

pub fn image_type_from_content(bytes: &[u8]) -> Option<&'static str> {
    let signatures: [(&[u8], usize, &str); 4] = [
        (&[0x89, 0x50, 0x4e, 0x47], 0, "image/png"),
        (&[0x00, 0x00, 0x01, 0x00], 0, "image/x-icon"),
        (&[0xff, 0xd8, 0xff], 0, "image/jpeg"),
        (&[0x47, 0x49, 0x46, 0x38], 0, "image/gif"),
    ];
    let starts_with = |signature: &[u8], offset: usize| {
        bytes.get(offset..offset + signature.len()) == Some(signature)
    };
    if let Some((_, _, mime)) = signatures
        .iter()
        .find(|(signature, offset, _)| starts_with(signature, *offset))
    {
        return Some(mime);
    }
    if starts_with(b"RIFF", 0) && starts_with(b"WEBP", 8) {
        return Some("image/webp");
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)])
        .trim_start()
        .to_lowercase();
    let is_svg = head.starts_with("<svg") || (head.starts_with("<?xml") && head.contains("<svg"));
    is_svg.then_some("image/svg+xml")
}

pub fn to_data_url(bytes: &[u8], mime: &str) -> String {
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    format!("data:{mime};base64,{encoded}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "https://www.example.com/watch/1";

    #[test]
    fn finds_icons_and_resolves_them_against_the_page() {
        let html = r#"<link rel="icon" href="/favicon-32.png" sizes="32x32">
            <link rel="mask-icon" href="/mask.svg">
            <link rel="stylesheet" href="/site.css">
            <link rel="apple-touch-icon" href="https://cdn.example.com/touch.png" sizes="180x180">
            <link rel="shortcut icon" href="icons/logo.svg">"#;
        let found = parse_icon_links(html, PAGE);
        let urls: Vec<&str> = found.iter().map(|icon| icon.url.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://www.example.com/favicon-32.png",
                "https://cdn.example.com/touch.png",
                "https://www.example.com/watch/icons/logo.svg",
            ]
        );
        assert_eq!(found[0].size, Some(32));
        assert!(found[1].touch);
        assert!(found[2].scalable);
    }

    #[test]
    fn prefers_scalable_then_sharp_enough_then_the_largest_of_the_small_ones() {
        let html = r#"<link rel="apple-touch-icon" href="/touch.svg">
            <link rel="icon" href="/16.png" sizes="16x16">
            <link rel="icon" href="/32.png" sizes="32x32">
            <link rel="icon" href="/192.png" sizes="192x192">
            <link rel="icon" href="/96.png" sizes="96x96">
            <link rel="icon" href="/logo.svg">"#;
        assert_eq!(
            favicon_candidates(html, PAGE),
            [
                "https://www.example.com/logo.svg",
                "https://www.example.com/96.png",
                "https://www.example.com/192.png",
                "https://www.example.com/32.png",
                "https://www.example.com/16.png",
                "https://www.example.com/touch.svg",
                "https://www.example.com/favicon.ico",
            ]
        );
    }

    #[test]
    fn falls_back_to_the_conventional_favicon_only_once() {
        let html = r#"<link rel="icon" href="/favicon.ico">"#;
        assert_eq!(
            favicon_candidates(html, PAGE),
            ["https://www.example.com/favicon.ico"]
        );
        assert_eq!(
            favicon_candidates("", PAGE),
            ["https://www.example.com/favicon.ico"]
        );
    }

    #[test]
    fn skips_icons_that_are_not_web_addresses() {
        let html =
            r#"<link rel="icon" href="data:image/png;base64,AAAA"><link rel="icon" href="">"#;
        assert!(parse_icon_links(html, PAGE).is_empty());
    }

    #[test]
    fn tells_image_types_from_their_bytes() {
        assert_eq!(
            image_type_from_content(&[0x89, 0x50, 0x4e, 0x47, 0]),
            Some("image/png")
        );
        assert_eq!(
            image_type_from_content(&[0, 0, 1, 0, 1]),
            Some("image/x-icon")
        );
        assert_eq!(
            image_type_from_content(b"RIFF\0\0\0\0WEBPVP8 "),
            Some("image/webp")
        );
        assert_eq!(
            image_type_from_content(b"  <svg xmlns=\"\"/>"),
            Some("image/svg+xml")
        );
        assert_eq!(
            image_type_from_content(b"<?xml version=\"1.0\"?><svg/>"),
            Some("image/svg+xml")
        );
        assert_eq!(image_type_from_content(b"<!doctype html>"), None);
        assert_eq!(image_type_from_content(&[]), None);
    }

    #[test]
    fn makes_data_urls() {
        assert_eq!(
            to_data_url(b"hi", "image/png"),
            "data:image/png;base64,aGk="
        );
    }
}
