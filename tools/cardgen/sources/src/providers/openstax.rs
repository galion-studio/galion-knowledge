// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs
//
// Archive discovery follows the public catalog documented by
// johnnyrobot/openstax-cli (MIT). This file is a new Rust client.
// Book text is kept only when that book's own licence URL is CC-BY or CC0.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use serde::Deserialize;

use crate::http::{retryable, Client};
use crate::licence::creative_commons_url;
use crate::model::{PASSAGE_MAX, Topic};
use crate::text::{cap_chars, strip_html};

use super::{cited, passage, Outcome};

const CATALOG: &str = "https://openstax.org/apps/cms/api/books/?format=json";

pub struct OpenStax {
    books: Mutex<HashMap<String, Result<Arc<Loaded>, String>>>,
}

struct Loaded {
    pages: Vec<Page>,
    slug: String,
    licence_code: String,
    licence_url: String,
    revised: String,
}

struct Page {
    slug: String,
    title: String,
    xhtml: String,
}

#[derive(Deserialize)]
struct Catalog {
    books: Vec<CatBook>,
}

#[derive(Deserialize)]
struct CatBook {
    slug: String,
    #[serde(default)]
    webview_rex_link: String,
    #[serde(default)]
    webview_link: String,
}

#[derive(Deserialize)]
struct ArchiveBook {
    #[serde(default)]
    slug: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    revised: String,
    license: Option<ArchiveLicence>,
    tree: Node,
}

#[derive(Deserialize)]
struct ArchiveLicence {
    #[serde(default)]
    url: String,
}

#[derive(Deserialize)]
struct Node {
    #[serde(default)]
    id: String,
    #[serde(default)]
    slug: String,
    #[serde(default)]
    title: String,
    #[serde(rename = "toc_type", default)]
    toc_type: String,
    #[serde(default)]
    contents: Vec<Node>,
}

impl OpenStax {
    pub fn new() -> Self {
        Self {
            books: Mutex::new(HashMap::new()),
        }
    }

    pub fn fetch(
        &self,
        topic: &Topic,
        http: &Client,
        urls: &HashSet<String>,
        retrieved: &str,
    ) -> Outcome {
        let Some(index) = topic.page_index else {
            return Outcome::Miss("openstax topic has no page index".into());
        };
        let loaded = match self.book(&topic.book, http) {
            Ok(loaded) => loaded,
            Err(reason) => return reason,
        };
        let Some(page) = loaded.pages.get(index as usize) else {
            return Outcome::Miss(format!(
                "page index {index} is past the {} usable sections in {}",
                loaded.pages.len(),
                topic.book
            ));
        };
        let fetch = match http.get(&page.xhtml) {
            Ok(fetch) => fetch,
            Err(err) => return Outcome::Retry(err),
        };
        if retryable(fetch.status) {
            return Outcome::Retry(format!("openstax page http {}", fetch.status));
        }
        if fetch.status != 200 {
            return Outcome::Miss(format!("openstax page http {}", fetch.status));
        }
        let text = strip_html(&content_slice(&fetch.body));
        if text.chars().count() < 400 {
            return Outcome::Miss("openstax page had fewer than 400 characters of text".into());
        }
        let (text, truncated) = cap_chars(&text, PASSAGE_MAX);
        let page_url = format!(
            "https://openstax.org/books/{}/pages/{}",
            loaded.slug, page.slug
        );
        Outcome::Passages(vec![passage(
            "openstax",
            text,
            page_url.clone(),
            strip_html(&page.title),
            "OpenStax".into(),
            date_only(&loaded.revised),
            &loaded.licence_code,
            &loaded.licence_url,
            retrieved,
            "The archive record names no individual authors. Attribution is to OpenStax.".into(),
            truncated,
            cited(urls, &page_url),
        )])
    }

    fn book(&self, slug: &str, http: &Client) -> Result<Arc<Loaded>, Outcome> {
        if let Some(hit) = self.books.lock().expect("openstax").get(slug) {
            return match hit {
                Ok(loaded) => Ok(Arc::clone(loaded)),
                Err(err) => Err(as_outcome(err.clone())),
            };
        }
        match load_book(slug, http) {
            Ok(loaded) => {
                self.books
                    .lock()
                    .expect("openstax")
                    .insert(slug.to_string(), Ok(Arc::clone(&loaded)));
                Ok(loaded)
            }
            Err(err) => {
                if !err.starts_with("retry ") {
                    self.books
                        .lock()
                        .expect("openstax")
                        .insert(slug.to_string(), Err(err.clone()));
                }
                Err(as_outcome(err))
            }
        }
    }
}

fn load_book(slug: &str, http: &Client) -> Result<Arc<Loaded>, String> {
    let catalog = http.get(CATALOG).map_err(|err| format!("retry {err}"))?;
    if retryable(catalog.status) {
        return Err(format!("retry catalog http {}", catalog.status));
    }
    if catalog.status != 200 {
        return Err(format!("catalog http {}", catalog.status));
    }
    let catalog: Catalog = serde_json::from_str(&catalog.body)
        .map_err(|err| format!("catalog json: {err}"))?;
    let book = catalog
        .books
        .into_iter()
        .find(|book| book_slug(&book.slug) == slug)
        .ok_or_else(|| format!("openstax book {slug} is not in the catalog"))?;
    let seed = if !book.webview_rex_link.is_empty() {
        book.webview_rex_link
    } else {
        book.webview_link
    };
    if seed.is_empty() {
        return Err(format!("{slug} has no webview link"));
    }
    let page = http.get(&seed).map_err(|err| format!("retry {err}"))?;
    if retryable(page.status) {
        return Err(format!("retry webview http {}", page.status));
    }
    if page.status != 200 {
        return Err(format!("webview http {}", page.status));
    }
    let state = extract_state(&page.body)?;
    let meta = state
        .pointer("/content/book")
        .ok_or("preloaded state has no content.book")?;
    let archive_version = meta
        .get("archiveVersion")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let id = meta.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let content_version = meta
        .get("contentVersion")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if archive_version.is_empty() || id.is_empty() || content_version.is_empty() {
        return Err(format!("{slug} is missing archive metadata"));
    }
    let archive_url = format!(
        "https://openstax.org/apps/archive/{archive_version}/contents/{id}@{content_version}.json"
    );
    let archive = http.get(&archive_url).map_err(|err| format!("retry {err}"))?;
    if retryable(archive.status) {
        return Err(format!("retry archive http {}", archive.status));
    }
    if archive.status != 200 {
        return Err(format!("archive http {}", archive.status));
    }
    let archive: ArchiveBook = serde_json::from_str(&archive.body)
        .map_err(|err| format!("archive json: {err}"))?;
    let licence_url = archive
        .license
        .as_ref()
        .map(|licence| licence.url.clone())
        .unwrap_or_default();
    let licence = creative_commons_url(&licence_url).ok_or_else(|| {
        format!("{slug} licence is not an accepted CC-BY or CC0 url ({licence_url})")
    })?;
    let archive_base = format!("https://openstax.org/apps/archive/{archive_version}");
    let mut pages = Vec::new();
    collect_pages(&archive.tree, &archive, &archive_base, &mut pages);
    Ok(Arc::new(Loaded {
        pages,
        slug: book_slug(&archive.slug),
        licence_code: licence.code,
        licence_url: licence.url,
        revised: archive.revised,
    }))
}

fn collect_pages(node: &Node, book: &ArchiveBook, archive_base: &str, out: &mut Vec<Page>) {
    if !node.slug.is_empty()
        && node.toc_type == "book-content"
        && node.contents.is_empty()
        && !skip_slug(&node.slug)
    {
        let page_id = node.id.split('@').next().unwrap_or("");
        if !page_id.is_empty() {
            out.push(Page {
                slug: node.slug.clone(),
                title: node.title.clone(),
                xhtml: format!(
                    "{archive_base}/contents/{}@{}:{}.xhtml",
                    book.id,
                    encode(&book.version),
                    encode(page_id)
                ),
            });
        }
    }
    for child in &node.contents {
        collect_pages(child, book, archive_base, out);
    }
}

fn skip_slug(slug: &str) -> bool {
    let slug = slug.to_ascii_lowercase();
    if slug == "index" || slug.ends_with("-index") || slug.starts_with("index-") {
        return true;
    }
    const PARTS: &[&str] = &[
        "preface",
        "foreword",
        "acknowledg",
        "bibliography",
        "references",
        "answer-key",
        "suggested-reading",
        "review-questions",
        "critical-thinking",
        "key-terms",
        "key-equations",
        "version-history",
        "attributions",
        "appendix",
        "formula-sheet",
    ];
    PARTS.iter().any(|part| slug.contains(part))
}

fn book_slug(slug: &str) -> String {
    slug.rsplit('/').next().unwrap_or(slug).to_string()
}

fn extract_state(html: &str) -> Result<serde_json::Value, String> {
    let marker = "window.__PRELOADED_STATE__";
    let at = html
        .find(marker)
        .ok_or("preloaded state missing")?;
    let rest = &html[at + marker.len()..];
    let eq = rest.find('=').ok_or("preloaded state has no equals")?;
    let rest = rest[eq + 1..].trim_start();
    let end = rest
        .find("</script>")
        .ok_or("preloaded state has no script end")?;
    let mut slice = rest[..end].trim();
    if let Some(stripped) = slice.strip_suffix(';') {
        slice = stripped.trim();
    }
    serde_json::from_str(slice).map_err(|err| format!("preloaded state json: {err}"))
}

fn content_slice(xhtml: &str) -> &str {
    if let Some(at) = xhtml.find("data-book-content=\"true\"") {
        let start = xhtml[..at].rfind('<').unwrap_or(at);
        &xhtml[start..]
    } else {
        xhtml
    }
}

fn date_only(revised: &str) -> String {
    let date = revised.chars().take(10).collect::<String>();
    if date.len() == 10 && date.as_bytes()[4] == b'-' {
        date
    } else {
        String::new()
    }
}

fn encode(raw: &str) -> String {
    let mut out = String::new();
    for byte in raw.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn as_outcome(reason: String) -> Outcome {
    if reason.starts_with("retry ") {
        Outcome::Retry(reason)
    } else {
        Outcome::Miss(reason)
    }
}
