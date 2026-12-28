use super::ExtSub;
use crate::account::Settings;
use crate::api::{ChapterInfo, FullVideo, VideoInfo};
use videox::Player;

#[derive(PartialEq, Eq, Debug)]
pub(super) enum ChapterMode {
    Manual,
    Auto,
    Disabled,
}

pub(super) fn chapter_mode(settings: Option<&Settings>, chapter: &ChapterInfo) -> ChapterMode {
    let setting = settings
        .and_then(|s| s.chapter_skip.get(&chapter.kind))
        .map(String::as_str);
    match setting {
        Some("disabled") => ChapterMode::Disabled,
        Some("autoSkip") => ChapterMode::Auto,
        Some("autoSkipExceptFirstAppearance") if chapter.first_appearance == Some(false) => {
            ChapterMode::Auto
        }
        _ => ChapterMode::Manual,
    }
}

/// Apply account defaults before seeking to the resume point. Manual changes
/// made in the watch screen override these selections for the current video.
pub(super) fn select_tracks(
    player: &mut Player,
    video: &FullVideo,
    info: &VideoInfo,
    external: &[ExtSub],
    settings: &Settings,
) -> Option<usize> {
    let tracks = player.info();
    let mut selection = player.selection();
    let audio_language = match settings.audio_language.as_str() {
        "default" => None,
        "original" => video
            .show
            .as_ref()
            .and_then(|show| show.original.as_ref())
            .and_then(|original| original.language.as_deref()),
        code => Some(code),
    };
    let default_audio = info
        .audios
        .as_deref()
        .unwrap_or_default()
        .iter()
        .find(|audio| audio.is_default);
    let preferred_audio = audio_language
        .and_then(|lang| {
            tracks.audio.iter().find(|track| speaks(&track.language, lang))
        })
        .or_else(|| {
            let audio = default_audio?;
            let candidates = || tracks.audio.iter();
            candidates()
                .find(|track| {
                    audio.index == i32::try_from(track.id.index()).ok()
                        && audio
                            .language
                            .as_deref()
                            .is_none_or(|lang| speaks(&track.language, lang))
                })
                .or_else(|| {
                    let lang = audio.language.as_deref()?;
                    candidates().find(|track| speaks(&track.language, lang))
                })
        });
    if let Some(track) = preferred_audio {
        selection.audio = Some(track.id);
    }

    let embedded_subtitle = settings.subtitle_language.as_deref().and_then(|lang| {
        let details = |id: videox::SubtitleTrackId| {
            info.subtitles
                .iter()
                .find(|track| !track.is_external && track.index == Some(i64::from(id.index())))
        };
        let subtitles = || tracks.subtitles.iter();
        if lang == "default" {
            return subtitles()
                .find(|track| details(track.id).is_some_and(|track| track.is_default));
        }
        let mut matches = subtitles().filter(|track| speaks(&track.language, lang));
        matches
            .clone()
            .find(|track| !details(track.id).is_some_and(|track| track.is_forced))
            .or_else(|| matches.next())
    });
    let selected_external = settings.subtitle_language.as_deref().and_then(|lang| {
        if lang == "default" {
            return external.iter().position(|track| track.is_default);
        }
        external.iter().position(|track| {
            !track.is_forced
                && track
                    .language
                    .as_deref()
                    .is_some_and(|code| language_matches(code, lang))
        })
    });
    let fallback_subtitle =
        if settings.subtitle_language.as_deref() == Some("default") && info.subtitles.is_empty() {
            selection.subtitle
        } else {
            None
        };
    selection.subtitle = embedded_subtitle
        .map(|t| t.id)
        .or(fallback_subtitle);
    if let Err(error) = player.select(selection) {
        log::warn!("could not apply playback track preferences: {error:#}");
        return None;
    }
    if selection.subtitle.is_none()
        && let Some(index) = selected_external
    {
        if let Err(error) = player.set_external_subtitles(&external[index].path) {
            log::warn!("Failed to set subtitles: {error}");
            return None;
        }
        return Some(index);
    }
    None
}

fn speaks(language: &Option<String>, preferred: &str) -> bool {
    language.as_deref().is_some_and(|actual| language_matches(actual, preferred))
}

fn language_matches(actual: &str, preferred: &str) -> bool {
    fn primary(code: &str) -> &str {
        code.trim().split(['-', '_']).next().unwrap_or_default()
    }

    let (actual, preferred) = (primary(actual), primary(preferred));
    !actual.is_empty()
        && !preferred.is_empty()
        && crate::lang::canonical(actual) == crate::lang::canonical(preferred)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_regional_and_alternative_language_codes() {
        assert!(language_matches("es-419", "spa"));
        assert!(language_matches("FRA", "fre"));
        assert!(language_matches("nb-NO", "nor"));
        assert!(!language_matches("eng", "jpn"));
        assert!(!language_matches("", ""));
    }

    #[test]
    fn protects_first_chapter_appearances_from_auto_skip() {
        let mut settings = Settings::parse(None);
        settings
            .chapter_skip
            .insert("intro".into(), "autoSkipExceptFirstAppearance".into());
        let mut intro = ChapterInfo {
            kind: "intro".into(),
            first_appearance: Some(true),
            ..Default::default()
        };
        assert_eq!(chapter_mode(Some(&settings), &intro), ChapterMode::Manual);
        intro.first_appearance = Some(false);
        assert_eq!(chapter_mode(Some(&settings), &intro), ChapterMode::Auto);
        settings
            .chapter_skip
            .insert("intro".into(), "disabled".into());
        assert_eq!(chapter_mode(Some(&settings), &intro), ChapterMode::Disabled);
    }
}
