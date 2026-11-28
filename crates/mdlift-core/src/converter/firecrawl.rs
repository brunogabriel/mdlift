use std::{path::Path, time::Duration};

use anyhow::{Context, Result, bail, ensure};
use reqwest::{Client, header, multipart};
use serde_json::{Value, json};
use tokio::io::AsyncReadExt;

use super::Converter;

const ENDPOINT: &str = "https://api.firecrawl.dev/v2/parse";
const MAX_BYTES: u64 = 50_000_000;

pub struct Firecrawl {
    client: Client,
    authorization: header::HeaderValue,
    endpoint: String,
}

impl Firecrawl {
    pub fn supports_path(path: &Path) -> bool {
        mime(path).is_some()
    }

    pub fn new(api_key: &str) -> Result<Self> {
        Self::with_endpoint(api_key, ENDPOINT)
    }

    // Private: production always sends credentials to the official HTTPS endpoint.
    fn with_endpoint(api_key: &str, endpoint: &str) -> Result<Self> {
        ensure!(!api_key.trim().is_empty(), "FIRECRAWL_API_KEY is not set");
        let mut authorization =
            header::HeaderValue::from_str(&format!("Bearer {}", api_key.trim()))
                .map_err(|_| anyhow::anyhow!("Invalid FIRECRAWL_API_KEY"))?;
        authorization.set_sensitive(true);
        Ok(Self {
            client: Client::builder()
                .connect_timeout(Duration::from_secs(30))
                .timeout(Duration::from_secs(300))
                .redirect(reqwest::redirect::Policy::none())
                .build()?,
            authorization,
            endpoint: endpoint.to_owned(),
        })
    }
}

fn mime(path: &Path) -> Option<&'static str> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "pdf" => Some("application/pdf"),
        "html" | "htm" | "xhtml" => Some("text/html"),
        "docx" => Some("application/vnd.openxmlformats-officedocument.wordprocessingml.document"),
        "doc" => Some("application/msword"),
        "xlsx" => Some("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        "xls" => Some("application/vnd.ms-excel"),
        "pptx" => Some("application/vnd.openxmlformats-officedocument.presentationml.presentation"),
        "ppt" => Some("application/vnd.ms-powerpoint"),
        "odt" => Some("application/vnd.oasis.opendocument.text"),
        "ods" => Some("application/vnd.oasis.opendocument.spreadsheet"),
        "odp" => Some("application/vnd.oasis.opendocument.presentation"),
        "rtf" => Some("application/rtf"),
        "epub" => Some("application/epub+zip"),
        "csv" => Some("text/csv"),
        "docm" | "xlsm" | "xlsb" | "pptm" => Some("application/octet-stream"),
        _ => None,
    }
}

impl Converter for Firecrawl {
    fn supports(&self, path: &Path) -> bool {
        mime(path).is_some()
    }

    async fn convert(&self, path: &Path) -> Result<String> {
        let mime = mime(path).context("File format is not supported by Firecrawl")?;
        let file = tokio::fs::File::open(path)
            .await
            .context("Failed to open file")?;
        ensure!(
            file.metadata().await?.len() <= MAX_BYTES,
            "File exceeds 50 MB"
        );
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1).read_to_end(&mut bytes).await?;
        ensure!(bytes.len() as u64 <= MAX_BYTES, "File exceeds 50 MB");
        let name = path
            .file_name()
            .context("File has no name")?
            .to_string_lossy();
        let part = multipart::Part::bytes(bytes)
            .file_name(name.into_owned())
            .mime_str(mime)?;
        let form = multipart::Form::new()
            .text(
                "options",
                json!({"onlyMainContent": true, "formats": ["markdown"]}).to_string(),
            )
            .part("file", part);
        let response = self
            .client
            .post(&self.endpoint)
            .header(header::AUTHORIZATION, self.authorization.clone())
            .multipart(form)
            .send()
            .await
            .context("Failed to connect to Firecrawl")?;
        let status = response.status();
        if !status.is_success() {
            // Do not echo remote bodies: they can contain secrets or document content.
            let hint = match status.as_u16() {
                401 | 403 => "check FIRECRAWL_API_KEY and its permissions",
                402 => "check your account credits",
                413 => "file exceeds the service upload limit",
                429 => "rate limit reached; try again later",
                _ => "the service rejected the conversion",
            };
            bail!("Firecrawl HTTP {}: {hint}", status.as_u16());
        }
        let body: Value = response
            .json()
            .await
            .context("Invalid JSON response from Firecrawl")?;
        ensure!(
            body.get("success").and_then(Value::as_bool) == Some(true),
            "Firecrawl reported a conversion failure"
        );
        body.pointer("/data/markdown")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .context("Firecrawl response is missing data.markdown")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };

    fn server(status: &str, body: &str) -> (String, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}/v2/parse", listener.local_addr().unwrap());
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut request = Vec::new();
            let mut buffer = [0; 4096];
            loop {
                let count = stream.read(&mut buffer).unwrap();
                assert!(count > 0, "connection closed before request completed");
                request.extend_from_slice(&buffer[..count]);
                if let Some(index) = request.windows(4).position(|part| part == b"\r\n\r\n") {
                    let headers = String::from_utf8_lossy(&request[..index]);
                    let length: usize = headers
                        .lines()
                        .find_map(|line| {
                            let (name, value) = line.split_once(':')?;
                            name.eq_ignore_ascii_case("content-length")
                                .then(|| value.trim().parse().unwrap())
                        })
                        .unwrap();
                    if request.len() >= index + 4 + length {
                        break;
                    }
                }
            }
            stream.write_all(response.as_bytes()).unwrap();
            String::from_utf8(request).unwrap()
        });
        (endpoint, handle)
    }

    #[tokio::test]
    async fn sends_authenticated_multipart_and_extracts_only_markdown() -> Result<()> {
        let root = tempfile::tempdir()?;
        let file = root.path().join("contract.PDF");
        std::fs::write(&file, "%PDF-test-content")?;
        let (endpoint, server) = server(
            "200 OK",
            r##"{"success":true,"data":{"markdown":"# Contract\n","metadata":{"title":"ignored"}}}"##,
        );
        let converter = Firecrawl::with_endpoint("test-secret", &endpoint)?;
        assert!(converter.supports(&file));
        assert_eq!(converter.convert(&file).await?, "# Contract\n");
        let request = server.join().unwrap();
        assert!(request.starts_with("POST /v2/parse HTTP/1.1"));
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer test-secret")
        );
        assert!(request.contains("multipart/form-data; boundary="));
        assert!(request.contains("name=\"file\"; filename=\"contract.PDF\""));
        assert!(request.contains("application/pdf"));
        assert!(request.contains("%PDF-test-content"));
        assert!(request.contains(r#""formats":["markdown"]"#));
        assert!(request.contains(r#""onlyMainContent":true"#));
        Ok(())
    }

    #[tokio::test]
    async fn handles_http_json_and_service_failures_without_leaking_body() -> Result<()> {
        let root = tempfile::tempdir()?;
        let file = root.path().join("document.pdf");
        std::fs::write(&file, "test")?;
        for (status, body, expected) in [
            ("401 Unauthorized", r#"{"error":"test-secret"}"#, "401"),
            ("429 Too Many Requests", r#"{"error":"test-secret"}"#, "429"),
            ("500 Internal Server Error", "test-secret", "500"),
            ("200 OK", "not json test-secret", "Invalid JSON"),
            (
                "200 OK",
                r#"{"success":false,"error":"test-secret"}"#,
                "failure",
            ),
            ("200 OK", r#"{"success":true,"data":{}}"#, "data.markdown"),
        ] {
            let (endpoint, server) = server(status, body);
            let converter = Firecrawl::with_endpoint("test-secret", &endpoint)?;
            let error = format!("{:#}", converter.convert(&file).await.unwrap_err());
            assert!(error.contains(expected), "{error}");
            assert!(!error.contains("test-secret"));
            server.join().unwrap();
        }
        Ok(())
    }

    #[tokio::test]
    async fn rejects_large_files_unsupported_formats_and_invalid_keys_before_http() -> Result<()> {
        assert!(Firecrawl::new(" ").is_err());
        assert!(Firecrawl::new("bad\nkey").is_err());
        let converter = Firecrawl::new("test-secret")?;
        assert!(!converter.supports(Path::new(".env")));
        assert!(converter.convert(Path::new("notes.txt")).await.is_err());
        let root = tempfile::tempdir()?;
        let path = root.path().join("large.pdf");
        std::fs::File::create(&path)?.set_len(MAX_BYTES + 1)?;
        assert!(
            converter
                .convert(&path)
                .await
                .unwrap_err()
                .to_string()
                .contains("50 MB")
        );
        Ok(())
    }
}
