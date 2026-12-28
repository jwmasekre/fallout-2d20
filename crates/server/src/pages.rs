//! The built pages: the Svelte site, and the app in `/app`.

use std::path::{Path, PathBuf};

use axum::extract::Request;
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{any, MethodRouter};
use base64::{engine::general_purpose::STANDARD, Engine};
use sha2::{Digest, Sha256};
use tower_http::services::ServeDir;

use crate::config::Config;

/// The page with a book, which can be beside the app.
pub const BOOK: &str = "/book";

/// Scripts written in the page, by the hash that lets exactly those run.
fn script_hashes(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(start) = rest.find("<script") {
        rest = &rest[start..];
        let Some(open) = rest.find('>') else { break };
        let Some(end) = rest.find("</script>") else { break };
        if open < end && !rest[..open].contains(" src=") {
            out.push(format!("'sha256-{}'", STANDARD.encode(Sha256::digest(&rest.as_bytes()[open + 1..end]))));
        }
        rest = &rest[end..];
    }
    out
}

/// Only this site's own files, whatever a character's name or notes contain.
fn policy(html: &str, beside: bool) -> String {
    format!(
        "default-src 'none'; script-src 'self' 'wasm-unsafe-eval' {}; style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
         font-src 'self'; connect-src 'self'; frame-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors {}",
        script_hashes(html).join(" "),
        if beside { "'self'" } else { "'none'" }
    )
}

fn page(file: &Path, beside: bool) -> Response {
    let Ok(html) = std::fs::read_to_string(file) else {
        return (StatusCode::NOT_FOUND, "the pages haven't been built").into_response();
    };
    let policy = HeaderValue::from_str(&policy(&html, beside)).unwrap_or(HeaderValue::from_static("default-src 'none'"));
    ([(header::CONTENT_SECURITY_POLICY, policy), (header::CACHE_CONTROL, HeaderValue::from_static("no-cache"))], Html(html)).into_response()
}

/// A file, or else a page: the site finds out itself which one the address is.
pub fn service(config: &Config) -> MethodRouter {
    let web: PathBuf = config.web.clone();
    any(move |request: Request| {
        let web = web.clone();
        async move {
            if !matches!(*request.method(), Method::GET | Method::HEAD) {
                return StatusCode::METHOD_NOT_ALLOWED.into_response();
            }
            let path = request.uri().path().to_string();
            if path == "/app" {
                return axum::response::Redirect::permanent("/app/").into_response();
            }
            if path == "/app/" || path == "/app/index.html" {
                return page(&web.join("app").join("index.html"), false);
            }
            let named = path.rsplit('/').next().is_some_and(|f| f.contains('.'));
            if !named || path == "/index.html" {
                return page(&web.join("index.html"), path == BOOK);
            }
            // builds put a hash in these names, so a changed file is a new one
            let forever = path.starts_with("/_app/immutable/") || path.ends_with(".wasm") || (path.starts_with("/app/") && path.ends_with(".js"));
            match ServeDir::new(&web).append_index_html_on_directories(false).precompressed_gzip().try_call(request).await {
                Ok(found) => {
                    let mut response = found.into_response();
                    if response.status().is_success() {
                        let keep = if forever { "public, max-age=31536000, immutable" } else { "no-cache" };
                        response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static(keep));
                    }
                    response
                }
                Err(_) => StatusCode::NOT_FOUND.into_response(),
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_scripts_in_the_page_may_run() {
        let html = "<script src=\"/a.js\"></script><script type=\"module\">alert(1)</script>";
        let hashes = script_hashes(html);
        assert_eq!(hashes, [format!("'sha256-{}'", STANDARD.encode(Sha256::digest(b"alert(1)")))]);
        assert!(policy(html, false).contains(&hashes[0]) && !policy(html, true).contains("script-src 'self' 'unsafe"));
        assert!(policy(html, false).contains("frame-ancestors 'none'") && policy(html, true).contains("frame-ancestors 'self'"));
        assert!(script_hashes("<script").is_empty());
    }
}
