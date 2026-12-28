//! The HTTP proxy the environment asks for, used for the API, images and playback alike.
//!
//! FFmpeg reads only `http_proxy` and `no_proxy`, in lower case, for both HTTP and HTTPS. So that
//! playback never takes another route than the API, one proxy is picked for everything at startup
//! and written back to those two variables.

use std::sync::OnceLock;
use url::Url;

static SYSTEM: OnceLock<Option<Proxy>> = OnceLock::new();

#[derive(Clone)]
pub struct Proxy {
    /// `http://[user:password@]host[:port]`
    address: String,
    /// Hosts to reach directly, as in `no_proxy`.
    bypass: String,
}

/// Picks the proxy. Call it first in `main`, before there are other threads.
pub fn init() {
    let proxy = Proxy::find(|name| std::env::var(name).ok());
    if let Some(proxy) = &proxy {
        // SAFETY: no other thread is running yet to read the environment.
        unsafe {
            std::env::set_var("http_proxy", &proxy.address);
            std::env::set_var("no_proxy", &proxy.bypass);
        }
    }
    let _ = SYSTEM.set(proxy);
}

/// The proxy [`init`] found.
pub fn system() -> Option<Proxy> {
    SYSTEM.get().cloned().flatten()
}

impl Proxy {
    fn find(var: impl Fn(&str) -> Option<String>) -> Option<Self> {
        let either = |name: &str| {
            [name.to_owned(), name.to_ascii_uppercase()]
                .iter()
                .find_map(|name| var(name).filter(|value| !value.trim().is_empty()))
        };
        let address = ["http_proxy", "https_proxy", "all_proxy"]
            .into_iter()
            .find_map(|name| {
                let address = http_address(&either(name)?);
                if address.is_none() {
                    // Not the value, which may hold a password.
                    log::warn!("ignoring {name}: only http:// proxies are supported");
                }
                address
            })?;
        Some(Self {
            address,
            bypass: either("no_proxy").unwrap_or_default().to_ascii_lowercase(),
        })
    }

    pub fn to_ureq(&self) -> Option<ureq::Proxy> {
        ureq::Proxy::new(&self.address).ok()
    }

    /// Whether `url` goes through the proxy. Matches `no_proxy` the way FFmpeg does: `*`, a host,
    /// or a domain with its subdomains.
    pub fn applies_to(&self, url: &Url) -> bool {
        let Some(host) = url.host_str() else {
            return false;
        };
        let host = host.trim_matches(['[', ']']);
        !self
            .bypass
            .split([' ', ','])
            .filter(|pattern| !pattern.is_empty())
            .any(|pattern| {
                let domain = pattern.strip_prefix('*').unwrap_or(pattern);
                let domain = domain.strip_prefix('.').unwrap_or(domain);
                pattern == "*"
                    || host
                        .strip_suffix(domain)
                        .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
            })
    }
}

/// The address with its scheme, or `None` for SOCKS and HTTPS proxies, which FFmpeg can't use.
fn http_address(value: &str) -> Option<String> {
    let value = value.trim();
    let rest = match value.split_once("://") {
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case("http") => rest,
        Some(_) => return None,
        None => value,
    };
    let address = format!("http://{}", rest.trim_end_matches('/'));
    ureq::Proxy::new(&address).ok()?;
    Some(address)
}

#[cfg(test)]
impl Proxy {
    pub fn new(address: &str, bypass: &str) -> Self {
        Self {
            address: address.into(),
            bypass: bypass.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(vars: &[(&str, &str)]) -> Option<Proxy> {
        Proxy::find(|name| {
            vars.iter()
                .find(|(n, _)| *n == name)
                .map(|(_, value)| (*value).to_owned())
        })
    }

    #[test]
    fn picks_an_http_proxy_from_the_environment() {
        let address = |vars: &[(&str, &str)]| find(vars).map(|p| p.address);
        assert_eq!(address(&[]), None);
        assert_eq!(address(&[("http_proxy", " ")]), None);
        assert_eq!(
            address(&[("HTTPS_PROXY", "proxy.lan:3128/")]).as_deref(),
            Some("http://proxy.lan:3128")
        );
        assert_eq!(
            address(&[("https_proxy", "http://b:1"), ("HTTP_PROXY", "HTTP://a:1")]).as_deref(),
            Some("http://a:1")
        );
        // A SOCKS proxy that playback can't use leaves everything direct.
        assert_eq!(address(&[("ALL_PROXY", "socks5://a:1080")]), None);
        assert_eq!(
            address(&[("http_proxy", "socks5://a:1"), ("all_proxy", "http://b:1")]).as_deref(),
            Some("http://b:1")
        );
    }

    #[test]
    fn reaches_no_proxy_hosts_directly() {
        let proxy = find(&[
            ("http_proxy", "http://a:1"),
            ("NO_PROXY", "localhost, .Example.com,*.lan,10.0.0.2"),
        ])
        .unwrap();
        let applies = |url: &str| proxy.applies_to(&Url::parse(url).unwrap());
        for url in [
            "http://localhost:8901",
            "https://example.com",
            "https://kyoo.example.com",
            "http://kyoo.lan",
            "http://10.0.0.2",
        ] {
            assert!(!applies(url), "{url}");
        }
        for url in ["https://notexample.com", "http://10.0.0.20", "http://wlan"] {
            assert!(applies(url), "{url}");
        }
        assert!(!Proxy::new("http://a:1", "*").applies_to(&Url::parse("http://b").unwrap()));
    }
}
