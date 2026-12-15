//! The host's `fj` (forgejo-cli) logins: gitdeck never stores a token, it reads fj's for one
//! request at a time. `keys.json` holds one token per host.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const USER_PATH: &str = "user";

/// A host fj is logged in to. Not `Serialize`: the token never leaves gitd.
#[derive(Clone, PartialEq, Eq)]
pub struct Login {
    pub host: String,
    pub token: String,
}

impl std::fmt::Debug for Login {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Login").field("host", &self.host).finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ForgejoAvailability {
    Ready { host: String, login: String },
    /// fj's token for the host is refused: `fj auth login` again on the host.
    Failed { host: String, message: String },
}

#[derive(Deserialize)]
struct Keys {
    #[serde(default)]
    hosts: HashMap<String, Key>,
}

#[derive(Deserialize)]
struct Key {
    #[serde(default)]
    token: String,
}

/// The logins in fj's `keys.json`, sorted by host; hosts without a token are left out.
pub fn parse_keys(out: &[u8]) -> Vec<Login> {
    let Ok(keys) = serde_json::from_slice::<Keys>(out) else { return Vec::new() };
    let mut logins: Vec<Login> = keys
        .hosts
        .into_iter()
        .filter(|(_, k)| !k.token.is_empty())
        .map(|(host, k)| Login { host: host.to_ascii_lowercase(), token: k.token })
        .collect();
    logins.sort_by(|a, b| a.host.cmp(&b.host));
    logins
}

#[derive(Deserialize)]
struct Me {
    login: String,
}

/// `GET /user`: the token's account.
pub fn parse_user(out: &[u8]) -> Result<String, serde_json::Error> {
    Ok(serde_json::from_slice::<Me>(out)?.login)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_of_each_host() {
        let keys = br#"{"hosts":{"Git.Example.org":{"type":"Application","token":"t1"},"empty.org":{"type":"Application","token":""}},"aliases":{},"default_ssh":[]}"#;
        let logins = parse_keys(keys);
        assert_eq!(logins, [Login { host: "git.example.org".into(), token: "t1".into() }]);
        assert!(!format!("{:?}", logins[0]).contains("t1"));
        assert!(parse_keys(b"not json").is_empty());
        assert_eq!(parse_user(br#"{"id":1,"login":"alice","is_admin":false}"#).unwrap(), "alice");
    }
}
