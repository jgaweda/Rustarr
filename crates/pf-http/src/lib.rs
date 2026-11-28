//! `pf-http`: the outbound HTTP client every module uses for upstreams (ARCH 9).
//!
//! **Not built yet: task P0.11.** To build: one `reqwest` builder (rustls, connect timeout
//! 5 s, request timeout 20 s, gzip, `the platform/<version>` user agent, no cross-host
//! redirects); `Client::for_connection(&Connection)` with base URL joining, default headers and
//! a circuit breaker (opens for 30 s after 5 consecutive failures); GET retries twice on
//! connect errors and 502/503/504 (250 ms, 1 s), non-GET never retries; per-connection
//! `accept_invalid_certs`; the staging guard (`PF_SIDE_EFFECTS=off` refuses non-GET, ARCH 20.2).
//! Watch out on Windows: rustls with the aws-lc-rs provider needs cmake and NASM; prefer the
//! `ring` provider. Also needed by the host for http(s) catalog sources (`PF_MODULE_SOURCE`).
