//! The interface typeface: the bundled Barlow pair, or a face of the system.
//!
//! The stylesheets read the typeface from `--type-body` and `--type-display`. A small stylesheet
//! sets the two, and changing the setting replaces it while the app runs.

use std::cell::RefCell;
use std::sync::Arc;
use zgui::app::Fonts;
use zgui::prelude::Stylesheet;

const FACES: [&[u8]; 6] = [
    include_bytes!("../../assets/fonts/Barlow-Regular.ttf"),
    include_bytes!("../../assets/fonts/Barlow-Medium.ttf"),
    include_bytes!("../../assets/fonts/Barlow-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/BarlowCondensed-Medium.ttf"),
    include_bytes!("../../assets/fonts/BarlowCondensed-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/BarlowCondensed-Bold.ttf"),
];

const SHEET_NAME: &str = "vyoo-typeface";

thread_local! {
    static SHEET: RefCell<Option<Stylesheet>> = const { RefCell::new(None) };
}

/// Adds the bundled faces under the family names the files declare.
pub fn register(fonts: &Fonts) {
    for face in FACES {
        if let Err(error) = fonts.register(Arc::new(face), None) {
            log::warn!("could not load a bundled font: {error}");
        }
    }
}

/// The typefaces the settings offer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Typeface {
    /// Barlow for text, Barlow Condensed for titles and figures. Bundled with the app.
    #[default]
    Barlow,
    /// The system's sans-serif face for everything.
    System,
    /// The system's monospace face for everything.
    Mono,
}

impl Typeface {
    pub const ALL: [Self; 3] = [Self::Barlow, Self::System, Self::Mono];

    /// The name kept in `config.toml`.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Barlow => "barlow",
            Self::System => "system",
            Self::Mono => "mono",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|face| face.slug() == slug)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Barlow => "Barlow",
            Self::System => "System sans-serif",
            Self::Mono => "System monospace",
        }
    }

    /// The `(text, titles)` font families.
    fn families(self) -> (&'static str, &'static str) {
        match self {
            Self::Barlow => ("\"Barlow\", sans-serif", "\"Barlow Condensed\", sans-serif"),
            Self::System => ("sans-serif", "sans-serif"),
            Self::Mono => ("monospace", "monospace"),
        }
    }

    fn stylesheet(self) -> String {
        let (body, display) = self.families();
        format!(":root:root {{\n    --type-body: {body};\n    --type-display: {display};\n}}\n")
    }
}

/// The typeface saved in `config.toml`, or the default.
pub fn saved() -> Typeface {
    crate::config::Config::load()
        .font
        .as_deref()
        .and_then(Typeface::from_slug)
        .unwrap_or_default()
}

/// Installs the stylesheet for `face`, or replaces the one installed before.
pub fn apply(face: Typeface) {
    SHEET.with_borrow_mut(|sheet| match sheet {
        Some(sheet) => sheet.replace(&face.stylesheet()),
        None => *sheet = Stylesheet::install(SHEET_NAME, &face.stylesheet()),
    });
}

/// Applies `face` and saves it for the next start.
pub fn choose(face: Typeface) {
    apply(face);
    crate::config::Config::update_or_warn(|config| {
        config.font = (face != Typeface::default()).then(|| face.slug().to_owned());
    });
}

#[cfg(test)]
mod tests {
    use super::{SHEET_NAME, Typeface, apply};
    use std::rc::Rc;
    use zgui::reactive::Mounted;
    use zgui::view::{HostHandle, provide_host, stub::StubHost};

    #[test]
    fn changing_the_typeface_replaces_the_installed_stylesheet() {
        zgui::reactive::install().ok();
        let host = Rc::new(StubHost::new());
        let window = Mounted::new();
        window.with(|| {
            provide_host(HostHandle::from_rc(host.clone()));
            apply(Typeface::Barlow);
            assert!(host.stylesheet(SHEET_NAME).unwrap().contains("\"Barlow Condensed\""));
            apply(Typeface::Mono);
            assert!(host.stylesheet(SHEET_NAME).unwrap().contains("--type-display: monospace;"));
        });
    }

    #[test]
    fn every_typeface_round_trips_through_its_slug() {
        for face in Typeface::ALL {
            assert_eq!(Typeface::from_slug(face.slug()), Some(face));
        }
    }

    #[test]
    fn the_stylesheets_set_both_variables() {
        for face in Typeface::ALL {
            let sheet = face.stylesheet();
            assert!(sheet.contains("--type-body:") && sheet.contains("--type-display:"));
        }
    }
}
