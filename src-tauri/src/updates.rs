use std::fmt;
use std::str::FromStr;
use std::time::Duration;

use serde::{Deserialize, Serialize};

const REPOSITORY: &str = "https://github.com/tapresle/Earshot-Notes";
const LATEST_RELEASE: &str = "https://api.github.com/repos/tapresle/Earshot-Notes/releases/latest";
const MAX_RESPONSE_BYTES: u64 = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u64, u64, u64);

impl FromStr for Version {
    type Err = UpdateError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let unreadable = || UpdateError::Unreadable(format!("{text:?} isn't a version"));
        let digits = text.strip_prefix('v').unwrap_or(text);
        let parts = digits
            .split('.')
            .map(|part| {
                if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(unreadable());
                }
                part.parse::<u64>().map_err(|_| unreadable())
            })
            .collect::<Result<Vec<_>, _>>()?;
        match parts[..] {
            [major, minor, patch] => Ok(Version(major, minor, patch)),
            _ => Err(unreadable()),
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheck {
    pub current: String,
    pub latest: String,
    pub newer: bool,
    pub notes: String,
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum UpdateError {
    #[error("couldn't reach GitHub, check your internet connection: {0}")]
    Network(String),
    #[error("GitHub is limiting requests from this network, try again later")]
    RateLimited,
    #[error("GitHub has no published release of Earshot Notes")]
    NoRelease,
    #[error("GitHub answered with HTTP {0}")]
    Status(u16),
    #[error("GitHub's answer isn't a release this version can read: {0}")]
    Unreadable(String),
}

pub struct Response {
    pub status: u16,
    pub body: String,
}

pub trait Fetch {
    fn get(&self, url: &str) -> Result<Response, String>;
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    body: Option<String>,
}

pub fn check(fetch: &dyn Fetch, current: &str) -> Result<UpdateCheck, UpdateError> {
    let running: Version = current.parse()?;
    let response = fetch.get(LATEST_RELEASE).map_err(UpdateError::Network)?;
    match response.status {
        200 => {}
        404 => return Err(UpdateError::NoRelease),
        403 | 429 => return Err(UpdateError::RateLimited),
        status => return Err(UpdateError::Status(status)),
    }
    let release: Release = serde_json::from_str(&response.body)
        .map_err(|error| UpdateError::Unreadable(error.to_string()))?;
    let latest: Version = release.tag_name.parse()?;
    Ok(UpdateCheck {
        current: running.to_string(),
        latest: latest.to_string(),
        newer: latest > running,
        notes: display_notes(release.body.as_deref().unwrap_or_default()),
    })
}

pub fn release_page(version: &str) -> Result<String, UpdateError> {
    let version: Version = version.parse()?;
    Ok(format!("{REPOSITORY}/releases/tag/v{version}"))
}

pub fn display_notes(body: &str) -> String {
    let mut kept = Vec::new();
    let mut skipping = false;
    for line in body.lines() {
        if line.starts_with("## ") {
            skipping = line.trim() == "## Download";
        }
        if skipping {
            continue;
        }
        let line = without_links(line);
        kept.push(if line.starts_with('#') {
            format!("#{line}")
        } else {
            line
        });
    }
    kept.join("\n").trim().to_owned()
}

fn without_links(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        let link = after.find("](").and_then(|close| {
            let target = &after[close + 2..];
            target.find(')').map(|end| (close, close + 2 + end + 1))
        });
        match link {
            Some((close, consumed)) => {
                out.push_str(&rest[..open]);
                out.push_str(&after[..close]);
                rest = &after[consumed..];
            }
            None => {
                out.push_str(&rest[..=open]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

pub struct HttpFetch {
    agent: ureq::Agent,
}

impl Default for HttpFetch {
    fn default() -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .http_status_as_error(false)
            .build();
        Self {
            agent: config.into(),
        }
    }
}

impl Fetch for HttpFetch {
    fn get(&self, url: &str) -> Result<Response, String> {
        let response = self
            .agent
            .get(url)
            .header(
                "User-Agent",
                concat!("Earshot-Notes/", env!("CARGO_PKG_VERSION")),
            )
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .call()
            .map_err(|error| error.to_string())?;
        let status = response.status().as_u16();
        let body = response
            .into_body()
            .with_config()
            .limit(MAX_RESPONSE_BYTES)
            .read_to_string()
            .map_err(|error| error.to_string())?;
        Ok(Response { status, body })
    }
}

#[cfg(test)]
mod tests;
