# service-atlas

Minimal service that generates a service overview homepage from Certificate Transparency (CT) logs.

> **Experimental branch:** a port of the Go backend on `main` to Rust, with no crates: only the standard library, compiled with plain `rustc`, no Cargo. The standard library has no TLS, so the HTTPS requests go through the `curl` binary. For self-hosting use `main`. How the implementations compare is measured on the [`benchmark`](https://github.com/dkarv/service-atlas/tree/benchmark) branch.

![Screenshot of the service overview](.github/assets/screenshot.png)

## Philosophy

With AI-assisted programming it has become easy to build large, complicated systems that nobody can maintain or keep a full overview of. This project is a fun counter initiative: every file stays at **150 lines or less**, including the docs, config and vendored CSS, so the whole project can still be read and verified by hand.

<!-- loc:start -->
| File | Lines | Description |
| --- | ---: | --- |
| **Backend** | **349** | |
| `backend/json.rs` | 112 | JSON parser and string encoder |
| `backend/main.rs` | 110 | crt.sh lookup, service checks, cache |
| `backend/http.rs` | 66 | HTTPS requests through curl, HTTP server, static files |
| `backend/html.rs` | 61 | Favicon and manifest links, URL resolution |
| **Frontend** | **291** | |
| `frontend/blades.min.css` | 144 | Vendored Blades CSS (Pico fork) |
| `frontend/main.js` | 73 | Loads, sorts and renders the services |
| `frontend/style.css` | 42 | Custom styles on top of Blades |
| `frontend/index.html` | 32 | Page skeleton and card template |
| **Dockerfile** | **17** | |
| `Dockerfile` | 17 | Alpine container image with curl |
| **Total** | **657** | |
<!-- loc:end -->


## Features

- Derives the base domain from the page's hostname (works behind reverse proxy with `*.yourdomain.com`).
- Queries [crt.sh](https://crt.sh) for all subdomains of that domain.
- Caches results in `./cache/<domain>.json` and refetches once they are older than 1 day.
- Serves a static `index.html` that loads the subdomain list via `/api/subdomains`.
- JSON API: `GET /api/subdomains?domain=yourdomain.com`

No configuration files, no environment variables. Just run and access via your domain.


## Quickstart

### Build & run locally

```bash
rustc --edition 2024 -O -o service-atlas backend/main.rs && ./service-atlas
```

Needs Rust 1.85 or newer and `curl` on the `PATH`. The frontend is embedded into the binary, the cache is kept in `cache/` in the working directory.

Open `http://localhost:8080` in your browser.

### Docker

```bash
docker build -t service-atlas .
docker run --rm -p 8080:8080 -v service-atlas-cache:/app/cache service-atlas
```

The image is `alpine` with `curl` and `tini`, running as the unprivileged user `nobody`. `tini` is there because the standard library can't handle signals, so the binary as PID 1 would ignore SIGTERM. The published `ghcr.io/dkarv/service-atlas` images are built from `main`.

## Differences from the Go version

- An empty list is `[]` instead of `null`, and the API sends `application/json` instead of `text/plain`.
- Error messages are curl's and timestamps have second precision.
- Every request starts a `curl` process, and at most 64 sites are probed at once.
- HTML entities in links are only decoded for `&amp;`, `&lt;`, `&gt;`, `&quot;` and `&#39;`.


## Experiments

`main` stays the Go version for self-hosting. The `experiments/*` branches port the same service to other languages and technologies, such as Kotlin on the JVM and as a GraalVM native image, to see what each choice costs. Every push to `main` or an experiment benchmarks it: image size, build time, startup, RAM, throughput and lines of code, with the same API output checked. See the [benchmark results](https://dkarv.github.io/service-atlas/) and the branch [`benchmark`](https://github.com/dkarv/service-atlas/tree/benchmark) for how they are measured.
