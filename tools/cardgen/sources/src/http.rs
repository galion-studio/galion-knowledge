// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

pub const USER_AGENT: &str =
    "GalionCardgenSources/0.1 (+https://github.com/galion-studio/galion-knowledge)";

#[derive(Debug)]
pub struct Fetch {
    pub status: u16,
    pub body: String,
    pub retry_after: Option<Duration>,
}

pub struct Client {
    http: reqwest::blocking::Client,
    cache: PathBuf,
    last: Mutex<HashMap<String, Instant>>,
}

impl Client {
    pub fn new(cache: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&cache).map_err(|err| format!("cache dir: {err}"))?;
        let http = reqwest::blocking::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(45))
            .redirect(reqwest::redirect::Policy::limited(5))
            .build()
            .map_err(|err| format!("http client: {err}"))?;
        Ok(Self {
            http,
            cache,
            last: Mutex::new(HashMap::new()),
        })
    }

    pub fn get(&self, url: &str) -> Result<Fetch, String> {
        self.request("GET", url, None)
    }

    pub fn post_json(&self, url: &str, json_body: &str) -> Result<Fetch, String> {
        self.request("POST", url, Some(json_body))
    }

    fn request(&self, method: &str, url: &str, body: Option<&str>) -> Result<Fetch, String> {
        if !url.starts_with("https://") {
            return Err(format!("refusing non-https url: {url}"));
        }
        if let Some(hit) = self.read_cache(method, url, body) {
            return Ok(hit);
        }
        self.wait(url);
        let send = if method == "POST" {
            self.http
                .post(url)
                .header("content-type", "application/json")
                .header("accept", "application/json, text/plain, */*")
                .body(body.unwrap_or("").to_string())
                .send()
        } else {
            self.http
                .get(url)
                .header("accept", "application/json, application/xhtml+xml, text/html, text/plain, */*")
                .send()
        };
        let response = send.map_err(|err| format!("{method} {url}: {err}"))?;
        let status = response.status().as_u16();
        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok())
            .map(Duration::from_secs);
        let bytes = response
            .bytes()
            .map_err(|err| format!("body {url}: {err}"))?;
        if bytes.len() > 40 * 1024 * 1024 {
            return Err(format!("response too large: {url}"));
        }
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let fetch = Fetch {
            status,
            body: text,
            retry_after,
        };
        if status == 200 || status == 404 {
            self.write_cache(method, url, body, &fetch);
        }
        Ok(fetch)
    }

    fn wait(&self, url: &str) {
        let host = host_of(url);
        let gap = gap_for(&host);
        let mut last = self.last.lock().expect("rate limit lock");
        if let Some(prev) = last.get(&host).copied() {
            let elapsed = prev.elapsed();
            if elapsed < gap {
                std::thread::sleep(gap - elapsed);
            }
        }
        last.insert(host, Instant::now());
    }

    fn key(method: &str, url: &str, body: Option<&str>) -> String {
        let mut hasher = Sha256::new();
        hasher.update(method.as_bytes());
        hasher.update(b"\n");
        hasher.update(url.as_bytes());
        hasher.update(b"\n");
        if let Some(body) = body {
            hasher.update(body.as_bytes());
        }
        hex(&hasher.finalize())
    }

    fn path(&self, key: &str) -> PathBuf {
        self.cache.join(key)
    }

    fn read_cache(&self, method: &str, url: &str, body: Option<&str>) -> Option<Fetch> {
        let path = self.path(&Self::key(method, url, body));
        let bytes = fs::read(path).ok()?;
        if bytes.len() < 3 {
            return None;
        }
        let status = u16::from_le_bytes([bytes[0], bytes[1]]);
        let text = String::from_utf8_lossy(&bytes[2..]).into_owned();
        Some(Fetch {
            status,
            body: text,
            retry_after: None,
        })
    }

    fn write_cache(&self, method: &str, url: &str, body: Option<&str>, fetch: &Fetch) {
        let path = self.path(&Self::key(method, url, body));
        let mut bytes = Vec::with_capacity(2 + fetch.body.len());
        bytes.extend_from_slice(&fetch.status.to_le_bytes());
        bytes.extend_from_slice(fetch.body.as_bytes());
        let _ = fs::write(path, bytes);
    }
}

fn host_of(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_string()))
        .unwrap_or_else(|| "unknown".to_string())
}

/// Intervals follow the published rules we could read, and stay under them.
/// arXiv's legacy API, if a later caller adds it, is one request every 3 seconds.
/// Europe PMC's published cap is 10 requests per second per address.
fn gap_for(host: &str) -> Duration {
    match host {
        "export.arxiv.org" | "oaipmh.arxiv.org" | "arxiv.org" => Duration::from_secs(3),
        "www.ebi.ac.uk" | "europepmc.org" => Duration::from_millis(250),
        "openstax.org" => Duration::from_millis(500),
        "api.worldbank.org" => Duration::from_millis(300),
        "ntrs.nasa.gov" => Duration::from_secs(1),
        "api.artic.edu" => Duration::from_millis(300),
        "gutendex.com" | "www.gutenberg.org" => Duration::from_secs(1),
        "physics.nist.gov" => Duration::from_millis(500),
        _ => Duration::from_secs(1),
    }
}

fn hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0xf) as usize] as char);
    }
    out
}

pub fn retryable(status: u16) -> bool {
    status == 429 || (500..600).contains(&status)
}
