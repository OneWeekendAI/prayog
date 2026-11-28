//! Where icons come from. The tool layer does no IO itself: a host (`IconHost`) reads local files, keeps the on-disk
//! cache and does the one HTTP GET an Iconify name needs. Tests plug in `MemIconHost`; wasm gets `NullIconHost`.
use crate::outcome::{Result, ToolError};
use crate::scene::edit_distance;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub const ICONIFY: &str = "https://api.iconify.design";

pub trait IconHost: Send {
    /// Text of a local `.svg` file: absolute, or relative to the workspace root.
    fn read_file(&self, path: &str) -> Result<String>;
    /// A cached download (`lucide/heart.svg`, `lucide/_licence.txt`), if present.
    fn cache_get(&self, key: &str) -> Option<String>;
    fn cache_put(&mut self, key: &str, text: &str) -> Result<()>;
    /// Blocking GET of `url` returning the body. Errors carry the HTTP status text (`HTTP 404`) when there is one.
    fn http_get(&self, url: &str) -> Result<String>;
}

/// No files, cache or network (the default, and what wasm gets).
pub struct NullIconHost;
impl IconHost for NullIconHost {
    fn read_file(&self, _: &str) -> Result<String> {
        Err("reading icon files is not available here; pass the SVG text as `svg`".into())
    }
    fn cache_get(&self, _: &str) -> Option<String> {
        None
    }
    fn cache_put(&mut self, _: &str, _: &str) -> Result<()> {
        Ok(())
    }
    fn http_get(&self, _: &str) -> Result<String> {
        Err("network access is not available here".into())
    }
}

/// In-memory host for tests: canned responses per URL, a file table, a cache, and a log of requests made.
#[derive(Clone, Default)]
pub struct MemIconHost {
    pub files: BTreeMap<String, String>,
    pub responses: BTreeMap<String, String>,
    pub cache: Arc<Mutex<BTreeMap<String, String>>>,
    pub requests: Arc<Mutex<Vec<String>>>,
}
impl IconHost for MemIconHost {
    fn read_file(&self, path: &str) -> Result<String> {
        self.files.get(path).cloned().ok_or_else(|| ToolError(format!("cannot read {path}: no such file")))
    }
    fn cache_get(&self, key: &str) -> Option<String> {
        self.cache.lock().ok()?.get(key).cloned()
    }
    fn cache_put(&mut self, key: &str, text: &str) -> Result<()> {
        if let Ok(mut c) = self.cache.lock() {
            c.insert(key.to_string(), text.to_string());
        }
        Ok(())
    }
    fn http_get(&self, url: &str) -> Result<String> {
        if let Ok(mut r) = self.requests.lock() {
            r.push(url.to_string());
        }
        match self.responses.iter().find(|(k, _)| url.starts_with(k.as_str())) {
            Some((_, body)) if body == "404" => Err("HTTP 404".into()),
            Some((_, body)) => Ok(body.clone()),
            None => Err(ToolError(format!("connection failed: {url} is not reachable"))),
        }
    }
}

/// `prefix:name` of an Iconify icon; lowercase letters, digits and `-` only (it ends up in a URL and a cache path).
pub fn split_name(name: &str) -> Result<(&str, &str)> {
    let bad = || ToolError(format!("icon name `{name}` must look like `prefix:icon`, for example `lucide:heart` or `tabler:rocket` (lowercase letters, digits and `-`; icon_search finds names)"));
    let (p, i) = name.split_once(':').ok_or_else(bad)?;
    let ok = |s: &str| !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if ok(p) && ok(i) { Ok((p, i)) } else { Err(bad()) }
}

fn offline_hint(what: &str, e: &str) -> ToolError {
    ToolError(format!(
        "cannot reach api.iconify.design for {what}: {e}. Offline? Icons you used before are cached under <PRAYOG_ROOT>/.cache/icons and work without a network; otherwise pass the drawing yourself as `svg` (SVG text) or `file` (a .svg path)"
    ))
}

/// Percent-encode a query value.
pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// SVG text and licence of an Iconify icon: from the cache, else fetched once and cached.
pub fn fetch_icon(host: &mut dyn IconHost, name: &str) -> Result<(String, Option<String>)> {
    let (prefix, icon) = split_name(name)?;
    let key = format!("{prefix}/{icon}.svg");
    let svg = match host.cache_get(&key) {
        Some(s) => s,
        None => {
            let url = format!("{ICONIFY}/{prefix}/{icon}.svg");
            let body = host.http_get(&url).map_err(|e| {
                if e.0.contains("404") {
                    ToolError(format!("no icon `{name}` on Iconify{}", near_hint(host, prefix, icon)))
                } else {
                    offline_hint(&format!("`{name}`"), &e.0)
                }
            })?;
            if !body.contains("<svg") {
                return Err(ToolError(format!("Iconify has no icon `{name}`{}", near_hint(host, prefix, icon))));
            }
            host.cache_put(&key, &body)?;
            body
        }
    };
    let lkey = format!("{prefix}/_licence.txt");
    let licence = match host.cache_get(&lkey) {
        Some(l) => (!l.is_empty()).then_some(l),
        None => {
            let found = host
                .http_get(&format!("{ICONIFY}/collections?prefixes={}", url_encode(prefix)))
                .ok()
                .and_then(|b| serde_json::from_str::<serde_json::Value>(&b).ok())
                .and_then(|v| {
                    let l = v.get(prefix)?.get("license")?;
                    l.get("spdx").or_else(|| l.get("title")).and_then(|x| x.as_str()).map(str::to_string)
                });
            if let Some(l) = &found {
                let _ = host.cache_put(&lkey, l);
            }
            found
        }
    };
    Ok((svg, licence))
}

/// ` did you mean `lucide:heart`?` by comparing with the collection's icon names (else a search); a plain pointer to
/// `icon_search` when nothing is close or the network fails.
fn near_hint(host: &dyn IconHost, prefix: &str, icon: &str) -> String {
    let mut names: Vec<String> = Vec::new();
    if let Ok(body) = host.http_get(&format!("{ICONIFY}/collection?prefix={}", url_encode(prefix))) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) {
            let mut take = |a: Option<&serde_json::Value>| names.extend(a.and_then(|x| x.as_array()).into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)));
            take(v.get("uncategorized"));
            for cat in v.get("categories").and_then(|c| c.as_object()).into_iter().flat_map(|m| m.values()) {
                take(Some(cat));
            }
        }
    }
    if names.is_empty() {
        let url = format!("{ICONIFY}/search?query={}&prefix={}&limit=32", url_encode(icon), url_encode(prefix));
        names = host.http_get(&url).map(|b| parse_search(&b)).unwrap_or_default().into_iter().filter_map(|n| n.split_once(':').map(|(_, i)| i.to_string())).collect();
    }
    let near = names.iter().map(|n| (n, edit_distance(icon, n))).min_by_key(|(_, d)| *d).filter(|(_, d)| *d <= 3.max(icon.len() / 3));
    match near {
        Some((n, _)) => format!("; did you mean `{prefix}:{n}`?"),
        None => " (icon_search finds names)".into(),
    }
}

fn parse_search(body: &str) -> Vec<String> {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| v.get("icons").and_then(|i| i.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()))
        .unwrap_or_default()
}

/// Top icon names for a free-text query.
pub fn search(host: &dyn IconHost, query: &str, limit: usize, prefix: Option<&str>) -> Result<Vec<String>> {
    let mut url = format!("{ICONIFY}/search?query={}&limit={limit}", url_encode(query));
    if let Some(p) = prefix {
        url.push_str(&format!("&prefix={}", url_encode(p)));
    }
    let body = host.http_get(&url).map_err(|e| offline_hint("the search", &e.0))?;
    serde_json::from_str::<serde_json::Value>(&body).map_err(|e| ToolError(format!("unexpected answer from Iconify: {e}")))?;
    Ok(parse_search(&body))
}
