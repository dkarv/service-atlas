# service-atlas

Minimal service that generates a service overview homepage from Certificate Transparency (CT) logs.

> **Experimental branch:** a port of the Go backend on `main` to [Blood](https://blood-lang.org), a new systems language first released in December 2026. It only uses Blood's own packages, including HTTP and TLS, no C libraries besides glibc. Blood is an early pre-alpha and its TLS is unaudited: for self-hosting use `main`. How the implementations compare is measured on the [`benchmark`](https://github.com/dkarv/service-atlas/tree/benchmark) branch.

![Screenshot of the service overview](.github/assets/screenshot.png)

## Philosophy

With AI-assisted programming it has become easy to build large, complicated systems that nobody can maintain or keep a full overview of. This project is a fun counter initiative: every file stays at **150 lines or less**, including the docs, config and vendored CSS, so the whole project can still be read and verified by hand.

<!-- loc:start -->
| File | Lines | Description |
| --- | ---: | --- |
| **Backend** | **322** | |
| `backend/services.blood` | 120 | crt.sh lookup, service checks, cache |
| `backend/fetch.blood` | 69 | Parallel HTTPS requests, redirects, CA certificates |
| `backend/package.lock` | 61 | Pinned dependencies, generated |
| `backend/main.blood` | 57 | HTTP server, static files, API |
| `backend/package.blood` | 15 | Dependencies and their permissions |
| **Frontend** | **291** | |
| `frontend/blades.min.css` | 144 | Vendored Blades CSS (Pico fork) |
| `frontend/main.js` | 73 | Loads, sorts and renders the services |
| `frontend/style.css` | 42 | Custom styles on top of Blades |
| `frontend/index.html` | 32 | Page skeleton and card template |
| **Dockerfile** | **18** | |
| `Dockerfile` | 18 | Distroless container image with glibc |
| **Total** | **631** | |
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
(cd backend && blood build -o ../service-atlas) && ./service-atlas
```

Needs [Blood](https://github.com/anomalyco/blood#get-started) 0.0.26, Clang 16 or newer and, on x86-64, a CPU from Intel Haswell or AMD Zen on. The binary reads `frontend/` and keeps the cache in `cache/`, both in the working directory.

Open `http://localhost:8080` in your browser.

### Docker

```bash
docker build -t service-atlas .
docker run --rm -p 8080:8080 -v service-atlas-cache:/app/cache service-atlas
```

The published `ghcr.io/dkarv/service-atlas` images are built from `main`.

## Differences from the Go version

- Blood only speaks TLS 1.3: services limited to TLS 1.2 are shown as unreachable.
- A CA certificate used directly as the certificate of a site is refused, even if it is trusted.
- An empty list is `[]` instead of `null`, and the API sends `application/json` instead of `text/plain`.
- The timeout of 5 seconds applies to each redirect instead of all of them together.
- Homepages over 8 MiB keep their status but get no icon or name. Go reads the first 1 MiB of any page.
- The frontend is read from disk, since Blood can't embed files.


## Experiments

`main` stays the Go version for self-hosting. The `experiments/*` branches port the same service to other languages and technologies, such as Kotlin on the JVM and as a GraalVM native image, to see what each choice costs. Every push to `main` or an experiment benchmarks it: image size, build time, startup, RAM, throughput and lines of code, with the same API output checked. See the [benchmark results](https://dkarv.github.io/service-atlas/) and the branch [`benchmark`](https://github.com/dkarv/service-atlas/tree/benchmark) for how they are measured.
