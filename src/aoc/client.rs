use super::throttle::RequestThrottle;
use anyhow::{Context, Result, bail, ensure};
use reqwest::blocking::{Client, Response};
use reqwest::header::{COOKIE, HeaderMap, HeaderValue, LOCATION};
use reqwest::redirect::Policy;
use reqwest::{StatusCode, Url};
use std::time::Duration;

const BASE_URL: &str = "https://adventofcode.com";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

pub struct AocClient {
    client: Client,
    base_url: Url,
    throttle: RequestThrottle,
}

impl AocClient {
    pub fn new(token: &str, throttle: RequestThrottle) -> Result<Self> {
        Self::with_base_url(token, BASE_URL, throttle)
    }

    fn with_base_url(token: &str, base_url: &str, throttle: RequestThrottle) -> Result<Self> {
        let token = token.trim();

        ensure!(!token.is_empty(), "Session token is empty");

        ensure!(
            token.bytes().all(|byte| {
                byte.is_ascii_graphic() && !matches!(byte, b'"' | b',' | b';' | b'\\')
            }),
            "Session token contains invalid cookie characters"
        );

        let base_url = Url::parse(base_url).context("Invalid Advent of Code base URL")?;

        let mut cookie =
            HeaderValue::from_str(&format!("session={token}")).context("Invalid session cookie")?;

        cookie.set_sensitive(true);

        let mut headers = HeaderMap::new();

        headers.insert(COOKIE, cookie);

        let user_agent = format!(
            "{}/{} ({})",
            env!("CARGO_PKG_NAME"),
            env!("CARGO_PKG_VERSION"),
            env!("CARGO_PKG_REPOSITORY"),
        );

        ensure!(
            !env!("CARGO_PKG_REPOSITORY").is_empty(),
            "Prancer repository URL is not configured"
        );

        let client = Client::builder()
            .default_headers(headers)
            .user_agent(user_agent)
            .timeout(REQUEST_TIMEOUT)
            .redirect(Policy::none())
            .retry(reqwest::retry::never())
            .build()
            .context("Failed to create Advent of Code client")?;

        Ok(Self {
            client,
            base_url,
            throttle,
        })
    }

    fn get(&self, path: &str) -> Result<Response> {
        ensure!(
            path.starts_with('/') && !path.starts_with("//"),
            "Invalid Advent of Code request path"
        );

        let url = self
            .base_url
            .join(path)
            .context("Failed to construct Advent of Code URL")?;

        ensure!(
            url.origin() == self.base_url.origin(),
            "Advent of Code request origin mismatch"
        );

        self.throttle.acquire()?;

        self.client
            .get(url)
            .send()
            .context("Failed to contact Advent of Code")
    }

    fn ensure_success(response: Response) -> Result<Response> {
        match response.status() {
            StatusCode::OK => Ok(response),

            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
                bail!("Advent of Code authentication or access denied")
            }

            StatusCode::NOT_FOUND => {
                bail!("Advent of Code resource not found")
            }

            StatusCode::TOO_MANY_REQUESTS => {
                bail!("Advent of Code request rate limit exceeded")
            }

            status if status.is_redirection() => {
                bail!("Unexpected Advent of Code redirect: {status}")
            }

            status if status.is_server_error() => {
                bail!("Advent of Code server error: {status}")
            }

            status => {
                bail!("Unexpected Advent of Code response: {status}")
            }
        }
    }
    pub fn validate_session(&self) -> Result<bool> {
        let response = self.get("/settings")?;

        match response.status() {
            StatusCode::UNAUTHORIZED => Ok(false),

            StatusCode::FOUND | StatusCode::SEE_OTHER if self.is_login_redirect(&response) => {
                Ok(false)
            }

            _ => {
                let response = Self::ensure_success(response)?;

                let body = response
                    .text()
                    .context("Failed to read Advent of Code settings")?;

                ensure!(
                    body.contains("/auth/logout\""),
                    "Unexpected Advent of Code settings response"
                );

                Ok(true)
            }
        }
    }

    fn is_login_redirect(&self, response: &Response) -> bool {
        response
            .headers()
            .get(LOCATION)
            .and_then(|location| location.to_str().ok())
            .and_then(|location| response.url().join(location).ok())
            .is_some_and(|url| {
                url.origin() == self.base_url.origin() && url.path() == "/auth/login"
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::thread::{self, JoinHandle};
    use std::time::Instant;
    use tempfile::{TempDir, tempdir};

    const TOKEN: &str = "test-session-token";

    fn throttle(dir: &TempDir) -> RequestThrottle {
        RequestThrottle::new(dir.path().join("last-request"))
    }

    fn mock_server(
        status: &str,
        headers: &[(&str, &str)],
        body: &str,
    ) -> (String, JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();

        listener.set_nonblocking(true).unwrap();

        let address = listener.local_addr().unwrap();

        let mut response = format!(
            "HTTP/1.1 {status}\r\n\
             Content-Length: {}\r\n\
             Connection: close\r\n",
            body.len(),
        );

        for (name, value) in headers {
            response.push_str(&format!("{name}: {value}\r\n"));
        }

        response.push_str("\r\n");
        response.push_str(body);

        let worker = thread::spawn(move || {
            let start = Instant::now();

            let mut stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,

                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(
                            start.elapsed() < Duration::from_secs(5),
                            "Mock server did not receive a connection",
                        );

                        thread::sleep(Duration::from_millis(5));
                    }

                    Err(error) => panic!("{error}"),
                }
            };

            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();

            stream
                .set_write_timeout(Some(Duration::from_secs(5)))
                .unwrap();

            let mut request = String::new();

            {
                let mut reader = BufReader::new(&mut stream);

                loop {
                    let mut line = String::new();

                    let bytes = reader.read_line(&mut line).unwrap();

                    if bytes == 0 || line == "\r\n" {
                        break;
                    }

                    request.push_str(&line);
                }
            }

            stream.write_all(response.as_bytes()).unwrap();
            stream.flush().unwrap();

            request
        });

        (format!("http://{address}"), worker)
    }

    fn mock_client(
        status: &str,
        headers: &[(&str, &str)],
        body: &str,
    ) -> (TempDir, AocClient, JoinHandle<String>) {
        let dir = tempdir().unwrap();

        let (url, worker) = mock_server(status, headers, body);

        let client = AocClient::with_base_url(TOKEN, &url, throttle(&dir)).unwrap();

        (dir, client, worker)
    }

    fn assert_http_error(status: &str, expected: &str) {
        let (_dir, client, worker) = mock_client(status, &[], "");

        let response = client.get("/test").unwrap();

        let error = AocClient::ensure_success(response).unwrap_err();

        worker.join().unwrap();

        assert_eq!(error.to_string(), expected);
    }

    #[test]
    fn valid_token_is_accepted() {
        let dir = tempdir().unwrap();

        assert!(AocClient::new(TOKEN, throttle(&dir)).is_ok());
    }

    #[test]
    fn empty_token_is_rejected() {
        let dir = tempdir().unwrap();

        let error = AocClient::new("", throttle(&dir)).err().unwrap();

        assert_eq!(error.to_string(), "Session token is empty");
    }

    #[test]
    fn whitespace_only_token_is_rejected() {
        let dir = tempdir().unwrap();

        let error = AocClient::new(" \n\t ", throttle(&dir)).err().unwrap();

        assert_eq!(error.to_string(), "Session token is empty");
    }

    #[test]
    fn invalid_cookie_characters_are_rejected() {
        let dir = tempdir().unwrap();

        for token in [
            "invalid token",
            "invalid\ttoken",
            "invalid\ntoken",
            "invalid\rtoken",
            "invalid\"token",
            "invalid,token",
            "invalid;token",
            "invalid\\token",
            "invalid\0token",
            "invalid\u{007f}token",
            "invalidøtoken",
        ] {
            let error = AocClient::new(token, throttle(&dir)).err().unwrap();

            assert_eq!(
                error.to_string(),
                "Session token contains invalid cookie characters",
            );
        }
    }

    #[test]
    fn invalid_base_url_is_rejected() {
        let dir = tempdir().unwrap();

        let error = AocClient::with_base_url(TOKEN, "invalid-url", throttle(&dir))
            .err()
            .unwrap();

        assert_eq!(error.to_string(), "Invalid Advent of Code base URL",);
    }

    #[test]
    fn construction_does_not_create_throttle_file() {
        let dir = tempdir().unwrap();

        AocClient::new(TOKEN, throttle(&dir)).unwrap();

        assert!(!dir.path().join("last-request").exists());
    }

    #[test]
    fn request_uses_get_and_expected_path() {
        let (_dir, client, worker) = mock_client("200 OK", &[], "response");

        client.get("/2026/day/4/input").unwrap();

        let request = worker.join().unwrap();

        assert!(request.starts_with("GET /2026/day/4/input HTTP/1.1\r\n"));
    }

    #[test]
    fn request_contains_session_cookie() {
        let (_dir, client, worker) = mock_client("200 OK", &[], "");

        client.get("/test").unwrap();

        let request = worker.join().unwrap();

        assert!(
            request
                .lines()
                .any(|line| { line.eq_ignore_ascii_case(&format!("cookie: session={TOKEN}")) })
        );
    }

    #[test]
    fn surrounding_token_whitespace_is_trimmed() {
        let dir = tempdir().unwrap();

        let (url, worker) = mock_server("200 OK", &[], "");

        let client =
            AocClient::with_base_url(&format!(" \n{TOKEN}\t "), &url, throttle(&dir)).unwrap();

        client.get("/test").unwrap();

        let request = worker.join().unwrap();

        assert!(
            request
                .lines()
                .any(|line| { line.eq_ignore_ascii_case(&format!("cookie: session={TOKEN}")) })
        );
    }

    #[test]
    fn request_contains_identifying_user_agent() {
        let (_dir, client, worker) = mock_client("200 OK", &[], "");

        client.get("/test").unwrap();

        let request = worker.join().unwrap();

        let expected = format!(
            "user-agent: {}/{} ({})",
            env!("CARGO_PKG_NAME"),
            env!("CARGO_PKG_VERSION"),
            env!("CARGO_PKG_REPOSITORY"),
        );

        assert!(
            request
                .lines()
                .any(|line| { line.eq_ignore_ascii_case(&expected) })
        );
    }

    #[test]
    fn request_creates_throttle_timestamp() {
        let (dir, client, worker) = mock_client("200 OK", &[], "");

        let path = dir.path().join("last-request");

        assert!(!path.exists());

        client.get("/test").unwrap();

        worker.join().unwrap();

        assert!(path.is_file());

        assert!(
            std::fs::read_to_string(path)
                .unwrap()
                .parse::<u128>()
                .is_ok()
        );
    }

    #[test]
    fn unsuccessful_request_creates_throttle_timestamp() {
        let (dir, client, worker) = mock_client("500 Internal Server Error", &[], "");

        let response = client.get("/test").unwrap();

        assert!(AocClient::ensure_success(response).is_err());

        worker.join().unwrap();

        assert!(dir.path().join("last-request").is_file());
    }

    #[test]
    fn invalid_request_paths_are_rejected() {
        let dir = tempdir().unwrap();

        let client = AocClient::new(TOKEN, throttle(&dir)).unwrap();

        for path in [
            "",
            "settings",
            "https://example.invalid/settings",
            "//example.invalid/settings",
        ] {
            let error = client.get(path).unwrap_err();

            assert_eq!(error.to_string(), "Invalid Advent of Code request path",);
        }

        assert!(!dir.path().join("last-request").exists());
    }

    #[test]
    fn request_origin_mismatch_is_rejected() {
        let dir = tempdir().unwrap();

        let client = AocClient::new(TOKEN, throttle(&dir)).unwrap();

        let error = client.get("/\\example.invalid/settings").unwrap_err();

        assert_eq!(error.to_string(), "Advent of Code request origin mismatch",);

        assert!(!dir.path().join("last-request").exists());
    }

    #[test]
    fn redirects_are_not_followed() {
        let (_dir, client, worker) = mock_client("302 Found", &[("Location", "/other")], "");

        let response = client.get("/test").unwrap();

        worker.join().unwrap();

        assert_eq!(response.status(), StatusCode::FOUND);
    }

    #[test]
    fn successful_response_preserves_body() {
        let body = "first line\nsecond line\n\n";

        let (_dir, client, worker) = mock_client("200 OK", &[], body);

        let response = client.get("/test").unwrap();

        let response = AocClient::ensure_success(response).unwrap();

        assert_eq!(response.text().unwrap(), body);

        worker.join().unwrap();
    }

    #[test]
    fn unauthorized_response_is_rejected() {
        assert_http_error(
            "401 Unauthorized",
            "Advent of Code authentication or access denied",
        );
    }

    #[test]
    fn forbidden_response_is_rejected() {
        assert_http_error(
            "403 Forbidden",
            "Advent of Code authentication or access denied",
        );
    }

    #[test]
    fn not_found_response_is_rejected() {
        assert_http_error("404 Not Found", "Advent of Code resource not found");
    }

    #[test]
    fn rate_limited_response_is_rejected() {
        assert_http_error(
            "429 Too Many Requests",
            "Advent of Code request rate limit exceeded",
        );
    }

    #[test]
    fn redirect_response_is_rejected() {
        assert_http_error("302 Found", "Unexpected Advent of Code redirect: 302 Found");
    }

    #[test]
    fn server_error_response_is_rejected() {
        assert_http_error(
            "500 Internal Server Error",
            "Advent of Code server error: 500 Internal Server Error",
        );
    }

    #[test]
    fn unexpected_status_is_rejected() {
        assert_http_error(
            "400 Bad Request",
            "Unexpected Advent of Code response: 400 Bad Request",
        );
    }

    #[test]
    fn unexpected_success_status_is_rejected() {
        assert_http_error(
            "201 Created",
            "Unexpected Advent of Code response: 201 Created",
        );
    }

    #[test]
    fn valid_session_is_recognized() {
        let (_dir, client, worker) = mock_client(
            "200 OK",
            &[],
            r#"<a href="/2026/auth/logout">[Log Out]</a>"#,
        );

        assert!(client.validate_session().unwrap());

        let request = worker.join().unwrap();

        assert!(request.starts_with("GET /settings HTTP/1.1\r\n"));
    }

    #[test]
    fn unauthorized_session_is_invalid() {
        let (_dir, client, worker) = mock_client("401 Unauthorized", &[], "");

        assert!(!client.validate_session().unwrap());

        worker.join().unwrap();
    }

    #[test]
    fn login_redirect_indicates_invalid_session() {
        let (_dir, client, worker) = mock_client("302 Found", &[("Location", "/auth/login")], "");

        assert!(!client.validate_session().unwrap());

        worker.join().unwrap();
    }

    #[test]
    fn login_see_other_indicates_invalid_session() {
        let (_dir, client, worker) =
            mock_client("303 See Other", &[("Location", "/auth/login")], "");

        assert!(!client.validate_session().unwrap());

        worker.join().unwrap();
    }

    #[test]
    fn relative_same_origin_login_redirect_is_recognized() {
        let (_dir, client, worker) = mock_client("302 Found", &[("Location", "/auth/login")], "");

        let response = client.get("/settings").unwrap();

        assert!(client.is_login_redirect(&response));

        worker.join().unwrap();
    }

    #[test]
    fn unexpected_session_redirect_is_rejected() {
        let (_dir, client, worker) = mock_client("302 Found", &[("Location", "/other")], "");

        let error = client.validate_session().unwrap_err();

        worker.join().unwrap();

        assert_eq!(
            error.to_string(),
            "Unexpected Advent of Code redirect: 302 Found",
        );
    }

    #[test]
    fn cross_origin_login_redirect_is_rejected() {
        let (_dir, client, worker) = mock_client(
            "302 Found",
            &[("Location", "https://example.invalid/auth/login")],
            "",
        );

        let error = client.validate_session().unwrap_err();

        worker.join().unwrap();

        assert_eq!(
            error.to_string(),
            "Unexpected Advent of Code redirect: 302 Found",
        );
    }

    #[test]
    fn redirect_without_location_is_rejected() {
        let (_dir, client, worker) = mock_client("302 Found", &[], "");

        let error = client.validate_session().unwrap_err();

        worker.join().unwrap();

        assert_eq!(
            error.to_string(),
            "Unexpected Advent of Code redirect: 302 Found",
        );
    }

    #[test]
    fn unexpected_settings_body_is_rejected() {
        let (_dir, client, worker) = mock_client("200 OK", &[], "<html>Unexpected response</html>");

        let error = client.validate_session().unwrap_err();

        worker.join().unwrap();

        assert_eq!(
            error.to_string(),
            "Unexpected Advent of Code settings response",
        );
    }

    #[test]
    fn forbidden_session_check_is_an_error() {
        let (_dir, client, worker) = mock_client("403 Forbidden", &[], "");

        let error = client.validate_session().unwrap_err();

        worker.join().unwrap();

        assert_eq!(
            error.to_string(),
            "Advent of Code authentication or access denied",
        );
    }

    #[test]
    fn session_check_propagates_server_error() {
        let (_dir, client, worker) = mock_client("500 Internal Server Error", &[], "");

        let error = client.validate_session().unwrap_err();

        worker.join().unwrap();

        assert_eq!(
            error.to_string(),
            "Advent of Code server error: 500 Internal Server Error",
        );
    }

    #[test]
    fn throttle_failure_prevents_request() {
        let dir = tempdir().unwrap();

        let path = dir.path().join("last-request");

        std::fs::write(&path, "invalid").unwrap();

        let client = AocClient::new(TOKEN, throttle(&dir)).unwrap();

        let error = client.get("/settings").unwrap_err();

        assert_eq!(error.to_string(), "Invalid request timestamp");
    }
}
