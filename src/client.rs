//! Talks to GitHub. Borrows the login of `gh` and keeps the token in memory only.

use crate::config::GITHUB;
use crate::text::{self, HOUR, Ts, clean, excerpt};
use crate::ui_labels::Labels;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::fmt;
use std::process::{Command, Stdio};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(15);
const MAX_BODY: u64 = 16 * 1024 * 1024;
/// GitHub starts a new quota every hour. Nobody can tell us to wait for longer.
const MAX_WAIT: i64 = 2 * HOUR;

#[derive(Clone, Debug, PartialEq)]
pub enum FetchError {
    /// Could not connect, cut off, or timed out.
    Network(String),
    Auth(AuthError),
    /// Out of quota, or told to slow down.
    Limited {
        until: Option<Ts>,
        wait: Option<u32>,
    },
    /// GitHub failed. 502 and 504 also mean that too much was asked at once.
    Server(u16),
    /// The answer does not have the expected shape.
    Decode(String),
    /// GitHub refused the request itself.
    Rejected(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum AuthError {
    NoGh,
    NotLoggedIn { host: String },
    Expired,
    BadFakeUrl,
}

impl FetchError {
    pub fn message(&self, l: &Labels) -> String {
        match self {
            FetchError::Network(_) => l.offline.into(),
            FetchError::Auth(AuthError::NoGh) => l.no_gh.into(),
            FetchError::Auth(AuthError::NotLoggedIn { host }) => (l.not_logged_in)(host),
            FetchError::Auth(AuthError::Expired) => l.login_expired.into(),
            FetchError::Auth(AuthError::BadFakeUrl) => {
                "PRLANE_FAKE_API must start with http://127.0.0.1:".into()
            }
            FetchError::Limited { .. } => l.rate_limited.into(),
            FetchError::Server(s) => (l.server_error)(*s),
            FetchError::Decode(m) => (l.unreadable)(m),
            FetchError::Rejected(m) => (l.refused)(m),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Warning {
    /// Some organizations hide their results until single sign-on is approved.
    Sso,
    Forbidden,
    Other(String),
}

impl Warning {
    pub fn message(&self, l: &Labels) -> String {
        match self {
            Warning::Sso => l.sso_needed.into(),
            Warning::Forbidden => l.some_hidden.into(),
            Warning::Other(m) => m.clone(),
        }
    }
}

/// The answer to one query.
#[derive(Debug)]
pub struct Reply<T> {
    pub data: T,
    pub warning: Option<Warning>,
}

/// Where tests plug in recorded answers.
pub trait Transport {
    /// Sends `query` and reads the answer into `T`.
    fn send<T: DeserializeOwned>(
        &mut self,
        query: &'static str,
        vars: serde_json::Value,
    ) -> Result<Reply<T>, FetchError>;

    /// Reads the login again after it was refused.
    fn renew(&mut self) -> Result<(), FetchError> {
        Ok(())
    }
}

/// Cannot be printed, so it cannot end up in a log or on the screen by accident.
struct Token(String);

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Token(***)")
    }
}

#[derive(Debug)]
pub struct Github {
    agent: ureq::Agent,
    url: String,
    host: String,
    token: Token,
    /// A test server. It never receives the token of `gh`.
    fake: bool,
}

#[derive(Deserialize)]
#[serde(bound = "T: Deserialize<'de>")]
struct Envelope<T> {
    data: Option<T>,
    #[serde(default)]
    errors: Vec<GraphqlError>,
}

#[derive(Debug, Deserialize)]
struct GraphqlError {
    #[serde(default, rename = "type")]
    kind: Option<String>,
    #[serde(default)]
    message: String,
}

pub fn api_url(host: &str) -> String {
    if host == GITHUB {
        "https://api.github.com/graphql".into()
    } else if host.ends_with(".ghe.com") {
        format!("https://api.{host}/graphql")
    } else {
        format!("https://{host}/api/graphql")
    }
}

/// Not only the beginning, because `127.0.0.1:x@example.com` leads elsewhere.
fn is_local(url: &str) -> bool {
    url.strip_prefix("http://127.0.0.1:")
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(port, _)| port.parse::<u16>().is_ok())
}

impl Github {
    pub fn connect(host: &str) -> Result<Github, FetchError> {
        let fake = std::env::var("PRLANE_FAKE_API").ok();
        let (url, token) = match &fake {
            // For tests. Only this machine is allowed, and the real token is never used.
            Some(u) if is_local(u) => (u.clone(), Token("fake".into())),
            Some(_) => {
                return Err(FetchError::Auth(AuthError::BadFakeUrl));
            }
            None => (api_url(host), gh_token(host)?),
        };
        let tls = ureq::tls::TlsConfig::builder()
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .build();
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .https_only(fake.is_none())
            .http_status_as_error(false)
            .max_redirects(0)
            .max_idle_connections(1)
            .tls_config(tls)
            .user_agent(concat!("prlane/", env!("CARGO_PKG_VERSION")))
            .build()
            .new_agent();
        Ok(Github {
            agent,
            url,
            host: host.to_owned(),
            token,
            fake: fake.is_some(),
        })
    }
}

/// Asks `gh auth token`, which also covers variables such as `GH_TOKEN`.
fn gh_token(host: &str) -> Result<Token, FetchError> {
    let out = Command::new("gh")
        .args(["auth", "token", "--hostname", host])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    let not_logged_in = || {
        Err(FetchError::Auth(AuthError::NotLoggedIn {
            host: host.to_owned(),
        }))
    };
    match out {
        Ok(o) if o.status.success() => {
            let t = String::from_utf8_lossy(&o.stdout).trim().to_owned();
            if t.is_empty() || t.chars().any(|c| !c.is_ascii_graphic()) {
                not_logged_in()
            } else {
                Ok(Token(t))
            }
        }
        Ok(_) => not_logged_in(),
        Err(_) => Err(FetchError::Auth(AuthError::NoGh)),
    }
}

impl Transport for Github {
    fn send<T: DeserializeOwned>(
        &mut self,
        query: &'static str,
        vars: serde_json::Value,
    ) -> Result<Reply<T>, FetchError> {
        let body = serde_json::json!({ "query": query, "variables": vars }).to_string();
        let mut res = self
            .agent
            .post(&self.url)
            .header("Authorization", format!("Bearer {}", self.token.0))
            .header("Content-Type", "application/json")
            .send(body)
            .map_err(|e| FetchError::Network(e.to_string()))?;

        let head = |name: &str| {
            res.headers()
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned)
        };
        let limits = Limits {
            retry_after: head("retry-after")
                .and_then(|v| v.parse::<u32>().ok())
                .map(|s| s.min(MAX_WAIT as u32)),
            remaining: head("x-ratelimit-remaining").and_then(|v| v.parse().ok()),
            reset: head("x-ratelimit-reset")
                .and_then(|v| v.parse::<Ts>().ok())
                .map(|at| at.min(text::now() + MAX_WAIT)),
        };
        let warning = head("x-github-sso")
            .filter(|v| v.starts_with("partial-results"))
            .map(|_| Warning::Sso);
        let status = res.status().as_u16();
        let body = res.body_mut().with_config().limit(MAX_BODY).reader();
        let mut reply = read_reply(status, &limits, body)?;
        reply.warning = reply.warning.or(warning);
        Ok(reply)
    }

    fn renew(&mut self) -> Result<(), FetchError> {
        if !self.fake {
            self.token = gh_token(&self.host)?;
        }
        Ok(())
    }
}

#[derive(Debug, Default)]
pub struct Limits {
    pub retry_after: Option<u32>,
    pub remaining: Option<u32>,
    pub reset: Option<Ts>,
}

impl Limits {
    fn error(&self) -> FetchError {
        FetchError::Limited {
            until: self.reset.filter(|_| self.remaining == Some(0)),
            wait: self.retry_after,
        }
    }
}

/// Tells the outcomes of a request apart. Separate from the network, so it can be tested.
pub fn read_reply<T: DeserializeOwned>(
    status: u16,
    limits: &Limits,
    body: impl std::io::Read,
) -> Result<Reply<T>, FetchError> {
    match status {
        200 => {}
        401 => {
            return Err(FetchError::Auth(AuthError::Expired));
        }
        403 | 429 => {
            let mut text = String::new();
            let _ = std::io::Read::read_to_string(&mut body.take(4_096), &mut text);
            let slow_down = limits.retry_after.is_some()
                || limits.remaining == Some(0)
                || status == 429
                || text.to_lowercase().contains("rate limit");
            return Err(if slow_down {
                limits.error()
            } else {
                FetchError::Rejected(format!("HTTP {status}"))
            });
        }
        s if s >= 500 => return Err(FetchError::Server(s)),
        s => return Err(FetchError::Rejected(format!("HTTP {s}"))),
    }
    let env: Envelope<T> = serde_json::from_reader(std::io::BufReader::new(body)).map_err(|e| {
        if e.is_io() || e.is_eof() {
            FetchError::Network(e.to_string())
        } else {
            // Messages of serde_json can contain values, so only the place is passed on.
            FetchError::Decode(format!("line {} column {}", e.line(), e.column()))
        }
    })?;
    if env
        .errors
        .iter()
        .any(|e| matches!(e.kind.as_deref(), Some("RATE_LIMITED" | "RATE_LIMIT")))
    {
        return Err(limits.error());
    }
    match env.data {
        Some(data) => {
            // NOT_FOUND is a pull request that is gone, seen as a null in the data.
            let warning = env
                .errors
                .iter()
                .find(|e| e.kind.as_deref() != Some("NOT_FOUND"))
                .map(|e| match e.kind.as_deref() {
                    Some("FORBIDDEN") => Warning::Forbidden,
                    _ => Warning::Other(excerpt(&clean(&e.message), None, 80)),
                });
            Ok(Reply { data, warning })
        }
        None => {
            let m = env.errors.first().map_or("no reason given", |e| &e.message);
            Err(FetchError::Rejected(excerpt(&clean(m), None, 120)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn read(status: u16, limits: Limits, body: &str) -> Result<Reply<Value>, FetchError> {
        read_reply(status, &limits, body.as_bytes())
    }

    #[test]
    fn urls() {
        assert_eq!(api_url("github.com"), "https://api.github.com/graphql");
        assert_eq!(api_url("acme.ghe.com"), "https://api.acme.ghe.com/graphql");
        assert_eq!(api_url("git.acme.jp"), "https://git.acme.jp/api/graphql");
    }

    #[test]
    fn tells_limits_from_refusals() {
        let l = || Limits {
            retry_after: Some(30),
            ..Limits::default()
        };
        assert_eq!(
            read(403, l(), "").unwrap_err(),
            FetchError::Limited {
                until: None,
                wait: Some(30)
            }
        );
        assert!(matches!(
            read(
                403,
                Limits::default(),
                "{\"message\":\"You have exceeded a secondary rate limit\"}"
            ),
            Err(FetchError::Limited { .. })
        ));
        assert!(matches!(
            read(
                403,
                Limits::default(),
                "{\"message\":\"Resource not accessible\"}"
            ),
            Err(FetchError::Rejected(_))
        ));
        // A used up quota still answers with 200.
        let used_up = Limits {
            remaining: Some(0),
            reset: Some(99),
            retry_after: None,
        };
        assert_eq!(
            read(
                200,
                used_up,
                r#"{"errors":[{"type":"RATE_LIMITED","message":"x"}]}"#
            )
            .unwrap_err(),
            FetchError::Limited {
                until: Some(99),
                wait: None
            }
        );
    }

    #[test]
    fn a_fake_address_stays_on_this_machine() {
        assert!(is_local("http://127.0.0.1:9/") && is_local("http://127.0.0.1:65535/graphql"));
        for u in [
            "http://127.0.0.1:x@example.com/",
            "http://127.0.0.1:80@example.com/",
            "http://127.0.0.1:80",
            "http://127.0.0.1:/",
            "http://example.com/",
            "https://127.0.0.1:80/",
        ] {
            assert!(!is_local(u), "{u}");
        }
    }

    #[test]
    fn missing_nodes_are_not_errors() {
        let body = r#"{"data":{"nodes":[null]},"errors":[{"type":"NOT_FOUND","message":"gone"}]}"#;
        let r = read(200, Limits::default(), body).unwrap();
        assert!(r.warning.is_none());
        let body = r#"{"data":{"nodes":[null]},"errors":[{"type":"FORBIDDEN","message":"sso"}]}"#;
        assert!(
            read(200, Limits::default(), body)
                .unwrap()
                .warning
                .is_some()
        );
    }

    #[test]
    fn cut_off_body_is_a_network_problem() {
        assert!(matches!(
            read(200, Limits::default(), r#"{"data":{"no"#),
            Err(FetchError::Network(_))
        ));
        assert!(matches!(
            read(200, Limits::default(), "<html>"),
            Err(FetchError::Decode(_))
        ));
        assert_eq!(
            read(502, Limits::default(), "").unwrap_err(),
            FetchError::Server(502)
        );
    }

    #[test]
    fn token_never_prints() {
        assert_eq!(format!("{:?}", Token("ghp_secret".into())), "Token(***)");
    }
}
