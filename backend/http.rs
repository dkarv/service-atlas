// HTTP: requests through the curl binary, since the standard library has no TLS, and a small keep-alive server.
use std::io::{BufRead, BufReader, Write};
use std::{net::TcpStream, process::Command};

// The frontend is embedded into the binary, like Go's embed.
const FILES: [(&str, &[u8], &str); 4] = [
    ("/", include_bytes!("../frontend/index.html"), "text/html; charset=utf-8"),
    ("/main.js", include_bytes!("../frontend/main.js"), "text/javascript; charset=utf-8"),
    ("/style.css", include_bytes!("../frontend/style.css"), "text/css; charset=utf-8"),
    ("/blades.min.css", include_bytes!("../frontend/blades.min.css"), "text/css; charset=utf-8"),
];

pub struct Response {
    pub status: u16,
    pub url: String, // the final one, after redirects
    pub body: Vec<u8>,
}

// GET url, following redirects. Returns the response also for 4xx and 5xx, an error message if there is none.
pub fn get(url: &str, timeout: &str) -> Result<Response, String> {
    // Like Go, the CA certificates in SSL_CERT_FILE are trusted in addition to the system ones.
    let ca = std::env::var("SSL_CERT_FILE").map(|f| vec!["--cacert".into(), f]).unwrap_or_default();
    let out = Command::new("curl")
        .args(["-sSL", "--proto", "=http,https", "--max-time", timeout, "--capath", "/etc/ssl/certs"])
        .args(ca)
        .args(["-w", "\n%{http_code} %{num_redirects} %{url_effective}", url])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().into());
    }
    let split = out.stdout.iter().rposition(|&c| c == b'\n').unwrap_or(0);
    let info = String::from_utf8_lossy(&out.stdout[split + 1..]).into_owned();
    let info: Vec<&str> = info.splitn(3, ' ').chain(["", ""]).collect();
    // Without a redirect the URL stays as requested, like in Go. curl would add a / to an empty path.
    let url = if info[1] == "0" { url } else { info[2] }.into();
    Ok(Response { status: info[0].parse().unwrap_or(0), url, body: out.stdout[..split].to_vec() })
}

// Answers the requests of one connection one after the other, every response has a Content-Length.
// api(domain, refresh) answers /api/subdomains.
pub fn serve(mut stream: TcpStream, api: fn(&str, bool) -> String) -> Option<()> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    loop {
        let (mut line, mut header) = (String::new(), String::new());
        if reader.read_line(&mut line).ok()? == 0 {
            return None;
        }
        while reader.read_line(&mut header).ok()? > 2 {
            header.clear() // the headers aren't needed
        }
        let target = line.split(' ').nth(1).unwrap_or("");
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let param = |k| query.split('&').map(|p| p.split_once('=').unwrap_or((p, ""))).find(|p| p.0 == k).map(|p| p.1);
        let domain = param("domain").unwrap_or("").to_lowercase();
        let json = (path == "/api/subdomains").then(|| api(&domain, param("refresh").is_some()));
        let file = FILES.iter().find(|f| f.0 == path || (f.0 == "/" && path == "/index.html"));
        let (status, kind, body): (_, _, &[u8]) = match (&json, file) {
            (Some(json), _) => ("200 OK", "application/json", json.as_bytes()),
            (_, Some(f)) => ("200 OK", f.2, f.1),
            _ => ("404 Not Found", "text/plain; charset=utf-8", b"404 page not found\n"),
        };
        let head = format!("HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\r\n", body.len());
        stream.write_all(&[head.as_bytes(), body].concat()).ok()?;
    }
}
