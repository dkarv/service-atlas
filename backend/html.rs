// The favicon and web app manifest links of a page, found and resolved like the regular expressions and net/url in Go.

// The favicon and manifest URLs in body, resolved against the URL the page came from.
pub fn links(body: &str, base: &str) -> (Option<String>, Option<String>) {
    let lower = body.to_ascii_lowercase();
    let icon = |rel: &str| quoted(rel).is_some_and(|r| r.contains("icon"));
    let manifest = |rel: &str| rel.strip_prefix(['"', '\'']).unwrap_or(rel).starts_with("manifest");
    let resolved = |rel| link(body, &lower, rel).and_then(|href| resolve(base, href));
    (resolved(icon), resolved(manifest))
}

// Percent-encodes the bytes that keep rejects.
pub fn escape(s: &str, keep: fn(&u8) -> bool) -> String {
    s.bytes().map(|b| if keep(&b) { (b as char).into() } else { format!("%{b:02X}") }).collect()
}

// The quoted value at the start of s.
fn quoted(s: &str) -> Option<&str> {
    let s = s.strip_prefix(['"', '\''])?;
    s.get(..s.find(['"', '\''])?)
}

// The href of the first <link> whose rel attribute matches. The ASCII lowercase body has the same offsets.
fn link<'a>(body: &'a str, lower: &str, rel: fn(&str) -> bool) -> Option<&'a str> {
    let tag = lower.match_indices("<link").find_map(|(i, _)| {
        let tag = i..i + lower[i..].find('>')?;
        lower[tag.start + 5..tag.end].split("rel=").skip(1).any(rel).then_some(tag)
    })?;
    lower[tag.clone()].match_indices("href=").find_map(|(i, _)| {
        quoted(&body[tag.start + i + 5..]).filter(|v| !v.is_empty())
    })
}

// Resolves href against the absolute URL base like Go: entities are decoded, spaces and non-ASCII escaped.
fn resolve(base: &str, href: &str) -> Option<String> {
    let entities = [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'"), ("&amp;", "&")];
    let href = escape(&entities.iter().fold(href.into(), |s: String, (e, c)| s.replace(e, c)), u8::is_ascii_graphic);
    let is_scheme = |s: &str| s.starts_with(|c: char| c.is_ascii_alphabetic()) && !s.contains(['/', '?', '#']);
    if href.split_once(':').is_some_and(|(scheme, _)| is_scheme(scheme)) {
        return Some(href);
    }
    let (scheme, rest) = base.split_once("://")?;
    if let Some(r) = href.strip_prefix("//") {
        return Some(format!("{scheme}://{r}"));
    }
    let (host, base_path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let base_path = &base_path[..base_path.find(['?', '#']).unwrap_or(base_path.len())];
    if href.starts_with(['?', '#']) {
        return Some(format!("{scheme}://{host}{base_path}{href}"));
    }
    let (path, query) = href.split_at(href.find(['?', '#']).unwrap_or(href.len()));
    let dir = if path.starts_with('/') { "" } else { base_path.rfind('/').map_or("/", |i| &base_path[..=i]) };
    let (path, mut segments) = (format!("{dir}{path}"), vec![]);
    for s in path[1..].split('/') {
        match s { "." => {} ".." => { segments.pop(); } s => segments.push(s) }
    }
    if path.ends_with("/.") || path.ends_with("/..") {
        segments.push("");
    }
    Some(format!("{scheme}://{host}/{}{query}", segments.join("/")))
}
