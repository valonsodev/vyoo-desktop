//! A blocking client for the Kyoo HTTP API.
//!
//! All calls block, so run them off the UI thread (`zgui::reactive::blocking`). The session
//! token goes out as `Authorization: Bearer`; the gateway exchanges it for a JWT before the
//! request reaches the API or the transcoder.

use crate::headers::CustomHeaders;
use crate::proxy::{self, Proxy};
use anyhow::{Context, Result, bail};
use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, RwLock};
use std::time::Duration;
use url::Url;

mod detail_actions;
pub use detail_actions::{MappingVideo, MediaInfo, MetadataMatch, TrackInfo};
pub(crate) use detail_actions::show_resource;

#[derive(Clone)]
pub struct Api(Arc<Inner>);

struct Inner {
    client: Client,
    session: RwLock<Session>,
}

#[derive(Clone, PartialEq, Eq)]
struct Session {
    server: Option<Url>,
    token: Option<String>,
    headers: CustomHeaders,
}

impl Session {
    /// Whether `url` is on the server, and so may get its token and custom headers.
    fn owns(&self, url: &Url) -> bool {
        self.server
            .as_ref()
            .is_some_and(|server| server.origin() == url.origin())
    }
}

/// Connects directly or through the system proxy, depending on the address.
#[derive(Clone)]
struct Client {
    direct: ureq::Agent,
    proxied: Option<(Proxy, ureq::Agent)>,
}

impl Client {
    fn new(proxy: Option<Proxy>) -> Self {
        let builder = || {
            ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(8))
                .timeout_read(Duration::from_secs(30))
                // ureq's SameHost policy does not compare ports.
                .redirects(0)
                .user_agent(concat!("vyoo-desktop/", env!("CARGO_PKG_VERSION")))
        };
        Self {
            direct: builder().build(),
            proxied: proxy.and_then(|proxy| {
                let agent = builder().proxy(proxy.to_ureq()?).build();
                Some((proxy, agent))
            }),
        }
    }

    fn request(&self, method: &str, url: &Url) -> ureq::Request {
        let agent = match &self.proxied {
            Some((proxy, agent)) if proxy.applies_to(url) => agent,
            _ => &self.direct,
        };
        agent.request_url(method, url)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    Low,
    Medium,
    High,
}

impl Quality {
    fn as_str(self) -> &'static str {
        match self {
            Quality::Low => "low",
            Quality::Medium => "medium",
            Quality::High => "high",
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Models. Every field the client does not strictly need is optional so that a newer or older
// server still parses.

/// Reads `null` as the type's default, as Kyoo sends `null` for some empty lists and maps.
fn null_default<'de, D, T>(d: D) -> std::result::Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Image {
    pub id: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Original {
    pub language: Option<String>,
    pub name: Option<String>,
    pub latin_name: Option<String>,
    pub poster: Option<Image>,
    pub thumbnail: Option<Image>,
    pub banner: Option<Image>,
    pub logo: Option<Image>,
    pub backdrop: Option<Image>,
}

/// A link to the show on a metadata provider such as IMDb or TMDB.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExternalLink {
    pub data_id: Option<String>,
    pub link: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Studio {
    pub slug: String,
    pub name: String,
    pub logo: Option<Image>,
    #[serde(default, deserialize_with = "null_default")]
    pub external_id: std::collections::BTreeMap<String, Vec<ExternalLink>>,
}

/// The collection a movie or serie belongs to, as `with=collection` embeds it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct CollectionRef {
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
    pub thumbnail: Option<Image>,
    pub backdrop: Option<Image>,
    pub poster: Option<Image>,
}

/// One credit from `/staff`: an actor with the character played, or a crew member.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Credit {
    pub id: String,
    #[serde(default)]
    pub kind: String,
    pub character: Option<Character>,
    pub staff: Person,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Character {
    pub name: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub slug: String,
    pub name: String,
    pub latin_name: Option<String>,
    pub image: Option<Image>,
    #[serde(default, deserialize_with = "null_default")]
    pub external_id: std::collections::BTreeMap<String, Vec<ExternalLink>>,
}

/// One part someone had, from `/staff/{id}/roles`: the show, and the character or job.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Role {
    pub id: String,
    #[serde(default)]
    pub kind: String,
    pub character: Option<Character>,
    pub show: Show,
}

/// A trailer, an opening, an interview or another video that sits beside a serie's story.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Extra {
    pub id: String,
    pub slug: String,
    #[serde(default)]
    pub kind: String,
    pub name: String,
    pub runtime: Option<f64>,
    pub thumbnail: Option<Image>,
    pub progress: Option<Progress>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WatchStatus {
    pub status: Option<String>,
    pub percent: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EmbeddedVideo {
    pub id: String,
    pub slug: String,
    pub path: Option<String>,
    pub part: Option<i64>,
    pub version: Option<i64>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Show {
    pub kind: String,
    pub id: String,
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
    pub tagline: Option<String>,
    #[serde(default)]
    pub genres: Vec<String>,
    pub status: Option<String>,
    pub runtime: Option<f64>,
    pub air_date: Option<String>,
    pub start_air: Option<String>,
    pub end_air: Option<String>,
    pub poster: Option<Image>,
    pub thumbnail: Option<Image>,
    pub banner: Option<Image>,
    pub logo: Option<Image>,
    pub backdrop: Option<Image>,
    pub original: Option<Original>,
    #[serde(default, deserialize_with = "null_default")]
    pub tags: Vec<String>,
    /// Scores out of 100, by provider.
    #[serde(default, deserialize_with = "null_default")]
    pub rating: std::collections::BTreeMap<String, f64>,
    #[serde(default, deserialize_with = "null_default")]
    pub external_id: std::collections::BTreeMap<String, Vec<ExternalLink>>,
    pub studios: Option<Vec<Studio>>,
    pub collection: Option<CollectionRef>,
    pub trailer_url: Option<String>,
    pub watch_status: Option<WatchStatus>,
    pub videos: Option<Vec<EmbeddedVideo>>,
    pub first_entry: Option<Box<Entry>>,
    pub next_entry: Option<Box<Entry>>,
    pub entries_count: Option<i64>,
    pub available_count: Option<i64>,
    pub is_available: Option<bool>,
}

impl Show {
    pub fn poster(&self, prefer_original: bool) -> Option<&Image> {
        self.original
            .as_ref()
            .filter(|_| prefer_original)
            .and_then(|o| o.poster.as_ref())
            .or(self.poster.as_ref())
    }
    pub fn thumbnail(&self, prefer_original: bool) -> Option<&Image> {
        self.original
            .as_ref()
            .filter(|_| prefer_original)
            .and_then(|o| o.thumbnail.as_ref())
            .or(self.thumbnail.as_ref())
    }
    /// A wide picture without a title on it, for behind text. Falls back to the thumbnail.
    pub fn backdrop(&self, prefer_original: bool) -> Option<&Image> {
        self.original
            .as_ref()
            .filter(|_| prefer_original)
            .and_then(|o| o.backdrop.as_ref())
            .or(self.backdrop.as_ref())
            .or_else(|| self.thumbnail(prefer_original))
    }
    /// The title as artwork. Original-language logos are only used when `prefer_original` says so.
    pub fn logo(&self, prefer_original: bool) -> Option<&Image> {
        self.original
            .as_ref()
            .filter(|_| prefer_original)
            .and_then(|o| o.logo.as_ref())
            .or(self.logo.as_ref())
    }
    /// The first rating Kyoo has, out of 100.
    pub fn score(&self) -> Option<f64> {
        self.rating.values().copied().find(|r| *r > 0.0)
    }
    /// The year range or single year this show aired.
    pub fn years(&self) -> Option<String> {
        let year = |d: &Option<String>| d.as_ref().and_then(|d| d.get(..4)).map(str::to_owned);
        if self.kind == "serie" {
            let start = year(&self.start_air)?;
            Some(match (year(&self.end_air), self.status.as_deref()) {
                (_, Some("airing")) => format!("{start} – "),
                (Some(end), _) if end != start => format!("{start} – {end}"),
                _ => start,
            })
        } else {
            year(&self.air_date)
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub percent: Option<f64>,
    pub time: Option<f64>,
    pub video_id: Option<String>,
    pub played_date: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub kind: String,
    pub id: String,
    pub slug: String,
    pub name: Option<String>,
    pub description: Option<String>,
    pub air_date: Option<String>,
    pub runtime: Option<f64>,
    pub thumbnail: Option<Image>,
    pub poster: Option<Image>,
    pub season_number: Option<i64>,
    pub episode_number: Option<i64>,
    pub number: Option<i64>,
    #[serde(default)]
    pub videos: Vec<EmbeddedVideo>,
    pub progress: Option<Progress>,
    pub show: Option<Box<Show>>,
}

impl Entry {
    /// `S1:E3`, `SP2` or nothing, for display beside the name.
    pub fn number_label(&self) -> Option<String> {
        match self.kind.as_str() {
            "episode" => Some(format!(
                "S{}:E{}",
                self.season_number.unwrap_or(0),
                self.episode_number.unwrap_or(0)
            )),
            "special" => self.number.map(|n| format!("SP{n}")),
            _ => None,
        }
    }
    pub fn title(&self) -> String {
        self.name.clone().unwrap_or_else(|| self.slug.clone())
    }
    pub fn percent(&self) -> f64 {
        self.progress
            .as_ref()
            .and_then(|p| p.percent)
            .unwrap_or(0.0)
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Season {
    pub id: String,
    pub slug: String,
    pub season_number: i64,
    pub name: Option<String>,
    pub entries_count: Option<i64>,
    pub available_count: Option<i64>,
}

impl Season {
    pub fn label(&self) -> String {
        match (&self.name, self.season_number) {
            (Some(n), _) if !n.trim().is_empty() => n.clone(),
            (_, 0) => "Specials".into(),
            (_, n) => format!("Season {n}"),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Neighbour {
    pub video: Option<String>,
    pub entry: Option<Entry>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FullVideo {
    pub id: String,
    pub path: Option<String>,
    #[serde(default)]
    pub slugs: Vec<String>,
    pub progress: Option<Progress>,
    #[serde(default)]
    pub entries: Vec<Entry>,
    pub next: Option<Neighbour>,
    pub previous: Option<Neighbour>,
    pub show: Option<Show>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleInfo {
    pub index: Option<i64>,
    pub title: Option<String>,
    pub language: Option<String>,
    pub codec: Option<String>,
    pub extension: Option<String>,
    #[serde(default)]
    pub is_external: bool,
    #[serde(default)]
    pub is_forced: bool,
    #[serde(default)]
    pub is_default: bool,
    pub link: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChapterInfo {
    pub start_time: f64,
    pub end_time: f64,
    #[serde(default)]
    pub name: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    pub first_appearance: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioInfo {
    pub index: Option<i32>,
    pub language: Option<String>,
    #[serde(default)]
    pub is_default: bool,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VideoInfo {
    pub duration: Option<f64>,
    pub audios: Option<Vec<AudioInfo>>,
    #[serde(default)]
    pub subtitles: Vec<SubtitleInfo>,
    #[serde(default)]
    pub chapters: Vec<ChapterInfo>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerInfo {
    #[serde(default)]
    pub allow_guests: bool,
    /// Single sign-on providers by id. Accounts made through them have no password.
    #[serde(default)]
    pub oidc: std::collections::HashMap<String, serde_json::Value>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceLogin {
    pub device_code: String,
    pub user_code: String,
    pub expires_in: u64,
    pub interval: u64,
}

fn device_name() -> String {
    format!("Vyoo ({})", std::env::consts::OS)
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct User {
    pub username: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub entry: String,
    /// Sent as `null` when unset: the server requires the field.
    pub video_id: Option<String>,
    pub percent: i64,
    pub time: i64,
    /// When it was watched; `null` lets the server use now. Required like `video_id`.
    pub played_date: Option<String>,
    /// A mark set by hand rather than by watching: it counts as seen without a history row.
    pub external: bool,
}

#[derive(Deserialize)]
struct KError {
    message: Option<String>,
}

// ---------------------------------------------------------------------------------------------

/// Accepts an HTTP(S) server address or a bare host.
fn parse_server(input: &str) -> Result<Url> {
    let input = input.trim();
    let mut url = if input.contains("://") {
        parse_http_url(input)?
    } else {
        parse_http_url(&format!("http://{input}"))?
    };
    if url.query().is_some() || url.fragment().is_some() {
        bail!("Enter a server address without a query or fragment");
    }
    let path = url.path().trim_end_matches('/').to_owned();
    url.set_path(&format!("{path}/"));
    Ok(url)
}

pub fn normalize_server(input: &str) -> Result<String> {
    Ok(parse_server(input)?
        .as_str()
        .trim_end_matches('/')
        .to_owned())
}

fn parse_http_url(input: &str) -> Result<Url> {
    check_http_url(Url::parse(input).context("Enter a valid HTTP or HTTPS address")?)
}

fn check_http_url(url: Url) -> Result<Url> {
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        bail!("Use an HTTP or HTTPS address without embedded credentials");
    }
    Ok(url)
}

fn resolve_url(server: Option<&Url>, path: &str) -> Result<Url> {
    match Url::parse(path) {
        Ok(url) => check_http_url(url),
        Err(url::ParseError::RelativeUrlWithoutBase) => {
            let server = server.context("No Kyoo server is configured")?;
            // API paths are relative to the configured mount, including reverse proxy prefixes.
            let path = if path.starts_with("//") {
                path
            } else {
                path.trim_start_matches('/')
            };
            check_http_url(server.join(path)?)
        }
        Err(error) => Err(error.into()),
    }
}

/// Two odata filters that must both hold, or whichever one there is.
fn join_filters(a: Option<String>, b: Option<&str>) -> Option<String> {
    match (a, b.filter(|b| !b.is_empty())) {
        (Some(a), Some(b)) => Some(format!("{a} and ({b})")),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b.to_owned()),
        (None, None) => None,
    }
}

/// Encodes one dynamic path segment using the RFC 3986 unreserved set.
pub fn encode_segment(value: &str) -> String {
    const RESERVED: &AsciiSet = &CONTROLS
        .add(b' ')
        .add(b'!')
        .add(b'"')
        .add(b'#')
        .add(b'$')
        .add(b'%')
        .add(b'&')
        .add(b'\'')
        .add(b'(')
        .add(b')')
        .add(b'*')
        .add(b'+')
        .add(b',')
        .add(b'/')
        .add(b':')
        .add(b';')
        .add(b'<')
        .add(b'=')
        .add(b'>')
        .add(b'?')
        .add(b'@')
        .add(b'[')
        .add(b'\\')
        .add(b']')
        .add(b'^')
        .add(b'`')
        .add(b'{')
        .add(b'|')
        .add(b'}');
    utf8_percent_encode(value, RESERVED).to_string()
}

/// Adds query parameters to an endpoint path, preserving its existing query.
pub fn with_query(
    path: &str,
    pairs: impl IntoIterator<Item = (impl AsRef<str>, impl AsRef<str>)>,
) -> String {
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let mut serializer = url::form_urlencoded::Serializer::new(query.to_owned());
    serializer.extend_pairs(pairs);
    format!("{path}?{}", serializer.finish())
}

impl Api {
    pub fn new(server: Option<String>, token: Option<String>) -> Self {
        Self(Arc::new(Inner {
            client: Client::new(proxy::system()),
            session: RwLock::new(Session {
                server: server
                    .as_deref()
                    .and_then(|server| parse_server(server).ok()),
                token,
                headers: CustomHeaders::default(),
            }),
        }))
    }

    /// Sends `headers` with every request to the server.
    pub fn with_headers(self, headers: CustomHeaders) -> Self {
        self.0.session.write().unwrap().headers = headers;
        self
    }

    /// Locks a request to the server and login that initiated it.
    pub fn snapshot(&self) -> Self {
        Self(Arc::new(Inner {
            client: self.0.client.clone(),
            session: RwLock::new(self.0.session.read().unwrap().clone()),
        }))
    }

    pub fn same_session(&self, snapshot: &Self) -> bool {
        let session = self.0.session.read().unwrap().clone();
        session == *snapshot.0.session.read().unwrap()
    }

    pub fn set_session(&self, server: &str, token: Option<String>, headers: CustomHeaders) {
        *self.0.session.write().unwrap() = Session {
            server: parse_server(server).ok(),
            token,
            headers,
        };
    }

    pub fn token(&self) -> Option<String> {
        self.0.session.read().unwrap().token.clone()
    }

    pub fn set_token(&self, token: Option<String>) {
        self.0.session.write().unwrap().token = token;
    }

    pub fn ffmpeg_headers(&self) -> Result<videox::Headers> {
        let session = self.0.session.read().unwrap();
        let mut headers = videox::Headers::new();
        for (name, value) in session.headers.iter() {
            headers.insert(name, value)?;
        }
        if let Some(token) = &session.token {
            headers.insert("Authorization", format!("Bearer {token}"))?;
        }
        Ok(headers)
    }

    pub fn url(&self, path: &str) -> String {
        self.resolve(path).map(String::from).unwrap_or_default()
    }

    fn resolve(&self, path: &str) -> Result<Url> {
        resolve_url(self.0.session.read().unwrap().server.as_ref(), path)
    }

    pub fn image_url(&self, image: &Image, quality: Quality) -> String {
        self.url(&format!(
            "/api/images/{}?quality={}",
            encode_segment(&image.id),
            quality.as_str()
        ))
    }

    fn request(&self, method: &str, path: &str) -> Result<ureq::Request> {
        let session = self.0.session.read().unwrap();
        let url = resolve_url(session.server.as_ref(), path)?;
        let mut req = self
            .bare_request(&session, method, &url)
            .set("Accept-Language", "en, *");
        if let Some(t) = &session.token
            && session.owns(&url)
        {
            req = req.set("Authorization", &format!("Bearer {t}"));
        }
        Ok(req)
    }

    /// A request without the session token, for signing in.
    fn signed_out_request(&self, method: &str, url: &Url) -> ureq::Request {
        self.bare_request(&self.0.session.read().unwrap(), method, url)
    }

    fn bare_request(&self, session: &Session, method: &str, url: &Url) -> ureq::Request {
        let mut req = self.0.client.request(method, url);
        if session.owns(url) {
            for (name, value) in session.headers.iter() {
                req = req.set(name, value);
            }
        }
        req
    }

    fn call(&self, req: ureq::Request, body: Option<serde_json::Value>) -> Result<ureq::Response> {
        let mut response = self.send_request(req.clone(), body)?;
        let mut req = req;
        // Kyoo redirects media requests from the API to the transcoder. Keep the token
        // and custom headers across redirects within the same origin, and drop them as soon as the
        // origin changes.
        for _ in 0..5 {
            let method = match (response.status(), req.method()) {
                (301..=303, method @ ("GET" | "HEAD")) => method,
                (301..=303, _) => "GET",
                (307 | 308, method @ ("GET" | "HEAD" | "OPTIONS" | "TRACE")) => method,
                _ => return Ok(response),
            };
            let Some(location) = response.header("Location") else {
                return Ok(response);
            };
            let current = Url::parse(req.url())?;
            let next = check_http_url(current.join(location)?)?;
            let same_origin = current.origin() == next.origin();
            let mut redirected = self.0.client.request(method, &next);
            for name in req.header_names() {
                let keep = if same_origin {
                    !matches!(
                        name.to_ascii_lowercase().as_str(),
                        "content-length" | "content-type"
                    )
                } else {
                    name.eq_ignore_ascii_case("accept-language")
                };
                if !keep {
                    continue;
                }
                if let Some(value) = req.header(&name) {
                    redirected = redirected.set(&name, value);
                }
            }
            response = self.send_request(redirected.clone(), None)?;
            req = redirected;
        }
        if (300..400).contains(&response.status()) && response.header("Location").is_some() {
            bail!("Too many server redirects");
        }
        Ok(response)
    }

    fn send_request(
        &self,
        req: ureq::Request,
        body: Option<serde_json::Value>,
    ) -> Result<ureq::Response> {
        let res = match body {
            Some(b) => req.send_json(b),
            None => req.call(),
        };
        match res {
            Ok(r) => Ok(r),
            Err(ureq::Error::Status(code, r)) => {
                let msg = r
                    .into_json::<KError>()
                    .ok()
                    .and_then(|e| e.message)
                    .unwrap_or_else(|| status_text(code).to_owned());
                bail!(ApiError {
                    status: code,
                    message: msg
                })
            }
            Err(e) => Err(anyhow::Error::new(e).context("could not reach the server")),
        }
    }

    fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        let res = self.call(self.request("GET", path)?, None)?;
        res.into_json()
            .with_context(|| format!("unexpected response from {path}"))
    }

    pub fn fetch_bytes(&self, url: &str) -> Result<Vec<u8>> {
        let res = self.call(self.request("GET", url)?, None)?;
        let mut buf = Vec::new();
        std::io::Read::read_to_end(&mut res.into_reader(), &mut buf)?;
        Ok(buf)
    }

    // --- server and session ------------------------------------------------------------------

    /// Checks that `server` runs Kyoo and returns what its auth service allows.
    ///
    /// `/auth/info` answers without credentials; `/api/health` sits behind the gateway's
    /// authentication on servers that refuse guests.
    pub fn probe(&self, server: &str) -> Result<ServerInfo> {
        let server_url = parse_server(server)?;
        let url = resolve_url(Some(&server_url), "/auth/info")?;
        let res = self
            .call(self.signed_out_request("GET", &url), None)
            .map_err(|e| anyhow::anyhow!("Could not reach a Kyoo server at {server} ({e})"))?;
        res.into_json()
            .map_err(|_| anyhow::anyhow!("{server} does not look like a Kyoo server"))
    }

    /// Starts a login that a signed-in user approves from another device.
    pub fn start_device_login(&self) -> Result<DeviceLogin> {
        let url = self.resolve(&with_query("/auth/device", [("device", device_name())]))?;
        let res = self.call(self.signed_out_request("POST", &url), None)?;
        Ok(res.into_json()?)
    }

    /// Polls a device login: the session token once approved, `None` while it waits.
    pub fn poll_device_login(&self, device_code: &str) -> Result<Option<String>> {
        #[derive(Deserialize)]
        struct Session {
            token: String,
        }
        let url = self.resolve(&with_query("/auth/device", [("device", device_name())]))?;
        let req = self.signed_out_request("DELETE", &url);
        match self.call(req, Some(serde_json::json!({ "deviceCode": device_code }))) {
            Ok(res) => Ok(Some(res.into_json::<Session>()?.token)),
            Err(e)
                if e.downcast_ref::<ApiError>()
                    .is_some_and(|e| e.status == 428) =>
            {
                Ok(None)
            }
            Err(e)
                if e.downcast_ref::<ApiError>()
                    .is_some_and(|e| e.status == 410) =>
            {
                bail!("The code expired")
            }
            Err(e) => Err(e),
        }
    }

    /// Logs in and returns the session token.
    pub fn login(&self, login: &str, password: &str) -> Result<String> {
        #[derive(Deserialize)]
        struct Session {
            token: String,
        }
        let url = self.resolve(&with_query("/auth/sessions", [("device", device_name())]))?;
        let req = self.signed_out_request("POST", &url);
        let res = self.call(
            req,
            Some(serde_json::json!({ "login": login, "password": password })),
        );
        let res = match res {
            Err(e) => {
                return Err(match e.downcast_ref::<ApiError>().map(|e| e.status) {
                    Some(403) => anyhow::anyhow!("Wrong password"),
                    Some(404) => anyhow::anyhow!("No account with this name"),
                    Some(422) => anyhow::anyhow!("This account can only sign in through OIDC"),
                    _ => e,
                });
            }
            Ok(r) => r,
        };
        Ok(res.into_json::<Session>()?.token)
    }

    pub fn logout(&self) {
        let _ = self
            .request("DELETE", "/auth/sessions/current")
            .and_then(|req| self.call(req, None));
    }

    pub fn me(&self) -> Result<User> {
        self.get("/auth/users/me")
    }

    // --- library -----------------------------------------------------------------------------

    pub fn page<T: DeserializeOwned>(&self, url: &str) -> Result<Page<T>> {
        self.get(url)
    }

    pub fn shows(
        &self,
        sort: &str,
        query: Option<&str>,
        kind: Option<&str>,
        limit: u32,
        collection_members: bool,
    ) -> Result<Page<Show>> {
        self.filtered_shows(sort, query, kind, None, limit, collection_members)
    }

    /// [`Api::shows`], narrowed further by an odata `filter` such as `status eq airing`.
    pub fn filtered_shows(
        &self,
        sort: &str,
        query: Option<&str>,
        kind: Option<&str>,
        filter: Option<&str>,
        limit: u32,
        collection_members: bool,
    ) -> Result<Page<Show>> {
        let mut pairs = vec![match query.map(str::trim).filter(|q| !q.is_empty()) {
            Some(q) => ("query", q.to_owned()),
            None => ("sort", sort.to_owned()),
        }];
        if let Some(filter) = join_filters(kind.map(|kind| format!("kind eq {kind}")), filter) {
            pairs.push(("filter", filter));
        }
        if collection_members {
            pairs.push(("ignoreInCollection", "false".to_owned()));
        }
        self.get(&with_query(&format!("/api/shows?limit={limit}"), pairs))
    }

    pub fn next_up(&self) -> Result<Page<Entry>> {
        self.get("/api/profiles/me/nextup?limit=20")
    }

    pub fn news(&self) -> Result<Page<Entry>> {
        self.get("/api/news?limit=20")
    }

    pub fn show(&self, kind: &str, slug: &str) -> Result<Show> {
        let slug = encode_segment(slug);
        match kind {
            "movie" => self.get(&format!("/api/movies/{slug}?with=videos,studios,collection")),
            "collection" => self.get(&format!("/api/collections/{slug}")),
            _ => self.get(&format!(
                "/api/series/{slug}?with=firstEntry,nextEntry,studios,collection"
            )),
        }
    }

    /// Cast and crew of a movie or serie, in the server's order.
    pub fn staff(&self, kind: &str, slug: &str) -> Result<Vec<Credit>> {
        let slug = encode_segment(slug);
        let resource = if kind == "movie" { "movies" } else { "series" };
        Ok(self
            .get::<Page<Credit>>(&format!("/api/{resource}/{slug}/staff?limit=40"))?
            .items)
    }

    /// A person in the cast or crew.
    pub fn person(&self, slug: &str) -> Result<Person> {
        self.get(&format!("/api/staff/{}", encode_segment(slug)))
    }

    /// Every part `slug` had in the library, newest first.
    pub fn roles(&self, slug: &str) -> Result<Vec<Role>> {
        let slug = encode_segment(slug);
        self.all(&format!("/api/staff/{slug}/roles?limit=250&sort=-airDate"))
    }

    pub fn studio(&self, slug: &str) -> Result<Studio> {
        self.get(&format!("/api/studios/{}", encode_segment(slug)))
    }

    /// What a studio made, in the library's sort and kind.
    pub fn studio_shows(
        &self,
        slug: &str,
        sort: &str,
        kind: Option<&str>,
        limit: u32,
    ) -> Result<Page<Show>> {
        let mut pairs = vec![("sort", sort.to_owned())];
        if let Some(kind) = kind {
            pairs.push(("filter", format!("kind eq {kind}")));
        }
        let slug = encode_segment(slug);
        self.get(&with_query(&format!("/api/studios/{slug}/shows?limit={limit}"), pairs))
    }

    /// A serie's trailers, openings and other extras.
    pub fn extras(&self, serie: &str) -> Result<Vec<Extra>> {
        let serie = encode_segment(serie);
        self.all(&format!("/api/series/{serie}/extras?limit=250&sort=name"))
    }

    /// The best rated shows of `genre`.
    pub fn by_genre(&self, genre: &str, limit: u32) -> Result<Vec<Show>> {
        Ok(self
            .get::<Page<Show>>(&with_query(
                &format!("/api/shows?limit={limit}"),
                [
                    ("filter", format!("genres has {genre}")),
                    ("sort", "-rating:themoviedatabase".to_owned()),
                ],
            ))?
            .items)
    }

    pub fn collection_shows(&self, slug: &str) -> Result<Vec<Show>> {
        let slug = encode_segment(slug);
        self.all(&format!("/api/collections/{slug}/shows?limit=250"))
    }

    pub fn seasons(&self, serie: &str) -> Result<Vec<Season>> {
        let serie = encode_segment(serie);
        self.all(&format!("/api/series/{serie}/seasons?limit=250"))
    }

    pub fn entries(&self, serie: &str, season: i64) -> Result<Vec<Entry>> {
        let serie = encode_segment(serie);
        self.all(&with_query(
            &format!("/api/series/{serie}/entries?limit=250"),
            [("filter", format!("seasonNumber eq {season}"))],
        ))
    }

    /// Follows `next` until the list ends, up to a sane limit.
    fn all<T: DeserializeOwned>(&self, first: &str) -> Result<Vec<T>> {
        let mut page: Page<T> = self.get(first)?;
        let mut out = std::mem::take(&mut page.items);
        let mut guard = 0;
        while let Some(next) = page.next.take()
            && guard < 20
        {
            page = self.get(&next)?;
            if page.items.is_empty() {
                break;
            }
            out.append(&mut page.items);
            guard += 1;
        }
        Ok(out)
    }

    // --- playback ----------------------------------------------------------------------------

    pub fn video(&self, slug: &str) -> Result<FullVideo> {
        let slug = encode_segment(slug);
        self.get(&format!("/api/videos/{slug}?with=next,previous,show"))
    }

    pub fn video_info(&self, slug: &str) -> Result<VideoInfo> {
        let slug = encode_segment(slug);
        self.get(&format!("/api/videos/{slug}/info"))
    }

    pub fn direct_url(&self, slug: &str, client_id: &str) -> Result<Url> {
        let slug = encode_segment(slug);
        self.resolve(&with_query(
            &format!("/api/videos/{slug}/direct"),
            [("clientId", client_id)],
        ))
    }

    pub fn hls_url(&self, slug: &str, client_id: &str) -> Result<Url> {
        let slug = encode_segment(slug);
        self.resolve(&with_query(
            &format!("/api/videos/{slug}/master.m3u8"),
            [("clientId", client_id)],
        ))
    }

    pub fn save_progress(&self, item: HistoryItem) -> Result<()> {
        let body = serde_json::to_value([item])?;
        self.call(
            self.request("POST", "/api/profiles/me/history")?,
            Some(body),
        )?;
        Ok(())
    }
}

// --- generic calls, for endpoint modules that live outside this file (account, admin) ------

impl Api {
    /// `GET path`, parsed as JSON.
    pub fn get_json<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        self.get(path)
    }

    /// `method path` with an optional JSON body, the answer parsed as JSON.
    pub fn send_json<T: DeserializeOwned>(
        &self,
        method: &str,
        path: &str,
        body: Option<serde_json::Value>,
    ) -> Result<T> {
        self.call(self.request(method, path)?, body)?
            .into_json()
            .with_context(|| format!("unexpected response from {path}"))
    }

    /// `method path` with an optional JSON body, ignoring whatever the server answers.
    pub fn send(&self, method: &str, path: &str, body: Option<serde_json::Value>) -> Result<()> {
        self.call(self.request(method, path)?, body)?;
        Ok(())
    }
}

#[derive(Debug)]
pub struct ApiError {
    pub status: u16,
    pub message: String,
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.message, self.status)
    }
}

impl std::error::Error for ApiError {}

/// Whether `e` means the session is gone.
pub fn is_unauthorized(e: &anyhow::Error) -> bool {
    e.downcast_ref::<ApiError>()
        .is_some_and(|e| e.status == 401)
}

fn status_text(code: u16) -> &'static str {
    match code {
        401 => "You need to sign in",
        403 => "Permission denied",
        404 => "Not found",
        502..=504 => "The server is offline",
        _ => "Request failed",
    }
}

/// A random identifier for the transcoder's per-client state.
pub fn client_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_server_addresses() {
        assert_eq!(
            normalize_server(" kyoo.lan:8901/ ").unwrap(),
            "http://kyoo.lan:8901"
        );
        assert_eq!(
            normalize_server("https://media.example.com//").unwrap(),
            "https://media.example.com"
        );
        assert!(normalize_server("file:///etc/hosts").is_err());
        assert!(normalize_server("https://username@kyoo.lan").is_err());
    }

    #[test]
    fn encodes_query_values() {
        assert_eq!(encode_segment("é/a?b#c"), "%C3%A9%2Fa%3Fb%23c");
        let path = with_query("/entries?limit=250", [("filter", "seasonNumber eq 2 + 3")]);
        let server = parse_server("https://kyoo.lan/kyoo/").unwrap();
        let url = resolve_url(Some(&server), &path).unwrap();
        assert_eq!(url.path(), "/kyoo/entries");
        assert_eq!(
            url.query_pairs().collect::<Vec<_>>(),
            [
                ("limit".into(), "250".into()),
                ("filter".into(), "seasonNumber eq 2 + 3".into()),
            ]
        );
    }

    #[test]
    fn playback_headers_validate_the_session_token() {
        let api = Api::new(Some("https://kyoo.lan".into()), None);
        assert!(api.ffmpeg_headers().unwrap().is_empty());
        api.set_token(Some("movie-token".into()));
        let headers = api.ffmpeg_headers().unwrap();
        assert_eq!(headers.names().collect::<Vec<_>>(), ["Authorization"]);
        assert!(!format!("{headers:?}").contains("movie-token"));
        api.set_token(Some("invalid\r\nX-Injected: yes".into()));
        assert!(api.ffmpeg_headers().is_err());
    }

    #[test]
    fn sends_session_token_only_to_the_configured_origin() {
        let api = Api::new(
            Some("https://kyoo.lan:8443/media".into()),
            Some("token".into()),
        );
        for path in [
            "/auth/users/me",
            "https://kyoo.lan:8443/media/auth/users/me",
        ] {
            let request = api.request("GET", path).unwrap();
            assert_eq!(request.url(), "https://kyoo.lan:8443/media/auth/users/me");
            assert_eq!(request.header("Authorization"), Some("Bearer token"));
        }
        for path in [
            "https://kyoo.lan/media/image",
            "http://kyoo.lan:8443/image",
            "//cdn.lan/image",
        ] {
            let request = api.request("GET", path).unwrap();
            assert_eq!(request.header("Authorization"), None);
        }
    }

    #[test]
    fn strips_secrets_when_a_redirect_changes_ports() {
        use std::io::{BufRead, BufReader, Write};
        use std::net::TcpListener;

        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let destination = TcpListener::bind("127.0.0.1:0").unwrap();
        let server_url = format!("http://{}", server.local_addr().unwrap());
        let location = format!("http://{}/media", destination.local_addr().unwrap());
        let responder = std::thread::spawn(move || {
            let headers = |listener: &TcpListener, response: &str| {
                let (mut stream, _) = listener.accept().unwrap();
                let headers: Vec<_> = BufReader::new(&stream)
                    .lines()
                    .map(Result::unwrap)
                    .take_while(|line| !line.is_empty())
                    .collect();
                stream.write_all(response.as_bytes()).unwrap();
                headers
            };
            let initial = headers(
                &server,
                &format!("HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\n\r\n"),
            );
            let final_headers = headers(
                &destination,
                "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok",
            );
            assert!(
                initial
                    .iter()
                    .any(|line| line.eq_ignore_ascii_case("Authorization: Bearer token"))
            );
            assert!(initial.iter().any(|line| line == "X-Key: secret"));
            assert!(!final_headers.iter().any(|line| line.contains("secret")));
            assert!(
                !final_headers
                    .iter()
                    .any(|line| line.to_ascii_lowercase().starts_with("authorization:"))
            );
        });

        let api = Api::new(Some(server_url), Some("token".into()))
            .with_headers(CustomHeaders::parse("X-Key: secret").unwrap());
        assert_eq!(api.fetch_bytes("/media").unwrap(), b"ok");
        responder.join().unwrap();
    }

    #[test]
    fn sends_custom_headers_only_to_the_configured_origin() {
        let api = Api::new(Some("https://kyoo.lan/media".into()), None)
            .with_headers(CustomHeaders::parse("X-Key: secret").unwrap());
        let server = Url::parse("https://kyoo.lan/media/auth/info").unwrap();
        let other = Url::parse("https://cdn.lan/image").unwrap();
        for (url, expected) in [(&server, Some("secret")), (&other, None)] {
            let request = api.request("GET", url.as_str()).unwrap();
            assert_eq!(request.header("X-Key"), expected);
            let request = api.signed_out_request("GET", url);
            assert_eq!(request.header("X-Key"), expected);
        }
        let headers = api.ffmpeg_headers().unwrap();
        assert_eq!(headers.names().collect::<Vec<_>>(), ["X-Key"]);
    }

    #[test]
    fn requests_go_through_the_proxy_unless_bypassed() {
        use std::io::{BufRead, BufReader, Write};

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let responder = std::thread::spawn(move || {
            [(); 2].map(|()| {
                let (mut stream, _) = listener.accept().unwrap();
                let mut lines = BufReader::new(&stream).lines().map(Result::unwrap);
                let first = lines.next().unwrap();
                lines.take_while(|line| !line.is_empty()).for_each(drop);
                stream
                    .write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 0\r\n\r\n")
                    .unwrap();
                first
            })
        });
        let client = Client::new(Some(Proxy::new(&address, "127.0.0.1")));
        for url in ["http://kyoo.invalid/a", &format!("{address}/b")] {
            client.request("GET", &Url::parse(url).unwrap()).call().unwrap();
        }
        assert_eq!(
            responder.join().unwrap(),
            ["GET http://kyoo.invalid/a HTTP/1.1", "GET /b HTTP/1.1"]
        );
    }

    #[test]
    fn snapshots_keep_the_original_server_and_token() {
        let api = Api::new(Some("https://kyoo.lan".into()), Some("old".into()));
        let snapshot = api.snapshot();
        assert!(api.same_session(&snapshot));
        api.set_session(
            "https://other.lan",
            Some("new".into()),
            CustomHeaders::default(),
        );
        assert!(!api.same_session(&snapshot));
        let request = snapshot.request("GET", "/auth/users/me").unwrap();
        assert_eq!(request.url(), "https://kyoo.lan/auth/users/me");
        assert_eq!(request.header("Authorization"), Some("Bearer old"));
    }

    #[test]
    fn makes_v4_client_ids() {
        let id = client_id();
        assert_eq!(id.len(), 36);
        assert_eq!(&id[14..15], "4");
        assert_ne!(id, client_id());
    }

    #[test]
    fn parses_entries_and_labels_them() {
        let e: Entry = serde_json::from_value(serde_json::json!({
            "kind": "episode", "id": "1", "slug": "s-1x2", "name": "Two",
            "seasonNumber": 1, "episodeNumber": 2, "videos": [],
            "progress": {"percent": 40, "time": 100, "playedDate": null, "videoId": null},
            "unknownField": true
        }))
        .unwrap();
        assert_eq!(e.number_label().as_deref(), Some("S1:E2"));
        assert_eq!(e.percent(), 40.0);
    }

    #[test]
    fn prefers_original_images_and_formats_years() {
        let s: Show = serde_json::from_value(serde_json::json!({
            "kind": "serie", "id": "1", "slug": "s", "name": "S",
            "poster": {"id": "translated", "source": "", "blurhash": ""},
            "original": {"poster": {"id": "original", "source": "", "blurhash": ""}},
            "status": "airing", "startAir": "2019-01-01", "endAir": null
        }))
        .unwrap();
        assert_eq!(s.poster(true).unwrap().id, "original");
        assert_eq!(s.poster(false).unwrap().id, "translated");
        assert_eq!(s.years().as_deref(), Some("2019 – "));
    }

    /// Runs against `tools/mock_kyoo.py` on port 8901.
    #[test]
    #[ignore = "needs tools/mock_kyoo.py running"]
    fn talks_to_the_mock_server() {
        let server = "http://127.0.0.1:8901".to_owned();
        let api = Api::new(Some(server.clone()), None);
        let info = api.probe(&server).unwrap();
        assert!(!info.oidc.is_empty());
        assert!(api.login("someone", "wrong").is_err());

        let code = api.start_device_login().unwrap();
        assert_eq!(code.user_code.len(), 8);
        let mut token = None;
        for _ in 0..5 {
            if let Some(t) = api.poll_device_login(&code.device_code).unwrap() {
                token = Some(t);
                break;
            }
        }
        api.set_token(token);
        assert_eq!(api.me().unwrap().username, "tester");

        let shows = api.shows("name", None, None, 5, false).unwrap();
        assert_eq!(shows.items.len(), 5);
        let rest: Page<Show> = api.page(shows.next.as_deref().unwrap()).unwrap();
        assert!(!rest.items.is_empty());
        assert_eq!(
            api.shows("name", Some("lantern"), None, 50, false)
                .unwrap()
                .items
                .len(),
            1
        );

        let serie = api.show("serie", "lantern-coast").unwrap();
        assert!(serie.next_entry.is_some());
        let seasons = api.seasons("lantern-coast").unwrap();
        assert_eq!(seasons.len(), 2);
        assert_eq!(api.entries("lantern-coast", 2).unwrap().len(), 2);
        assert_eq!(api.last_watched_season("lantern-coast").unwrap(), Some(2));
        let changed = api
            .change_watch_status("serie", "lantern-coast", Some("planned"))
            .unwrap();
        assert_eq!(changed.unwrap().status.as_deref(), Some("planned"));
        assert!(
            api.change_watch_status("serie", "lantern-coast", None)
                .unwrap()
                .is_none()
        );
        api.refresh_show_metadata("serie", "lantern-coast").unwrap();
        let matches = api.metadata_matches("serie", "Lantern Coast").unwrap();
        api.remap_show("serie", "lantern-coast", &matches[0])
            .unwrap();
        assert_eq!(
            api.mapped_videos("serie", "lantern-coast").unwrap().len(),
            5
        );
        assert_eq!(api.find_mapping_videos("s1e2").unwrap().len(), 1);
        let links = api.mapping_entries("vid-lantern-coast-s1e2").unwrap();
        assert_eq!(links[0].slug, "lantern-coast-s1e2");
        api.replace_video_mapping(
            "vid-lantern-coast-s1e2",
            &["lantern-coast-s1e1".into()],
            None,
        )
        .unwrap();

        // The mock server requires authorization on both the initial URL and the redirect.
        let url = api.direct_url("lantern-coast-s1e2", &client_id()).unwrap();
        let player = videox::Player::builder(url.as_str())
            .headers(api.ffmpeg_headers().unwrap())
            .audio(false)
            .open()
            .unwrap();
        let frame = player
            .thumbnails()
            .build()
            .extract(videox::thumbnail::ThumbnailRequest::default())
            .unwrap();
        assert!(frame.width > 0 && frame.height > 0);

        let video = api.video("lantern-coast-s1e2").unwrap();
        assert_eq!(
            video.next.unwrap().video.as_deref(),
            Some("lantern-coast-s1e3")
        );
        let media = api.video_info("lantern-coast-s1e2").unwrap();
        assert_eq!(media.chapters[0].kind, "intro");
        let info = api.media_info("lantern-coast-s1e2").unwrap();
        assert_eq!(info.duration, Some(6.0));
        let directory = tempfile::tempdir().unwrap();
        let download = || {
            api.download_video_to(
                "lantern-coast-s1e2",
                video.path.as_deref(),
                directory.path(),
            )
        };
        let file = download().unwrap();
        assert_eq!(file.file_name().unwrap(), "lantern-coast-s1e2.mkv");
        assert!(file.metadata().unwrap().len() > 0);
        assert!(download().is_err());
        assert!(api.next_up().unwrap().items[0].show.is_some());
        api.save_progress(HistoryItem {
            entry: "entry-lantern-coast-s1e2".into(),
            video_id: Some(video.id),
            percent: 50,
            time: 3,
            played_date: None,
            external: false,
        })
        .unwrap();
    }
}
