//! Language names for track codes, and the short names of subtitle formats.

/// Languages offered in Settings, as the ISO 639-2 codes media files carry.
pub const LANGUAGES: [(&str, &str); 30] = [
    ("eng", "English"),
    ("jpn", "Japanese"),
    ("fre", "French"),
    ("ger", "German"),
    ("spa", "Spanish"),
    ("ita", "Italian"),
    ("por", "Portuguese"),
    ("rus", "Russian"),
    ("chi", "Chinese"),
    ("kor", "Korean"),
    ("ara", "Arabic"),
    ("hin", "Hindi"),
    ("dut", "Dutch"),
    ("swe", "Swedish"),
    ("nor", "Norwegian"),
    ("dan", "Danish"),
    ("fin", "Finnish"),
    ("pol", "Polish"),
    ("cze", "Czech"),
    ("hun", "Hungarian"),
    ("gre", "Greek"),
    ("tur", "Turkish"),
    ("heb", "Hebrew"),
    ("tha", "Thai"),
    ("vie", "Vietnamese"),
    ("ind", "Indonesian"),
    ("ukr", "Ukrainian"),
    ("rum", "Romanian"),
    ("cat", "Catalan"),
    ("gle", "Irish"),
];

/// Two-letter and terminology codes for the languages above, and a few more files use.
const OTHER_CODES: [(&str, &str); 44] = [
    ("en", "eng"),
    ("ja", "jpn"),
    ("fr", "fre"),
    ("fra", "fre"),
    ("de", "ger"),
    ("deu", "ger"),
    ("es", "spa"),
    ("it", "ita"),
    ("pt", "por"),
    ("ru", "rus"),
    ("zh", "chi"),
    ("zho", "chi"),
    ("ko", "kor"),
    ("ar", "ara"),
    ("hi", "hin"),
    ("nl", "dut"),
    ("nld", "dut"),
    ("sv", "swe"),
    ("no", "nor"),
    ("nb", "nor"),
    ("nob", "nor"),
    ("da", "dan"),
    ("fi", "fin"),
    ("pl", "pol"),
    ("cs", "cze"),
    ("ces", "cze"),
    ("hu", "hun"),
    ("el", "gre"),
    ("ell", "gre"),
    ("tr", "tur"),
    ("he", "heb"),
    ("th", "tha"),
    ("vi", "vie"),
    ("id", "ind"),
    ("uk", "ukr"),
    ("ro", "rum"),
    ("ron", "rum"),
    ("ca", "cat"),
    ("ga", "gle"),
    ("bg", "bul"),
    ("bul", "bul"),
    ("hr", "hrv"),
    ("hrv", "hrv"),
    ("ms", "may"),
];

const MORE_NAMES: [(&str, &str); 6] = [
    ("bul", "Bulgarian"),
    ("hrv", "Croatian"),
    ("may", "Malay"),
    ("est", "Estonian"),
    ("lav", "Latvian"),
    ("lit", "Lithuanian"),
];

/// The one code used here for a language that has several, as `fre` for `fr`, `fra` or `FRE`.
pub fn canonical(code: &str) -> String {
    let code = code.trim().to_ascii_lowercase();
    match OTHER_CODES.iter().find(|(other, _)| *other == code) {
        Some((_, main)) => (*main).to_owned(),
        None => code,
    }
}

/// The English name of a language code such as `eng`, `en` or `fra`.
pub fn name(code: &str) -> Option<&'static str> {
    let code = canonical(code);
    LANGUAGES
        .iter()
        .chain(MORE_NAMES.iter())
        .find(|(c, _)| *c == code)
        .map(|(_, name)| *name)
}

/// What a track is called in the player: its language, then what its title adds, as
/// `English (Forced)` for a track titled `Forced` in `eng`.
pub fn track_name(title: &str, language: &str, forced: bool, index: usize) -> String {
    let title = title.trim();
    let language = language.trim();
    let named = (!language.is_empty() && !language.eq_ignore_ascii_case("und"))
        .then(|| name(language).map_or_else(|| language.to_owned(), str::to_owned));
    let mut extra: Vec<String> = Vec::new();
    match &named {
        // A title that only repeats the language adds nothing.
        Some(lang) if title.eq_ignore_ascii_case(lang) || title.eq_ignore_ascii_case(language) => {}
        Some(lang) if !title.is_empty() => {
            // `Forced eng` or `English SDH` keep what is not the language.
            let rest: Vec<&str> = title
                .split_whitespace()
                .filter(|w| !w.eq_ignore_ascii_case(lang) && !w.eq_ignore_ascii_case(language))
                .collect();
            if !rest.is_empty() {
                extra.push(rest.join(" "));
            }
        }
        _ if !title.is_empty() => extra.push(title.to_owned()),
        _ => {}
    }
    if forced && !extra.iter().any(|e| e.to_ascii_lowercase().contains("forced")) {
        extra.push("Forced".to_owned());
    }
    match (named, extra.is_empty()) {
        (Some(lang), true) => lang,
        (Some(lang), false) => format!("{lang} ({})", extra.join(", ")),
        (None, false) => extra.join(", "),
        (None, true) => format!("Track {}", index + 1),
    }
}

/// The short name of a subtitle or audio format, as `SRT` for FFmpeg's `subrip`.
pub fn format_name(codec: &str) -> String {
    match codec.trim().to_ascii_lowercase().as_str() {
        "" => String::new(),
        "subrip" | "srt" => "SRT".into(),
        "webvtt" | "vtt" => "VTT".into(),
        "mov_text" | "tx3g" => "Text".into(),
        "hdmv_pgs_subtitle" | "pgssub" => "PGS".into(),
        "dvd_subtitle" | "dvdsub" => "VobSub".into(),
        "dvb_subtitle" => "DVB".into(),
        other => other.to_ascii_uppercase(),
    }
}

/// Whether the viewer's subtitle style applies to this format: plain text does, ASS and SSA
/// keep their own styles, and picture subtitles cannot change.
pub fn takes_style(codec: &str) -> bool {
    !matches!(
        codec.trim().to_ascii_lowercase().as_str(),
        "ass" | "ssa" | "hdmv_pgs_subtitle" | "pgssub" | "dvd_subtitle" | "dvdsub" | "dvb_subtitle" | "xsub"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_tracks_by_language_first() {
        assert_eq!(track_name("Forced", "eng", false, 0), "English (Forced)");
        assert_eq!(track_name("", "eng", true, 0), "English (Forced)");
        assert_eq!(track_name("British", "eng", false, 0), "English (British)");
        assert_eq!(track_name("English SDH", "en", false, 0), "English (SDH)");
        assert_eq!(track_name("English", "eng", false, 0), "English");
        assert_eq!(track_name("", "fra", false, 0), "French");
        assert_eq!(track_name("", "xyz", false, 0), "xyz");
        assert_eq!(track_name("Commentary", "", false, 0), "Commentary");
        assert_eq!(track_name("", "und", false, 2), "Track 3");
    }

    #[test]
    fn shortens_formats_and_knows_which_take_a_style() {
        assert_eq!(format_name("subrip"), "SRT");
        assert_eq!(format_name("hdmv_pgs_subtitle"), "PGS");
        assert_eq!(format_name("eac3"), "EAC3");
        assert!(takes_style("subrip"));
        assert!(!takes_style("ass"));
        assert!(!takes_style("hdmv_pgs_subtitle"));
    }
}
