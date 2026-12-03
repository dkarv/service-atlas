// service-atlas in Rust: crt.sh lookup, service checks and cache. Only the standard library, no crates.
mod html;
mod http;
mod json;
use json::{J, quote};
use std::{collections::HashMap, fs, net::TcpListener, path::Path, thread, time::SystemTime};

const TTL: u64 = 24 * 3600; // subdomain list from crt.sh
const CHECK_TTL: u64 = 3600; // probe results
const ZERO: &str = "0001-01-01T00:00:00Z"; // Go's zero time, older than any other
// A service as text, in this order.
const FIELDS: [&str; 7] = ["host", "issued", "status", "error", "name", "description", "favicon"];
type Service = [String; 7];

// The time `ago` seconds before now in RFC 3339, see https://howardhinnant.github.io/date_algorithms.html
fn timestamp(ago: u64) -> String {
    let t = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs() - ago;
    let (era, doe, secs) = ((t / 86400 + 719468) / 146097, (t / 86400 + 719468) % 146097, t % 86400);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let (mp, h, m, s) = ((5 * doy + 2) / 153, secs / 3600, secs / 60 % 60, secs % 60);
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{month:02}-{day:02}T{h:02}:{m:02}:{s:02}Z", era * 400 + yoe + (month <= 2) as u64)
}

// Requests https://host and extracts its favicon and web app manifest name and description.
fn probe([host, issued, ..]: Service) -> Service {
    let r = match http::get(&format!("https://{host}"), "5") {
        Ok(r) => r,
        Err(e) => return [host, issued, "0".into(), e, "".into(), "".into(), "".into()],
    };
    // Links are resolved against the final URL, since the request may have been redirected.
    let (favicon, manifest) = html::links(&String::from_utf8_lossy(&r.body[..r.body.len().min(1 << 20)]), &r.url);
    let manifest = manifest.and_then(|url| J::parse(&http::get(&url, "5").ok()?.body));
    let field = |k| manifest.as_ref().map_or("", |m| m.str(k)).to_string();
    [host, issued, r.status.to_string(), "".into(), field("name"), field("description"), favicon.unwrap_or_default()]
}

// Lists the subdomains in the CT logs with the date of their latest certificate.
fn fetch_subdomains(domain: &str) -> Option<Vec<Service>> {
    let query = html::escape(&format!("%.{domain}"), |b| b.is_ascii_alphanumeric() || b"-._~".contains(b));
    let J::A(certs) = J::parse(&http::get(&format!("https://crt.sh/?output=json&q={query}"), "20").ok()?.body)? else {
        return None;
    };
    let (mut latest, suffix) = (HashMap::<String, &str>::new(), format!(".{domain}"));
    for c in &certs {
        for name in c.str("name_value").to_lowercase().split_whitespace() {
            // ISO timestamps compare as strings.
            let issued = c.str("not_before");
            if name.ends_with(&suffix) && !name.starts_with('*') && issued > latest.get(name).unwrap_or(&"") {
                latest.insert(name.into(), issued);
            }
        }
    }
    let service = |(host, issued): (String, &str)| {
        let mut s = Service::default();
        (s[0], s[1]) = (host, issued.into());
        s
    };
    Some(latest.into_iter().map(service).collect())
}

// Returns the probed subdomains of domain as JSON, refreshing outdated parts of the cache.
fn services(domain: &str, refresh: bool) -> String {
    // file_name keeps the domain from escaping the cache directory.
    let file = Path::new("cache").join(format!("{}.json", Path::new(domain).file_name().unwrap_or_default().display()));
    let cache = fs::read(&file).ok().and_then(|b| J::parse(&b));
    let at = |k| cache.as_ref().map(|c| c.str(k)).filter(|s| !s.is_empty()).unwrap_or(ZERO).to_string();
    let (mut fetched, mut checked) = (at("fetched_at"), at("checked_at"));
    let mut list: Vec<Service> = match cache.as_ref().and_then(|c| c.get("subdomains")) {
        Some(J::A(a)) => a.iter().map(|s| FIELDS.map(|f| s.get(f).map_or("".into(), J::text))).collect(),
        _ => vec![],
    };
    // ISO timestamps compare as strings.
    if refresh || fetched < timestamp(TTL) {
        // On errors keep the cached list, crt.sh is flaky.
        if let Some(fresh) = fetch_subdomains(domain) {
            (list, fetched, checked) = (fresh, timestamp(0), ZERO.into());
        }
    }
    let probe_all = refresh || checked < timestamp(CHECK_TTL);
    if probe_all {
        // At most 64 at once, each runs curl.
        for chunk in list.chunks_mut(64) {
            thread::scope(|t| chunk.iter_mut().for_each(|s| drop(t.spawn(|| *s = probe(std::mem::take(s))))));
        }
        checked = timestamp(0);
    }
    let list = list.iter().map(to_json).collect::<Vec<_>>().join(",");
    let (fetched, checked) = (quote(&fetched), quote(&checked));
    let json = format!("{{\"fetched_at\":{fetched},\"checked_at\":{checked},\"subdomains\":[{list}]}}");
    if probe_all {
        let _ = fs::create_dir_all("cache").and_then(|_| fs::write(&file, &json));
    }
    json
}

// Host, issued and status are always in the JSON, the other fields only if set, like Go's omitempty.
fn to_json(s: &Service) -> String {
    let fields = FIELDS.iter().zip(s).enumerate().filter(|(i, (_, v))| *i < 3 || !v.is_empty());
    let value = |i, v: &String| if i == 2 { v.parse::<u16>().unwrap_or(0).to_string() } else { quote(v) };
    let fields: Vec<_> = fields.map(|(i, (f, v))| format!("\"{f}\":{}", value(i, v))).collect();
    format!("{{{}}}", fields.join(","))
}

fn main() {
    for stream in TcpListener::bind("0.0.0.0:8080").unwrap().incoming().flatten() {
        thread::spawn(|| http::serve(stream, services));
    }
}
