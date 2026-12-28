//! Custom HTTP headers for the server, such as the service token of a Cloudflare Access tunnel.

use anyhow::{Result, bail};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

/// Headers the app or the HTTP client sets itself. Replacing them would break requests.
const RESERVED: &[&str] = &[
    "authorization",
    "connection",
    "content-length",
    "content-type",
    "host",
    "range",
    "transfer-encoding",
];

/// Valid headers with distinct names, kept under `[headers]` in `config.toml`.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct CustomHeaders(Vec<(String, String)>);

impl CustomHeaders {
    /// Reads one `Name: Value` per line, skipping blank lines and `#` comments.
    pub fn parse(text: &str) -> Result<Self> {
        let mut headers = Self::default();
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let number = index + 1;
            let Some((name, value)) = line.split_once(':') else {
                bail!("Header line {number}: write it as Name: Value");
            };
            if let Err(problem) = headers.insert(name, value) {
                bail!("Header line {number}: {problem}");
            }
        }
        Ok(headers)
    }

    /// Adds a header, replacing one with the same name.
    fn insert(&mut self, name: &str, value: &str) -> Result<()> {
        let (name, value) = (name.trim(), value.trim());
        let token = |b: u8| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b);
        if name.is_empty() || !name.bytes().all(token) {
            bail!("the name is not valid");
        }
        if RESERVED.iter().any(|r| name.eq_ignore_ascii_case(r)) {
            bail!("{name} can't be changed");
        }
        if value.is_empty() {
            bail!("{name} has no value");
        }
        if !value.bytes().all(|b| b == b'\t' || (b' '..=b'~').contains(&b)) {
            bail!("the value of {name} has characters that can't be sent");
        }
        self.0.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
        self.0.push((name.to_owned(), value.to_owned()));
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(n, v)| (n.as_str(), v.as_str()))
    }
}

/// The text [`CustomHeaders::parse`] reads.
impl fmt::Display for CustomHeaders {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, (name, value)) in self.iter().enumerate() {
            let newline = if index == 0 { "" } else { "\n" };
            write!(f, "{newline}{name}: {value}")?;
        }
        Ok(())
    }
}

/// Only the names, as the values are often secrets.
impl fmt::Debug for CustomHeaders {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter().map(|(n, _)| n)).finish()
    }
}

impl Serialize for CustomHeaders {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.iter())
    }
}

/// Leaves out entries that are not valid, so a typo does not lose the other settings.
impl<'de> Deserialize<'de> for CustomHeaders {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        let mut headers = Self::default();
        let Some(table) = value.as_table() else {
            log::warn!("ignoring invalid headers in config.toml");
            return Ok(headers);
        };
        for (name, value) in table {
            let added = value
                .as_str()
                .is_some_and(|value| headers.insert(name, value).is_ok());
            if !added {
                log::warn!("ignoring invalid header {name:?} in config.toml");
            }
        }
        Ok(headers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lines_and_writes_them_back() {
        let headers = CustomHeaders::parse(
            "# Cloudflare\n\n CF-Access-Client-Id: id.access \r\nX-Url: http://a:1\nx-url: b:2\n",
        )
        .unwrap();
        assert_eq!(
            headers.to_string(),
            "CF-Access-Client-Id: id.access\nx-url: b:2"
        );
        assert_eq!(CustomHeaders::parse(&headers.to_string()).unwrap(), headers);
        assert!(!format!("{headers:?}").contains("id.access"));
        assert!(CustomHeaders::parse(" \n").unwrap().is_empty());
    }

    #[test]
    fn rejects_lines_that_cannot_be_sent() {
        for (text, problem) in [
            ("X-A: 1\nnonsense", "line 2"),
            ("Bad Name: 1", "name"),
            (": 1", "name"),
            ("X-A:", "no value"),
            ("X-A: é", "characters"),
            ("authorization: Basic x", "can't be changed"),
        ] {
            let error = CustomHeaders::parse(text).unwrap_err().to_string();
            assert!(error.contains(problem), "{text:?} gave {error:?}");
        }
    }
}
