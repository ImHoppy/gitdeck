//! HTTPS to a Forgejo host's API with fj's token, read for each call and dropped after it.

use gitcore::commands::forgejo::{auth, Method, Request};
use std::{path::PathBuf, time::Duration};

const TIMEOUT: Duration = Duration::from_secs(30);
/// An answer past this is not a page of PRs.
const MAX_BYTES: u64 = 32 * 1024 * 1024;

/// Where fj keeps `keys.json`: its data folder, as the `directories` crate places it.
pub fn keys_file() -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    if cfg!(windows) {
        env("APPDATA").map(|d| d.join("forgejo-cli").join("forgejo-cli").join("data").join("keys.json"))
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|h| h.join("Library/Application Support/forgejo-cli/keys.json"))
    } else {
        env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local/share"))).map(|d| d.join("forgejo-cli/keys.json"))
    }
}

pub async fn logins() -> Vec<auth::Login> {
    let Some(file) = keys_file() else { return Vec::new() };
    tokio::fs::read(file).await.map(|b| auth::parse_keys(&b)).unwrap_or_default()
}

pub async fn token(host: &str) -> Option<String> {
    logins().await.into_iter().find(|l| l.host.eq_ignore_ascii_case(host)).map(|l| l.token)
}

pub struct Answer {
    pub status: u16,
    pub body: Vec<u8>,
}

impl Answer {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// Forgejo's `{"message": …}`, else the status.
    pub fn error(&self) -> String {
        #[derive(serde::Deserialize)]
        struct Message {
            message: String,
        }
        match serde_json::from_slice::<Message>(&self.body) {
            Ok(m) if !m.message.is_empty() => m.message,
            _ => format!("HTTP {}", self.status),
        }
    }
}

pub enum Payload {
    Json(Vec<u8>),
    /// One file as `multipart/form-data`, the way Forgejo takes attachments.
    File { name: String, bytes: Vec<u8> },
}

pub async fn send(host: &str, token: String, req: Request, file: Option<Payload>) -> Result<Answer, String> {
    let url = format!("https://{host}/api/v1/{}", req.path);
    let payload = file.or(req.body.map(Payload::Json));
    let method = req.method;
    tokio::task::spawn_blocking(move || call(&url, method, &token, payload)).await.map_err(|e| e.to_string())?
}

fn call(url: &str, method: Method, token: &str, payload: Option<Payload>) -> Result<Answer, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(TIMEOUT)).http_status_as_error(false).build().into();
    let auth = format!("token {token}");
    let answer = match (method, payload) {
        (Method::Get, _) => agent.get(url).header("Authorization", &auth).header("Accept", "application/json").call(),
        (Method::Delete, _) => agent.delete(url).header("Authorization", &auth).call(),
        (m, payload) => {
            let req = match m {
                Method::Patch => agent.patch(url),
                _ => agent.post(url),
            }
            .header("Authorization", &auth)
            .header("Accept", "application/json");
            match payload {
                Some(Payload::Json(body)) => req.header("Content-Type", "application/json").send(&body[..]),
                Some(Payload::File { name, bytes }) => {
                    let boundary = format!("gitdeck{:016x}", rand::random::<u64>());
                    let body = multipart(&boundary, &name, &bytes);
                    req.header("Content-Type", &format!("multipart/form-data; boundary={boundary}")).send(&body[..])
                }
                None => req.send_empty(),
            }
        }
    };
    let resp = answer.map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    let body = resp.into_body().with_config().limit(MAX_BYTES).read_to_vec().map_err(|e| e.to_string())?;
    Ok(Answer { status, body })
}

fn multipart(boundary: &str, name: &str, bytes: &[u8]) -> Vec<u8> {
    let name = name.replace(['"', '\r', '\n'], "");
    let mut body = format!("--{boundary}\r\nContent-Disposition: form-data; name=\"attachment\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n").into_bytes();
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_and_multipart() {
        assert_eq!(Answer { status: 404, body: br#"{"message":"repo not found"}"#.to_vec() }.error(), "repo not found");
        assert_eq!(Answer { status: 502, body: b"<html>".to_vec() }.error(), "HTTP 502");
        let body = String::from_utf8(multipart("b", "a\".png", b"PNG")).unwrap();
        assert!(body.starts_with("--b\r\n") && body.contains("filename=\"a.png\"") && body.ends_with("PNG\r\n--b--\r\n"));
    }
}
