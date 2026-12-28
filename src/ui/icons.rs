//! Inline SVG icons.

pub const ICON_MORE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><circle cx="5" cy="12" r="2"/><circle cx="12" cy="12" r="2"/><circle cx="19" cy="12" r="2"/></svg>"#;

pub const ICON_PLAY: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M7.5 5.3C7.5 4.5 8.4 4.0 9.1 4.4L19.4 11.1C20.0 11.5 20.0 12.5 19.4 12.9L9.1 19.6C8.4 20.0 7.5 19.5 7.5 18.7Z" fill="currentColor"/></svg>"##;
pub const ICON_PAUSE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="6" y="4.5" width="4.2" height="15" rx="1.4" fill="currentColor"/><rect x="13.8" y="4.5" width="4.2" height="15" rx="1.4" fill="currentColor"/></svg>"##;
pub const ICON_PREV: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="5" y="5.5" width="2.2" height="13" rx="1" fill="currentColor"/><path d="M18.2 6.2c0-.7-.8-1.1-1.4-.7L8.8 11.3c-.5.3-.5 1.1 0 1.4l8 5.8c.6.4 1.4 0 1.4-.7Z" fill="currentColor"/></svg>"##;
pub const ICON_NEXT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="16.8" y="5.5" width="2.2" height="13" rx="1" fill="currentColor"/><path d="M5.8 6.2c0-.7.8-1.1 1.4-.7l8 5.8c.5.3.5 1.1 0 1.4l-8 5.8c-.6.4-1.4 0-1.4-.7Z" fill="currentColor"/></svg>"##;
pub const ICON_VOL_HIGH: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M11 5L6 9H3v6h3l5 4V5z" fill="currentColor" stroke="none"/><path d="M15.5 8.5a5 5 0 0 1 0 7"/><path d="M18.8 5.8a9 9 0 0 1 0 12.4"/></svg>"##;
pub const ICON_VOL_MUTE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M11 5L6 9H3v6h3l5 4V5z" fill="currentColor" stroke="none"/><path d="M21 9l-6 6"/><path d="M15 9l6 6"/></svg>"##;
pub const ICON_CHECK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>"##;
pub const ICON_FS_ENTER: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M4 9V4h5"/><path d="M20 9V4h-5"/><path d="M4 15v5h5"/><path d="M20 15v5h-5"/></svg>"##;
pub const ICON_FS_EXIT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M9 4v5H4"/><path d="M15 4v5h5"/><path d="M9 20v-5H4"/><path d="M15 20v-5h5"/></svg>"##;
pub const ICON_BACK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M15 5l-7 7 7 7"/></svg>"##;
pub const ICON_SEARCH: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="6.5"/><path d="M20 20l-4.2-4.2"/></svg>"##;
pub const ICON_LOGOUT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M14 4h4a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-4"/><path d="M10 16l-4-4 4-4"/><path d="M6 12h10"/></svg>"##;

// Apache-2.0 Google Material Icons, shared with the Charybdis desktop icon set.
use zgui_ui_icons::IconData;

pub const ACCOUNT_CIRCLE: IconData = IconData::new(
    "account-circle",
    24.0,
    "M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm0 4c1.93 0 3.5 1.57 3.5 3.5S13.93 13 12 13s-3.5-1.57-3.5-3.5S10.07 6 12 6zm0 14c-2.03 0-4.43-.82-6.14-2.88C7.55 15.8 9.68 15 12 15s4.45.8 6.14 2.12C16.43 19.18 14.03 20 12 20z",
);

pub const COPY: IconData = IconData::new(
    "copy",
    24.0,
    "M4,2 H17 V4 H4 V18 H2 V4 C2,2.9 2.9,2 4,2 Z \
     M8,6 H20 C21.1,6 22,6.9 22,8 V21 C22,22.1 21.1,23 20,23 H8 C6.9,23 6,22.1 6,21 V8 C6,6.9 6.9,6 8,6 Z \
     M8,8 V21 H20 V8 Z",
);

pub const DELETE: IconData = IconData::new(
    "delete",
    24.0,
    "M6 19c0 1.1.9 2 2 2h8c1.1 0 2-.9 2-2V7H6v12zM19 4h-3.5l-1-1h-5l-1 1H5v2h14V4z",
);

pub const DOWNLOAD: IconData =
    IconData::new("download", 24.0, "M5,20h14v-2H5zM19,9h-4V3H9v6H5l7,7z");

pub const EDIT: IconData = IconData::new(
    "edit",
    24.0,
    "M3 17.25V21h3.75L17.81 9.94l-3.75-3.75L3 17.25zM20.71 7.04c.39-.39.39-1.02 0-1.41l-2.34-2.34c-.39-.39-1.02-.39-1.41 0l-1.83 1.83 3.75 3.75 1.83-1.83z",
);

pub const FILE: IconData = IconData::new(
    "file",
    24.0,
    "M8 16h8v2H8zm0-4h8v2H8zm6-10H6c-1.1 0-2 .9-2 2v16c0 1.1.89 2 1.99 2H18c1.1 0 2-.9 2-2V8l-6-6zm4 18H6V4h7v5h5v11z",
);

pub const FOLDER_OPEN: IconData = IconData::new(
    "folder-open",
    24.0,
    "M20 6h-8l-2-2H4c-1.1 0-1.99.9-1.99 2L2 18c0 1.1.9 2 2 2h16c1.1 0 2-.9 2-2V8c0-1.1-.9-2-2-2zm0 12H4V8h16v10z",
);

pub const LINK: IconData = IconData::new(
    "link",
    24.0,
    "M3.9 12c0-1.71 1.39-3.1 3.1-3.1h4V7H7c-2.76 0-5 2.24-5 5s2.24 5 5 5h4v-1.9H7c-1.71 0-3.1-1.39-3.1-3.1zM8 13h8v-2H8v2zm9-6h-4v1.9h4c1.71 0 3.1 1.39 3.1 3.1s-1.39 3.1-3.1 3.1h-4V17h4c2.76 0 5-2.24 5-5s-2.24-5-5-5z",
);

pub const LOGIN: IconData = IconData::new(
    "login",
    24.0,
    "M11,7L9.6,8.4l2.6,2.6H2v2h10.2l-2.6,2.6L11,17l5-5L11,7z M20,19h-8v2h8c1.1,0,2-0.9,2-2V5c0-1.1-0.9-2-2-2h-8v2h8V19z",
);

pub const MOVIE: IconData = IconData::new(
    "movie",
    24.0,
    "M4,6.47L5.76,10H20v8H4V6.47M22,4h-4l2,4h-3l-2,-4h-2l2,4h-3l-2,-4H8l2,4H7L5,4H4C2.9,4 2.01,4.9 2.01,6L2,18c0,1.1 0.9,2 2,2h16c1.1,0 2,-0.9 2,-2V4z",
);

pub const OPEN_IN_NEW: IconData = IconData::new(
    "open-in-new",
    24.0,
    "M19 19H5V5h7V3H5c-1.11 0-2 .9-2 2v14c0 1.1.89 2 2 2h14c1.1 0 2-.9 2-2v-7h-2v7zM14 3v2h3.59l-9.83 9.83 1.41 1.41L19 6.41V10h2V3h-7z",
);

pub const REFRESH: IconData = IconData::new(
    "refresh",
    24.0,
    "M17.65 6.35C16.2 4.9 14.21 4 12 4c-4.42 0-7.99 3.58-7.99 8s3.57 8 7.99 8c3.73 0 6.84-2.55 7.73-6h-2.08c-.82 2.33-3.04 4-5.65 4-3.31 0-6-2.69-6-6s2.69-6 6-6c1.66 0 3.14.69 4.22 1.78L13 11h7V4l-2.35 2.35z",
);

pub const SETTINGS: IconData = IconData::new(
    "settings",
    24.0,
    "M19.14,12.94c0.04-0.3,0.06-0.61,0.06-0.94c0-0.32-0.02-0.64-0.07-0.94l2.03-1.58c0.18-0.14,0.23-0.41,0.12-0.61 l-1.92-3.32c-0.12-0.22-0.37-0.29-0.59-0.22l-2.39,0.96c-0.5-0.38-1.03-0.7-1.62-0.94L14.4,2.81c-0.04-0.24-0.24-0.41-0.48-0.41 h-3.84c-0.24,0-0.43,0.17-0.47,0.41L9.25,5.35C8.66,5.59,8.12,5.92,7.63,6.29L5.24,5.33c-0.22-0.08-0.47,0-0.59,0.22L2.74,8.87 C2.62,9.08,2.66,9.34,2.86,9.48l2.03,1.58C4.84,11.36,4.8,11.69,4.8,12s0.02,0.64,0.07,0.94l-2.03,1.58 c-0.18,0.14-0.23,0.41-0.12,0.61l1.92,3.32c0.12,0.22,0.37,0.29,0.59,0.22l2.39-0.96c0.5,0.38,1.03,0.7,1.62,0.94l0.36,2.54 c0.05,0.24,0.24,0.41,0.48,0.41h3.84c0.24,0,0.44-0.17,0.47-0.41l0.36-2.54c0.59-0.24,1.13-0.56,1.62-0.94l2.39,0.96 c0.22,0.08,0.47,0,0.59-0.22l1.92-3.32c0.12-0.22,0.07-0.47-0.12-0.61L19.14,12.94z M12,15.6c-1.98,0-3.6-1.62-3.6-3.6 s1.62-3.6,3.6-3.6s3.6,1.62,3.6,3.6S13.98,15.6,12,15.6z",
);

pub const SHIELD: IconData = IconData::new(
    "shield",
    24.0,
    "M12 1L3 5v6c0 5.55 3.84 10.74 9 12 5.16-1.26 9-6.45 9-12V5l-9-4z",
);

pub const TUNE: IconData = IconData::new(
    "tune",
    24.0,
    "M3 17v2h6v-2H3zM3 5v2h10V5H3zm10 16v-2h8v-2h-8v-2h-2v6h2zM7 9v2H3v2h4v2h2V9H7zm14 4v-2H11v2h10zm-6-4h2V7h4V5h-4V3h-2v6z",
);

// Additional compact interface symbols, drawn in the same 24 px coordinate space.
pub const KEY: IconData = IconData::new(
    "key",
    24.0,
    "M8 3a5 5 0 1 0 0 10c.5 0 .9-.1 1.4-.2L12 15.4V18h2.5l1.5 1.5V22h5v-5l-7.5-7.5A5 5 0 0 0 8 3zm0 2a3 3 0 0 1 2.8 4.1l-.2.5 8.4 8.2V20h-1v-1.3L15.3 16H14v-1.4l-3.9-3.9-.6.3A3 3 0 1 1 8 5z",
);
pub const PEOPLE: IconData = IconData::new(
    "people",
    24.0,
    "M9 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8zm0 2a2 2 0 1 1 0 4 2 2 0 0 1 0-4zm7-2v2a2 2 0 0 1 0 4v2a4 4 0 0 0 0-8zM9 14c-4.1 0-7 1.8-7 4v2h14v-2c0-2.2-2.9-4-7-4zm0 2c2.8 0 5 1.1 5 2H4c0-.9 2.2-2 5-2zm7-2v2c2.2.2 4 .9 4 2h-2v2h4v-2c0-2-2.4-3.6-6-4z",
);
pub const SCREEN: IconData = IconData::new(
    "screen",
    24.0,
    "M3 4h18c1 0 2 1 2 2v10c0 1-1 2-2 2h-6v2h3v2H6v-2h3v-2H3c-1 0-2-1-2-2V6c0-1 1-2 2-2zm0 2v10h18V6H3zm8 12v2h2v-2h-2z",
);
pub const BOOKMARK: IconData = IconData::new(
    "bookmark",
    24.0,
    "M6 3h12a1 1 0 0 1 1 1v18l-7-5-7 5V4a1 1 0 0 1 1-1zm1 2v13.1l5-3.6 5 3.6V5H7z",
);

pub const DOWNLOAD_DONE: IconData = IconData::new(
    "download-done",
    24.0,
    "M5 18h14v2H5v-2zm4.6-2.7L5 10.7l2-1.9 2.6 2.6L17 4l2 2-9.4 9.3z",
);

pub const VISIBILITY: IconData = IconData::new(
    "visibility",
    24.0,
    "M12 4.5C7 4.5 2.73 7.61 1 12c1.73 4.39 6 7.5 11 7.5s9.27-3.11 11-7.5c-1.73-4.39-6-7.5-11-7.5zM12 17c-2.76 0-5-2.24-5-5s2.24-5 5-5 5 2.24 5 5-2.24 5-5 5zm0-8c-1.66 0-3 1.34-3 3s1.34 3 3 3 3-1.34 3-3-1.34-3-3-3z",
);

pub const INFO: IconData = IconData::new(
    "info",
    24.0,
    "M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm1 15h-2v-6h2v6zm0-8h-2V7h2v2z",
);

pub const DONE_ALL: IconData = IconData::new(
    "done-all",
    24.0,
    "M18 7l-1.41-1.41-6.34 6.34 1.41 1.41L18 7zm4.24-1.41L11.66 16.17 7.48 12l-1.41 1.41L11.66 19l12-12-1.42-1.41zM.41 13.41L6 19l1.41-1.41L1.83 12 .41 13.41z",
);
pub const ICON_SUBTITLES: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="14" rx="2.5"/><path d="M7 11.5h3.5M13 11.5h4M7 15h6M15.5 15h1.5"/></svg>"##;
pub const ICON_AUDIO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M9 17.5V6.2l10.5-2v11.3"/><circle cx="6.6" cy="17.5" r="2.4"/><circle cx="17.1" cy="15.5" r="2.4"/></svg>"##;
pub const ICON_CHAPTERS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M9.5 6.5H20M9.5 12H20M9.5 17.5H20"/><circle cx="5" cy="6.5" r="1.3" fill="currentColor" stroke="none"/><circle cx="5" cy="12" r="1.3" fill="currentColor" stroke="none"/><circle cx="5" cy="17.5" r="1.3" fill="currentColor" stroke="none"/></svg>"##;
pub const ICON_SPEED: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M4.6 17.5a8.2 8.2 0 1 1 14.8 0"/><path d="M12 14l3.6-4.6"/><circle cx="12" cy="14" r="1.4" fill="currentColor" stroke="none"/></svg>"##;
pub const ICON_QUALITY: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5.5" width="18" height="13" rx="2.5"/><path d="M7.5 9.5v5M7.5 12h3.5M11 9.5v5M14 9.5v5h1.6a2.5 2.5 0 0 0 0-5Z"/></svg>"##;
pub const ICON_CHEVRON_RIGHT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M9 5l7 7-7 7"/></svg>"##;
pub const ICON_MOVE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v18M3 12h18"/><path d="M9 6l3-3 3 3M9 18l3 3 3-3M6 9l-3 3 3 3M18 9l3 3-3 3"/></svg>"##;

pub const PLAY: IconData = IconData::new("play", 24.0, "M8 5v14l11-7z");

pub const REPLAY: IconData = IconData::new(
    "replay",
    24.0,
    "M12 5V1L7 6l5 5V7c3.31 0 6 2.69 6 6s-2.69 6-6 6-6-2.69-6-6H4c0 4.42 3.58 8 8 8s8-3.58 8-8-3.58-8-8-8z",
);

pub const CLOSE: IconData = IconData::new(
    "close",
    24.0,
    "M19 6.41L17.59 5 12 10.59 6.41 5 5 6.41 10.59 12 5 17.59 6.41 19 12 13.41 17.59 19 19 17.59 13.41 12z",
);

pub const HISTORY: IconData = IconData::new(
    "history",
    24.0,
    "M13 3c-4.97 0-9 4.03-9 9H1l3.89 3.89.07.14L9 12H6c0-3.87 3.13-7 7-7s7 3.13 7 7-3.13 7-7 7c-1.93 0-3.68-.79-4.94-2.06l-1.42 1.42C8.27 19.99 10.51 21 13 21c4.97 0 9-4.03 9-9s-4.03-9-9-9zm-1 5v5l4.28 2.54.72-1.21-3.5-2.08V8H12z",
);

/// Stacked frames: the episodes of what is playing.
pub const ICON_EPISODES: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="10" width="14" height="10" rx="1.5"/><path d="M6.5 6.8H19a1.5 1.5 0 0 1 1.5 1.5V16"/><path d="M10 3.6h11"/></svg>"##;
