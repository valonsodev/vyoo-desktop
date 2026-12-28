//! Endpoints and payloads for the admin pages: unmatched videos and scans, running streams,
//! users and API keys.

use crate::account::{Account, List, is_real_date, perm};
use crate::api::{Api, Entry, MetadataMatch, Page, Show, encode_segment};
use anyhow::Result;
use serde::Deserialize;
use serde_json::{Map, Value, json};

// --- unmatched videos and the scanner ---------------------------------------------------------

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Video {
    pub id: String,
    pub path: String,
    pub version: Option<i64>,
    #[serde(default)]
    pub guess: Guess,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Guess {
    #[serde(default)]
    pub title: String,
    pub kind: Option<String>,
    #[serde(default)]
    pub episodes: Vec<GuessedEpisode>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct GuessedEpisode {
    pub season: Option<i64>,
    pub episode: Option<i64>,
}

impl Guess {
    /// `S1E2, S?E3`, as the web app lists guessed episodes.
    pub fn episodes_label(&self) -> String {
        let n = |v: Option<i64>| v.map_or("?".to_owned(), |v| v.to_string());
        self.episodes
            .iter()
            .map(|e| format!("S{}E{}", n(e.season), n(e.episode)))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScanRequest {
    pub id: String,
    #[serde(default)]
    pub title: String,
    /// `pending`, `running` or `failed`.
    #[serde(default)]
    pub status: String,
    pub error: Option<ScanError>,
    #[serde(default)]
    pub videos: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct ScanError {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub message: String,
}

/// Running, pending and failed scan requests.
pub fn scan_counts(requests: &[ScanRequest]) -> (usize, usize, usize) {
    let count = |s: &str| requests.iter().filter(|r| r.status == s).count();
    (count("running"), count("pending"), count("failed"))
}

pub fn unmatched(api: &Api, query: &str) -> Result<Page<Video>> {
    let path = "/api/videos/unmatched?limit=50";
    let query = query.trim();
    if !query.is_empty() {
        return api.get_json(&crate::api::with_query(path, [("query", query)]));
    }
    api.get_json(path)
}

pub fn scan_status(api: &Api) -> Result<Vec<ScanRequest>> {
    Ok(api.get_json::<List<ScanRequest>>("/scanner/scan")?.into_vec())
}

/// Starts a full scan of the library.
pub fn rescan(api: &Api) -> Result<()> {
    api.send("PUT", "/scanner/scan", None)
}

/// What a file's guessed episodes link it to in `serie`: a special when no season was guessed.
fn episode_links(serie: &str, video: &Video) -> Vec<Value> {
    video
        .guess
        .episodes
        .iter()
        .filter_map(|ep| {
            let episode = ep.episode?;
            Some(match ep.season {
                Some(season) => json!({ "serie": serie, "season": season, "episode": episode }),
                None => json!({ "serie": serie, "special": episode }),
            })
        })
        .collect()
}

/// The body of `PUT /api/videos/link` that links `videos` to `show`, a title in the library.
fn link_body(videos: &[Video], show: &Show) -> Result<Value> {
    let mut items = Vec::new();
    for video in videos {
        let links = if show.kind == "movie" {
            vec![json!({ "movie": show.slug })]
        } else {
            episode_links(&show.slug, video)
        };
        if links.is_empty() {
            anyhow::bail!(
                "No episode number was guessed for {}",
                file_name(&video.path)
            );
        }
        items.push(json!({ "id": video.id, "for": links }));
    }
    Ok(Value::Array(items))
}

/// Links unmatched files to a title already in the library, a series by the episodes guessed
/// from each file's name.
pub fn link_videos(api: &Api, videos: &[Video], show: &Show) -> Result<()> {
    api.send("PUT", "/api/videos/link", Some(link_body(videos, show)?))
}

/// The body of `POST /scanner/{movies,series}`: the provider's title, with `videos` under it.
fn add_body(target: &MetadataMatch, videos: &[Video]) -> Result<Value> {
    let ids = target.provider_ids();
    if ids.is_empty() {
        anyhow::bail!("This result has no provider id");
    }
    let videos: Vec<Value> = videos
        .iter()
        .map(|video| {
            let episodes: Vec<Value> = video
                .guess
                .episodes
                .iter()
                .map(|ep| json!({ "season": ep.season, "episode": ep.episode }))
                .collect();
            json!({ "id": video.id, "episodes": episodes })
        })
        .collect();
    Ok(json!({
        "title": target.name,
        "year": target.year(),
        "externalId": ids,
        "videos": videos,
    }))
}

/// Asks the scanner to add a title from a metadata provider with `videos` under it. `kind` is
/// `movie` or `serie`.
pub fn add_from_provider(
    api: &Api,
    kind: &str,
    target: &MetadataMatch,
    videos: &[Video],
) -> Result<()> {
    let path = format!("/scanner/{}", crate::api::show_resource(kind)?);
    api.send("POST", &path, Some(add_body(target, videos)?))
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

// --- streams ----------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Stream {
    pub id: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub duration: f64,
    pub show: Option<Show>,
    #[serde(default)]
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub viewers: Vec<Viewer>,
    #[serde(default)]
    pub videos: Vec<Track>,
    #[serde(default)]
    pub audios: Vec<Track>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Viewer {
    pub user: Option<Account>,
    pub progress: Option<f64>,
    pub video: Option<ViewerTrack>,
    pub audio: Option<ViewerTrack>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct ViewerTrack {
    pub index: i64,
    #[serde(default)]
    pub quality: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Track {
    pub index: i64,
    #[serde(default)]
    pub quality: String,
    #[serde(default)]
    pub heads: Vec<Head>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Head {
    pub start: f64,
    pub end: f64,
    #[serde(default)]
    pub is_running: bool,
}

impl Stream {
    /// `Show - S1:E2` for an episode, the show's name for a movie, else the file.
    pub fn title(&self) -> String {
        match (&self.show, self.entries.first()) {
            (Some(show), Some(entry)) if show.kind == "serie" => match entry.number_label() {
                Some(n) => format!("{} - {n}", show.name),
                None => show.name.clone(),
            },
            (Some(show), _) => show.name.clone(),
            _ => self.path.clone(),
        }
    }
}

/// Streams the transcoder is serving now. Needs a server with `/api/videos/streams`.
pub fn streams(api: &Api) -> Result<Vec<Stream>> {
    Ok(api.get_json::<List<Stream>>("/api/videos/streams")?.into_vec())
}

// --- users ------------------------------------------------------------------------------------

/// A page of users: the first one without `next`, then the `next` link it gave.
pub fn users(api: &Api, next: Option<&str>) -> Result<Page<Account>> {
    api.get_json(next.unwrap_or("/auth/users"))
}

pub fn verify_user(api: &Api, id: &str) -> Result<Account> {
    edit_user(api, id, json!({ "claims": { "verified": true } }))
}

/// Grants every permission, which the web app calls making someone an administrator.
pub fn grant_all_permissions(api: &Api, id: &str) -> Result<Account> {
    edit_user(api, id, json!({ "claims": { "permissions": perm::ALL } }))
}

pub fn edit_user(api: &Api, id: &str, body: Value) -> Result<Account> {
    api.send_json("PATCH", &format!("/auth/users/{}", encode_segment(id)), Some(body))
}

pub fn delete_user(api: &Api, id: &str) -> Result<()> {
    api.send("DELETE", &format!("/auth/users/{}", encode_segment(id)), None)
}

// --- API keys ---------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ApiKey {
    pub id: String,
    pub name: String,
    /// Spelled so by the server.
    pub create_at: Option<String>,
    pub last_used: Option<String>,
    #[serde(default)]
    pub claims: Map<String, Value>,
    /// `custom`, `env` or `lazy`.
    #[serde(default = "custom")]
    pub kind: String,
    /// Only in the answer to a creation.
    pub token: Option<String>,
}

fn custom() -> String {
    "custom".into()
}

impl ApiKey {
    pub fn permissions(&self) -> Vec<String> {
        self.claims
            .get("permissions")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Environment keys and unclaimed lazy keys live outside the database.
    pub fn is_stored(&self) -> bool {
        is_real_date(self.create_at.as_deref())
    }

    /// Keys defined in the server's environment can't be edited.
    pub fn read_only(&self) -> bool {
        self.kind != "custom"
    }

    /// Why a key can't be edited, if it can't.
    pub fn origin(&self) -> Option<&'static str> {
        match (self.kind.as_str(), self.is_stored()) {
            ("env", _) => Some("Defined via environment variables"),
            ("lazy", true) => Some(
                "Defined via environment variables and claimed by its service. Revoke it to let \
                 the service claim a new one on its next start.",
            ),
            ("lazy", false) => Some(
                "Defined via environment variables, waiting for its service to claim it.",
            ),
            _ => None,
        }
    }
}

/// Key names may only hold ASCII letters.
pub fn key_name(input: &str) -> String {
    input.chars().filter(char::is_ascii_alphabetic).collect()
}

/// The claims to send for a key: its other claims kept, its permissions replaced.
pub fn key_claims(existing: Option<&ApiKey>, permissions: &[String]) -> Value {
    let mut claims = existing.map(|k| k.claims.clone()).unwrap_or_default();
    claims.insert("permissions".into(), json!(permissions));
    Value::Object(claims)
}

pub fn api_keys(api: &Api) -> Result<Vec<ApiKey>> {
    Ok(api.get_json::<List<ApiKey>>("/auth/keys")?.into_vec())
}

/// Creates a key. The answer holds the token, which the server never shows again.
pub fn create_key(api: &Api, name: &str, permissions: &[String]) -> Result<ApiKey> {
    api.send_json(
        "POST",
        "/auth/keys",
        Some(json!({ "name": name, "claims": key_claims(None, permissions) })),
    )
}

pub fn edit_key(api: &Api, key: &ApiKey, name: &str, permissions: &[String]) -> Result<ApiKey> {
    let mut body = json!({ "claims": key_claims(Some(key), permissions) });
    if name != key.name {
        body["name"] = json!(name);
    }
    api.send_json("PATCH", &format!("/auth/keys/{}", encode_segment(&key.id)), Some(body))
}

pub fn delete_key(api: &Api, id: &str) -> Result<()> {
    api.send("DELETE", &format!("/auth/keys/{}", encode_segment(id)), None)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;

    /// Answers each request with the first route matching its method and path (without the
    /// query), and reports `METHOD path body` for every request it gets.
    fn serve(routes: Vec<(&'static str, &'static str, u16, Value)>) -> (Api, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let mut parts = line.split_whitespace();
                let method = parts.next().unwrap_or_default().to_owned();
                let target = parts.next().unwrap_or_default().to_owned();
                let mut length = 0;
                loop {
                    let mut header = String::new();
                    reader.read_line(&mut header).unwrap();
                    if header.trim().is_empty() {
                        break;
                    }
                    let lower = header.to_ascii_lowercase();
                    if let Some(v) = lower.strip_prefix("content-length:") {
                        length = v.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let path = target.split('?').next().unwrap().to_owned();
                let _ = tx.send(format!("{method} {target} {}", String::from_utf8_lossy(&body)));
                let (status, answer) = routes
                    .iter()
                    .find(|(m, p, _, _)| *m == method && *p == path)
                    .map(|(_, _, s, b)| (*s, if b.is_null() { String::new() } else { b.to_string() }))
                    .unwrap_or((404, json!({"message": "nope"}).to_string()));
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                    answer.len()
                );
            }
        });
        (Api::new(Some(base), Some("token".into())), rx)
    }

    #[test]
    fn sends_account_and_admin_requests() {
        let me = json!({"id": "u1", "username": "zoriya", "claims": {
            "permissions": ["users.read"], "settings": {"audioLanguage": "jpn"}}});
        let (api, requests) = serve(vec![
            ("GET", "/auth/users/me", 200, me.clone()),
            ("PATCH", "/auth/users/me", 200, me.clone()),
            ("PUT", "/scanner/scan", 204, Value::Null),
            ("PATCH", "/auth/device", 404, json!({"message": "Invalid code"})),
            ("POST", "/auth/keys", 201, json!({"id": "k", "name": "app", "claims": {},
                "kind": "custom", "token": "secret", "createAt": "2026-01-01T00:00:00Z"})),
            ("GET", "/api/profiles/me/watchlist", 200, json!({"items": [], "next": null})),
        ]);
        let next = move || requests.recv().unwrap();

        let account = crate::account::me(&api).unwrap();
        assert!(next().starts_with("GET /auth/users/me "));
        crate::account::set_setting(&api, &account, "subtitleLanguage", json!("eng")).unwrap();
        let patch = next();
        assert!(patch.starts_with("PATCH /auth/users/me "), "{patch}");
        let body: Value = serde_json::from_str(patch.splitn(3, ' ').nth(2).unwrap()).unwrap();
        assert_eq!(body["claims"]["settings"], json!({"audioLanguage": "jpn", "subtitleLanguage": "eng"}));

        rescan(&api).unwrap();
        assert!(next().starts_with("PUT /scanner/scan "));

        let err = crate::account::approve_device(&api, "ABCD-EFGH").unwrap_err();
        assert_eq!(err.downcast_ref::<crate::api::ApiError>().unwrap().status, 404);
        assert!(next().contains(r#"{"code":"ABCD-EFGH"}"#));

        let key = create_key(&api, "app", &["core.read".into()]).unwrap();
        assert_eq!(key.token.as_deref(), Some("secret"));
        assert!(next().contains(r#""permissions":["core.read"]"#));

        crate::account::watchlist(&api, "me", "planned").unwrap();
        assert_eq!(
            next().trim(),
            "GET /api/profiles/me/watchlist?limit=60&filter=watchStatus+eq+planned"
        );
    }

    #[test]
    fn parses_unmatched_videos_and_scans() {
        let page: Page<Video> = serde_json::from_value(json!({
            "items": [{"id": "v1", "path": "/m/a.mkv", "rendering": "x", "part": null,
                       "version": 2, "createdAt": "", "updatedAt": "",
                       "guess": {"title": "A", "kind": "episode", "from": "guessit",
                                 "episodes": [{"season": 1, "episode": 2},
                                              {"season": null, "episode": 3}],
                                 "history": []}}],
            "this": "", "next": null
        }))
        .unwrap();
        assert_eq!(page.items[0].guess.episodes_label(), "S1E2, S?E3");

        let scans: List<ScanRequest> = serde_json::from_value(json!({"items": [
            {"id": "1", "kind": "movie", "title": "A", "year": null, "status": "running",
             "error": null, "startedAt": null, "videos": ["v1"]},
            {"id": "2", "kind": "movie", "title": "B", "year": null, "status": "failed",
             "error": {"title": "E", "message": "boom", "traceback": []}, "videos": []}
        ], "this": "", "next": null}))
        .unwrap();
        let scans = scans.into_vec();
        assert_eq!(scan_counts(&scans), (1, 0, 1));
        assert_eq!(scans[1].error.as_ref().unwrap().message, "boom");
    }

    #[test]
    fn parses_streams_and_titles_them() {
        let streams: List<Stream> = serde_json::from_value(json!([{
            "id": "v", "path": "/m/s.mkv", "duration": 1200.0,
            "show": {"kind": "serie", "id": "s", "slug": "s", "name": "Show"},
            "entries": [{"kind": "episode", "id": "e", "slug": "e",
                         "seasonNumber": 1, "episodeNumber": 2}],
            "viewers": [{"user": null, "progress": 30.0,
                         "video": {"index": 0, "quality": "720p", "head": 4},
                         "audio": null}],
            "videos": [{"index": 0, "quality": "720p",
                        "heads": [{"start": 0, "end": 60, "startHead": 0, "endHead": 6,
                                   "isRunning": true}]}],
            "audios": []
        }]))
        .unwrap();
        let s = &streams.into_vec()[0];
        assert_eq!(s.title(), "Show - S1:E2");
        assert!(s.videos[0].heads[0].is_running);
        assert_eq!(s.viewers[0].video.as_ref().unwrap().quality, "720p");
    }

    #[test]
    fn api_keys_keep_other_claims_and_know_their_origin() {
        let key: ApiKey = serde_json::from_value(json!({
            "id": "k", "name": "scanner", "createAt": "0001-01-01T00:00:00Z",
            "lastUsed": "0001-01-01T00:00:00Z", "kind": "env",
            "claims": {"permissions": ["core.read"], "sub": "scanner"}
        }))
        .unwrap();
        assert!(!key.is_stored() && key.read_only());
        assert_eq!(key.origin(), Some("Defined via environment variables"));
        assert_eq!(key.permissions(), vec!["core.read".to_string()]);
        assert_eq!(
            key_claims(Some(&key), &["users.read".into()]),
            json!({"permissions": ["users.read"], "sub": "scanner"})
        );
        assert_eq!(key_name("my-app 2"), "myapp");
    }

    fn video(id: &str, episodes: Value) -> Video {
        serde_json::from_value(json!({
            "id": id, "path": format!("/media/Show/{id}.mkv"),
            "guess": {"title": "Show", "kind": "episode", "episodes": episodes}
        }))
        .unwrap()
    }

    #[test]
    fn links_files_to_a_library_series_by_their_guessed_episodes() {
        let show: Show = serde_json::from_value(json!({
            "kind": "serie", "id": "1", "slug": "konosuba", "name": "KonoSuba"
        }))
        .unwrap();
        let videos = [
            video("a", json!([{"season": 3, "episode": 10}])),
            video("b", json!([{"season": null, "episode": 2}])),
        ];
        assert_eq!(
            link_body(&videos, &show).unwrap(),
            json!([
                {"id": "a", "for": [{"serie": "konosuba", "season": 3, "episode": 10}]},
                {"id": "b", "for": [{"serie": "konosuba", "special": 2}]},
            ])
        );
        let unknown = [video("c", json!([]))];
        assert!(link_body(&unknown, &show).is_err());
    }

    #[test]
    fn links_a_file_to_a_library_movie() {
        let show: Show = serde_json::from_value(json!({
            "kind": "movie", "id": "1", "slug": "dune", "name": "Dune"
        }))
        .unwrap();
        assert_eq!(
            link_body(&[video("a", json!([]))], &show).unwrap(),
            json!([{"id": "a", "for": [{"movie": "dune"}]}])
        );
    }

    #[test]
    fn adds_a_provider_title_with_the_files_under_it() {
        let target: MetadataMatch = serde_json::from_value(json!({
            "id": "x", "name": "KonoSuba", "startAir": "2016-01-14",
            "externalId": {"tmdb": [{"dataId": "65844"}], "tvdb": [{"dataId": "305074"}]}
        }))
        .unwrap();
        assert_eq!(
            add_body(
                &target,
                &[video("a", json!([{"season": 3, "episode": 10}]))]
            )
            .unwrap(),
            json!({
                "title": "KonoSuba", "year": 2016,
                "externalId": {"tmdb": "65844", "tvdb": "305074"},
                "videos": [{"id": "a", "episodes": [{"season": 3, "episode": 10}]}],
            })
        );
    }
}
