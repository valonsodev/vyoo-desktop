use super::{Api, Entry, Page, WatchStatus, encode_segment};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub path: Option<String>,
    pub container: Option<String>,
    pub duration: Option<f64>,
    pub size: Option<u64>,
    pub videos: Option<Vec<TrackInfo>>,
    pub audios: Option<Vec<TrackInfo>>,
    pub subtitles: Option<Vec<TrackInfo>>,
}

#[derive(Deserialize)]
pub struct TrackInfo {
    pub codec: Option<String>,
    pub language: Option<String>,
    pub title: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub channels: Option<u32>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetadataMatch {
    pub id: String,
    pub name: String,
    pub air_date: Option<String>,
    pub start_air: Option<String>,
    #[serde(default)]
    external_id: BTreeMap<String, Vec<ExternalId>>,
}

impl MetadataMatch {
    pub fn year(&self) -> Option<i32> {
        self.air_date
            .as_ref()
            .or(self.start_air.as_ref())?
            .get(..4)?
            .parse()
            .ok()
    }

    /// One id per provider, as the scanner takes them.
    pub fn provider_ids(&self) -> BTreeMap<&str, &str> {
        self.external_id
            .iter()
            .filter_map(|(provider, ids)| Some((provider.as_str(), ids.first()?.data_id.as_str())))
            .collect()
    }
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExternalId {
    data_id: String,
}

#[derive(Clone, Deserialize)]
pub struct MappingVideo {
    pub id: String,
    pub path: String,
}

impl Api {
    pub fn last_watched_season(&self, serie: &str) -> Result<Option<i64>> {
        if self.token().is_none() {
            return Ok(None);
        }
        let page: Page<Entry> = self.get(&super::with_query(
            &format!("/api/series/{}/entries?limit=1&sort=-playedDate", encode_segment(serie)),
            [("filter", "kind ne movie")],
        ))?;
        Ok(page.items.first().and_then(|entry| {
            let progress = entry.progress.as_ref()?;
            progress.played_date.as_ref()?;
            Some(entry.season_number.unwrap_or(0))
        }))
    }

    pub fn change_watch_status(
        &self,
        kind: &str,
        slug: &str,
        status: Option<&str>,
    ) -> Result<Option<WatchStatus>> {
        let path = format!("/api/{}/{}/watchstatus", show_resource(kind)?, encode_segment(slug));
        match status {
            Some(status) => {
                let response = self.call(
                    self.request("POST", &path)?,
                    Some(serde_json::json!({ "status": status })),
                )?;
                Ok(Some(response.into_json()?))
            }
            None => {
                self.call(self.request("DELETE", &path)?, None)?;
                Ok(None)
            }
        }
    }

    pub fn refresh_show_metadata(&self, kind: &str, slug: &str) -> Result<()> {
        let path = format!("/scanner/{}/{}/refresh", show_resource(kind)?, encode_segment(slug));
        self.call(self.request("POST", &path)?, None)?;
        Ok(())
    }

    pub fn delete_show(&self, kind: &str, slug: &str) -> Result<()> {
        let path = format!("/api/{}/{}", show_resource(kind)?, encode_segment(slug));
        self.call(self.request("DELETE", &path)?, None)?;
        Ok(())
    }

    pub fn media_info(&self, slug: &str) -> Result<MediaInfo> {
        self.get(&format!("/api/videos/{}/info", encode_segment(slug)))
    }

    pub fn metadata_matches(&self, kind: &str, query: &str) -> Result<Vec<MetadataMatch>> {
        let page: Page<MetadataMatch> = self.get(&super::with_query(
            &format!("/scanner/{}", show_resource(kind)?),
            [("query", query)],
        ))?;
        Ok(page.items)
    }

    pub fn remap_show(&self, kind: &str, slug: &str, target: &MetadataMatch) -> Result<()> {
        let path = format!("/scanner/{}/{}/remap", show_resource(kind)?, encode_segment(slug));
        let external_ids = target.provider_ids();
        if external_ids.is_empty() {
            bail!("The selected title has no provider IDs");
        }
        self.call(
            self.request("POST", &path)?,
            Some(serde_json::json!({
                "title": target.name,
                "year": target.year(),
                "externalId": external_ids,
                "videos": [],
            })),
        )?;
        Ok(())
    }

    pub fn mapped_videos(&self, kind: &str, slug: &str) -> Result<Vec<MappingVideo>> {
        if kind == "movie" {
            return Ok(self
                .show(kind, slug)?
                .videos
                .unwrap_or_default()
                .into_iter()
                .map(|video| MappingVideo {
                    id: video.id,
                    path: video.path.unwrap_or(video.slug),
                })
                .collect());
        }
        self.all(&format!("/api/series/{}/videos?limit=250", encode_segment(slug)))
    }

    pub fn find_mapping_videos(&self, query: &str) -> Result<Vec<MappingVideo>> {
        let page: Page<MappingVideo> = self.get(&super::with_query(
            "/api/videos?sort=path&limit=50",
            [("query", query)],
        ))?;
        Ok(page.items)
    }

    pub fn mapping_entries(&self, video_id: &str) -> Result<Vec<Entry>> {
        let video: super::FullVideo = self.get(&format!("/api/videos/{}", encode_segment(video_id)))?;
        Ok(video.entries)
    }

    pub fn series_mapping_entries(&self, slug: &str) -> Result<Vec<Entry>> {
        self.all(&format!("/api/series/{}/entries?limit=250", encode_segment(slug)))
    }

    pub fn replace_video_mapping(
        &self,
        id: &str,
        entries: &[String],
        movie: Option<&str>,
    ) -> Result<()> {
        let mut links: Vec<_> = entries
            .iter()
            .map(|slug| serde_json::json!({ "slug": slug }))
            .collect();
        if let Some(movie) = movie {
            links.push(serde_json::json!({ "movie": movie }));
        }
        self.call(
            self.request("PUT", "/api/videos/link")?,
            Some(serde_json::json!([
                { "id": id, "for": links }
            ])),
        )?;
        Ok(())
    }

    /// Where downloads are saved: the user's Downloads folder.
    pub fn download_dir() -> Result<PathBuf> {
        dirs::download_dir()
            .or_else(|| dirs::home_dir().map(|home| home.join("Downloads")))
            .context("No Downloads directory is configured")
    }

    /// The file a video is saved as in `dir`: its name on the server, else its slug.
    pub fn download_path(dir: &Path, slug: &str, server_path: Option<&str>) -> PathBuf {
        let filename = server_path
            .and_then(|path| path.rsplit(['/', '\\']).next())
            .filter(|name| !name.starts_with('.') && !name.is_empty() && !name.contains(':'))
            .map(str::to_owned)
            .unwrap_or_else(|| encode_segment(slug));
        dir.join(Path::new(&filename))
    }

    /// Saves a video in `dir`, telling `progress` the bytes saved and the size when known.
    /// Stops early, keeping nothing, once `cancel` is set.
    pub fn download_video_with(
        &self,
        slug: &str,
        server_path: Option<&str>,
        dir: &Path,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(u64, Option<u64>),
    ) -> Result<PathBuf> {
        fs::create_dir_all(dir)?;
        let destination = Self::download_path(dir, slug, server_path);
        if destination.exists() {
            bail!("{} already exists", destination.display());
        }
        let response = self.call(
            self.request("GET", &format!("/api/videos/{}/direct", encode_segment(slug)))?,
            None,
        )?;
        let size = response
            .header("Content-Length")
            .and_then(|n| n.parse::<u64>().ok());
        let mut pending = tempfile::NamedTempFile::new_in(dir)?;
        let mut reader = response.into_reader();
        let mut buffer = vec![0; 256 * 1024];
        let mut saved = 0u64;
        progress(0, size);
        loop {
            if cancel.load(Ordering::Relaxed) {
                bail!("The download was cancelled");
            }
            let read = match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => read,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e.into()),
            };
            pending.write_all(&buffer[..read])?;
            saved += read as u64;
            progress(saved, size);
        }
        if let Some(size) = size
            && saved != size
        {
            bail!("The download stopped after {saved} of {size} bytes");
        }
        pending.persist_noclobber(&destination)?;
        Ok(destination)
    }

    #[cfg(test)]
    pub(super) fn download_video_to(
        &self,
        slug: &str,
        server_path: Option<&str>,
        dir: &Path,
    ) -> Result<PathBuf> {
        self.download_video_with(slug, server_path, dir, &AtomicBool::new(false), &mut |_, _| {})
    }

    /// Marks an episode watched (all of it) or unwatched (none of it).
    pub fn set_watched(&self, entry_id: &str, video_id: Option<&str>, watched: bool) -> Result<()> {
        self.save_progress(super::HistoryItem {
            entry: entry_id.to_owned(),
            video_id: if watched { None } else { video_id.map(str::to_owned) },
            percent: if watched { 100 } else { 0 },
            time: 0,
            played_date: None,
            external: true,
        })
    }

    /// Marks every episode of a season watched.
    pub fn mark_season_watched(&self, serie: &str, season: i64) -> Result<()> {
        self.send(
            "POST",
            &format!("/api/series/{}/seasons/{season}/history", encode_segment(serie)),
            None,
        )
    }
}

pub(crate) fn show_resource(kind: &str) -> Result<&'static str> {
    match kind {
        "movie" => Ok("movies"),
        "serie" => Ok("series"),
        "collection" => Ok("collections"),
        _ => bail!("Unsupported show type {kind}"),
    }
}
