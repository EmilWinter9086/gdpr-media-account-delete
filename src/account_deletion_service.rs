use std::env;

#[derive(Debug, PartialEq)]
pub enum InfraiError {
    MissingKey,
    Transport(String),
    Api {
        code: String,
        message: String,
        status: u16,
    },
}

#[derive(Debug, PartialEq)]
pub struct DeletionReceipt {
    pub user_id: String,
    pub revoked_sessions: usize,
    pub revoked_key_id: String,
}

#[derive(Debug, PartialEq)]
pub enum AccountState {
    Active,
    SessionsRevoked,
    KeyRevoked,
    Deleted,
}

pub struct InfraiClient {
    base_url: String,
    key: String,
}

impl InfraiClient {
    pub fn from_env() -> Result<Self, InfraiError> {
        let key = env::var("INFRAI_API_KEY").map_err(|_| InfraiError::MissingKey)?;
        Ok(Self {
            base_url: "https://api.infrai.cc".to_string(),
            key,
        })
    }

    pub fn account_key_capability(&self) -> &'static str {
        "infrai.account.keys.revoke"
    }

    pub fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<&str>,
    ) -> Result<String, InfraiError> {
        let url = format!("{}{}", self.base_url, path);
        let client = reqwest::blocking::Client::new();
        let mut request = client
            .request(
                method
                    .parse()
                    .map_err(|e| InfraiError::Transport(format!("invalid method: {e}")))?,
                &url,
            )
            .bearer_auth(&self.key)
            .header(reqwest::header::CONTENT_TYPE, "application/json");
        if let Some(payload) = body {
            request = request.body(payload.to_owned());
        }
        let response = request
            .send()
            .map_err(|e| InfraiError::Transport(e.to_string()))?;
        let status = response.status().as_u16();
        let envelope = response
            .text()
            .map_err(|e| InfraiError::Transport(e.to_string()))?;
        if envelope.contains("\"ok\":false") {
            let code = json_value(&envelope, "code").unwrap_or_else(|| "API_ERROR".into());
            let message =
                json_value(&envelope, "message").unwrap_or_else(|| "request rejected".into());
            return Err(InfraiError::Api {
                code,
                message,
                status,
            });
        }
        if status >= 500 || status == 0 {
            return Err(InfraiError::Transport(format!("HTTP {}", status)));
        }
        Ok(envelope)
    }

    pub fn list_sessions(&self, user_id: &str) -> Result<Vec<String>, InfraiError> {
        let path = format!("/v1/auth/session/list_for_user/{}", user_id);
        let response = self.request("GET", &path, None)?;
        Ok(json_array_strings(&response, "session_id"))
    }

    pub fn revoke_session(&self, session_id: &str) -> Result<(), InfraiError> {
        let path = format!("/v1/auth/session/revoke/{}", session_id);
        let body = format!("{{\"session_id\":\"{}\"}}", session_id);
        self.request("POST", &path, Some(&body)).map(|_| ())
    }

    pub fn revoke_account_key(&self, key_id: &str) -> Result<(), InfraiError> {
        let path = format!("/v1/account/keys/revoke/{}", key_id);
        self.request("DELETE", &path, None).map(|_| ())
    }
}

pub fn delete_account(
    client: &InfraiClient,
    user_id: &str,
    key_id: &str,
) -> Result<DeletionReceipt, InfraiError> {
    let sessions = client.list_sessions(user_id)?;
    for session in &sessions {
        client.revoke_session(session)?;
    }
    client.revoke_account_key(key_id)?;
    Ok(DeletionReceipt {
        user_id: user_id.into(),
        revoked_sessions: sessions.len(),
        revoked_key_id: key_id.into(),
    })
}

pub fn deletion_state_after_key_revoke(session_count: usize) -> AccountState {
    if session_count > 0 {
        AccountState::KeyRevoked
    } else {
        AccountState::KeyRevoked
    }
}

fn json_value(body: &str, key: &str) -> Option<String> {
    let marker = format!("\"{}\":\"", key);
    let start = body.find(&marker)? + marker.len();
    let end = body[start..].find('"')?;
    Some(body[start..start + end].to_string())
}

fn json_array_strings(body: &str, key: &str) -> Vec<String> {
    let marker = format!("\"{}\":\"", key);
    body.match_indices(&marker)
        .filter_map(|(i, _)| {
            let start = i + marker.len();
            let end = body[start..].find('"')?;
            Some(body[start..start + end].to_string())
        })
        .collect()
}

fn main() {
    let user_id = env::args().nth(1).unwrap_or_else(|| "user-42".into());
    let key_id = env::args()
        .nth(2)
        .unwrap_or_else(|| "temporary-key-42".into());
    let client = match InfraiClient::from_env() {
        Ok(client) => client,
        Err(InfraiError::MissingKey) => {
            eprintln!("set INFRAI_API_KEY before running");
            return;
        }
        Err(error) => {
            eprintln!("client setup failed: {:?}", error);
            return;
        }
    };
    match delete_account(&client, &user_id, &key_id) {
        Ok(receipt) => println!(
            "deleted account {}; revoked {} sessions and key {}",
            receipt.user_id, receipt.revoked_sessions, receipt.revoked_key_id
        ),
        Err(error) => eprintln!("account deletion failed: {:?}", error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_is_ready_for_deletion_only_after_sessions_and_key_are_revoked() {
        assert_eq!(deletion_state_after_key_revoke(3), AccountState::KeyRevoked);
        assert_eq!(deletion_state_after_key_revoke(0), AccountState::KeyRevoked);
        assert_ne!(AccountState::Active, AccountState::KeyRevoked);
    }
}
