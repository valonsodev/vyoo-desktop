//! Styles for the account menu, settings, profile and admin pages.
//!
//! Only colors from the theme (`--vyoo-*`) are used, so `theme.toml` restyles these pages too.

use zgui::css;

pub const SHEET: &str = css!(
    "
    /* ---- header account menu -------------------------------------------------------- */

    .header-account { flex: none; align-items: center; gap: 6px; }
    .header-account .header-admin, .header-account .nav-user {
        height: 36px;
        align-items: center;
        color: var(--vyoo-text-secondary);
    }
    .header-account .header-admin-active {
        background-color: var(--vyoo-accent-tint);
        color: var(--vyoo-accent);
    }
    .header-account .nav-user { gap: 8px; padding: 0 9px 0 4px; }
    .nav-user__name {
        max-width: 136px;
        color: var(--vyoo-text);
        font-size: 13px;
        line-height: 18px;
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
    }
    .nav-user__chevron { color: var(--vyoo-text-muted); }
    .account-menu { min-width: 176px; }

    /* ---- shared parts ---------------------------------------------------------------- */

    .avatar {
        position: relative;
        width: 28px;
        height: 28px;
        flex: none;
        border-radius: 999px;
        overflow: hidden;
        display: flex;
        align-items: center;
        justify-content: center;
        background-color: var(--vyoo-accent-tint);
    }
    .avatar--lg { width: 64px; height: 64px; }
    .avatar__initial { font-size: 13px; font-weight: 700; color: var(--vyoo-accent); }
    .avatar--lg .avatar__initial { font-size: 28px; }
    .avatar__img { position: absolute; left: 0; top: 0; width: 100%; height: 100%; object-fit: cover; }

    .page { padding: 22px 28px 48px 28px; gap: 28px; max-width: 1100px; width: 100%; align-self: center; }
    .page--wide { max-width: 1400px; }
    .page__title { font-size: 30px; font-weight: 800; letter-spacing: -0.5px; color: var(--vyoo-text); }
    .page__subtitle { font-size: 14px; color: var(--vyoo-text-muted); }
    .muted { font-size: 13px; color: var(--vyoo-text-muted); }
    .error-text {
        font-size: 13px;
        color: var(--vyoo-error);
        padding: 8px 10px;
        border-radius: 3px;
        background-color: var(--vyoo-error-background);
    }
    .btn--danger { color: var(--vyoo-error); }
    .btn--danger:hover { background-color: var(--vyoo-error-background); }
    .btn--small { height: 30px; padding: 0 12px; font-size: 13px; }
    .btn-disabled { opacity: 0.45; cursor: default; }
    .field-input { background-color: var(--vyoo-input-background); }

    .gate { align-items: center; justify-content: center; gap: 14px; padding: 80px 20px; }
    .gate__text { font-size: 15px; color: var(--vyoo-text-secondary); }

    .modal-layer {
        position: absolute;
        left: 0;
        top: 0;
        right: 0;
        bottom: 0;
        z-index: 60;
        display: flex;
        align-items: center;
        justify-content: center;
        background-color: var(--vyoo-shadow);
    }
    .modal {
        width: 460px;
        max-width: calc(100% - 24px);
        max-height: 85%;
        overflow: auto;
        padding: 22px;
        gap: 14px;
        border-radius: 3px;
        border: 1px solid var(--vyoo-border);
        background-color: var(--vyoo-surface);
        box-shadow: 0 30px 80px var(--vyoo-shadow);
    }
    .modal--wide { width: 620px; }
    .modal__title { font-size: 18px; font-weight: 700; color: var(--vyoo-text); }
    .modal__actions { gap: 8px; justify-content: flex-end; flex-wrap: wrap; }

    /* ---- settings: a rail of sections beside one scrolling page --------------------- */

    .settings-layout { flex: 1 1 0; min-height: 0; width: 100%; align-items: stretch; }
    .settings-rail {
        width: 264px;
        flex: none;
        padding: 24px 24px 24px 40px;
        gap: 20px;
        border-right: 1px solid var(--vyoo-border-subtle);
    }
    .settings-rail__title { margin-top: 4px; }
    .settings-rail__links { gap: 24px; }
    /* One group per tab. The bar marks the group whose sections the page shows. */
    .rail-group { gap: 0; padding-left: 12px; border-left: 2px solid var(--vyoo-border-subtle); }
    .rail-group-current { border-left-color: var(--vyoo-accent); }
    .rail-group__label {
        padding-bottom: 4px;
        font-size: 12px;
        font-weight: 600;
        letter-spacing: 0.6px;
        color: var(--vyoo-text-muted);
    }
    .rail-group-current .rail-group__label { color: var(--vyoo-text); }
    .rail-link {
        padding: 7px 0;
        color: var(--vyoo-text-secondary);
        font-size: 15px;
        cursor: pointer;
        outline: none;
    }
    .rail-link:hover { color: var(--vyoo-text); }
    .rail-link:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }
    .settings-scroll { flex: 1 1 0; min-width: 0; }
    .settings-sections { padding: 32px 48px 96px 48px; gap: 64px; width: 100%; }
    .settings-section { gap: 24px; max-width: 820px; width: 100%; }
    .settings-section--wide { max-width: 1280px; }
    .settings-section__head { flex-direction: column; align-items: flex-start; gap: 4px; padding-bottom: 12px; border-bottom: 1px solid var(--vyoo-border); }
    .settings-section__title {
        font-family: var(--type-display);
        font-size: 30px;
        line-height: 34px;
        font-weight: 600;
        color: var(--vyoo-text);
    }
    .settings-section__detail { font-size: 14px; color: var(--vyoo-text-muted); }
    .settings-section .page { padding: 0; max-width: none; align-self: stretch; }
    .settings-section .prefs + .prefs { margin-top: 8px; }
    .prefs { min-width: 0; gap: 12px; }
    .prefs__title { font-size: 15px; line-height: 20px; font-weight: 600; color: var(--vyoo-text-secondary); }
    .prefs__card {
        border-radius: 0;
        border: 1px solid var(--vyoo-border);
        background-color: var(--vyoo-surface);
    }
    .prefs__note { padding: 12px 14px; font-size: 12px; line-height: 17px; color: var(--vyoo-text-muted); }
    .prefs__card > .error-text { margin: 10px 14px; }
    .prefs__extra { align-items: center; gap: 8px; flex-wrap: wrap; }
    .pref {
        align-items: center;
        gap: 13px;
        min-height: 60px;
        padding: 10px 14px;
        border-bottom: 1px solid var(--vyoo-border-subtle);
    }
    .pref:last-child { border-bottom: none; }
    .pref__text { flex: 1; min-width: 0; gap: 2px; }
    .pref__label { font-size: 14px; line-height: 20px; font-weight: 600; color: var(--vyoo-text); }
    .pref__detail { font-size: 12px; line-height: 17px; color: var(--vyoo-text-muted); overflow-wrap: anywhere; }
    .pref__controls { min-width: 0; gap: 8px; align-items: center; flex-wrap: wrap; justify-content: flex-end; }
    .pref__controls .pref-picker, .profile-filter .pref-picker { min-width: 146px; background-color: var(--vyoo-input-background); }
    .pref-picker__menu { max-width: 320px; }
    .pref-saving { opacity: 0.6; }
    .shortcut {
        align-items: center;
        gap: 16px;
        min-height: 44px;
        padding: 8px 14px;
        border-bottom: 1px solid var(--vyoo-border-subtle);
    }
    .shortcut:last-child { border-bottom: none; }
    .shortcut__keys {
        width: 220px;
        flex: none;
        font-family: var(--type-display);
        font-size: 16px;
        font-weight: 600;
        color: var(--vyoo-text);
    }
    .shortcut__what { flex: 1; min-width: 0; font-size: 14px; color: var(--vyoo-text-secondary); }
    .shortcut__bindings { align-items: center; justify-content: flex-end; gap: 6px; flex-wrap: wrap; }
    .keycap {
        align-items: center;
        height: 28px;
        border-radius: 3px;
        border: 1px solid var(--vyoo-border);
        background-color: var(--vyoo-surface-raised);
    }
    .keycap-recording {
        border-color: var(--vyoo-accent);
        background-color: var(--vyoo-accent-tint);
    }
    .keycap__key {
        display: flex;
        align-items: center;
        height: 100%;
        padding: 0 9px;
        font-family: var(--type-display);
        font-size: 14px;
        font-weight: 600;
        color: var(--vyoo-text);
        cursor: pointer;
        outline: none;
    }
    .keycap__key:hover { color: var(--vyoo-accent-hover); }
    .keycap__key:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); border-radius: 3px; }
    .keycap-recording .keycap__key { color: var(--vyoo-accent-hover); }
    .keycap__del {
        display: flex;
        align-items: center;
        justify-content: center;
        width: 22px;
        height: 100%;
        border-left: 1px solid var(--vyoo-border-subtle);
        font-size: 14px;
        color: var(--vyoo-text-muted);
        cursor: pointer;
        outline: none;
    }
    .keycap__del:hover { color: var(--vyoo-text); background-color: var(--vyoo-surface-hover); }
    .keycap__del:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); border-radius: 2px; }
    .keycap-add {
        display: flex;
        align-items: center;
        justify-content: center;
        min-width: 28px;
        height: 28px;
        padding: 0 8px;
        border-radius: 3px;
        border: 1px dashed var(--vyoo-border);
        background-color: transparent;
        font-size: 13px;
        font-weight: 600;
        color: var(--vyoo-text-muted);
        cursor: pointer;
        outline: none;
    }
    .keycap-add:hover { border-color: var(--vyoo-text-secondary); color: var(--vyoo-text); }
    .keycap-add:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }
    .keycap-add.keycap-recording {
        border-style: solid;
        border-color: var(--vyoo-accent);
        background-color: var(--vyoo-accent-tint);
        color: var(--vyoo-accent-hover);
    }
    .shortcut__reset {
        padding: 4px 8px;
        border-radius: 3px;
        font-size: 12px;
        font-weight: 600;
        color: var(--vyoo-text-muted);
        cursor: pointer;
        outline: none;
    }
    .shortcut__reset:hover { color: var(--vyoo-text); background-color: var(--vyoo-surface-raised); }
    .shortcut__reset:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }
    .shortcut__foot { align-items: center; gap: 12px; padding-right: 14px; }
    .shortcut__notice { padding: 8px 14px; font-size: 12px; line-height: 17px; color: var(--vyoo-accent-hover); }
    .shortcut__group { gap: 12px; }
    .code-input { font-size: 18px; letter-spacing: 3px; }

    /* ---- profile --------------------------------------------------------------------- */

    .profile-head {
        align-items: center;
        gap: 18px;
        padding: 18px;
        border-radius: 3px;
        background-color: var(--vyoo-surface);
    }
    .profile-head__name { font-size: 28px; font-weight: 800; color: var(--vyoo-text); }
    /* A profile opens like a person's page, the avatar large on the artwork of what they watched last. */
    .profile-avatar .avatar.avatar--lg { width: 132px; height: 132px; box-shadow: 0 0 0 1px var(--vyoo-media-border); }
    .profile-avatar .avatar--lg .avatar__initial { font-size: 56px; }
    /* On the hero's left edge, as the grid under a person's page is. */
    .profile-body.profile-body { max-width: none; align-self: stretch; padding: 24px 40px 56px 40px; }

    /* ---- admin ----------------------------------------------------------------------- */

    .toolbar { align-items: center; gap: 12px; flex-wrap: wrap; }
    .toolbar__search { position: relative; align-items: center; flex: 0 1 320px; min-width: 148px; }
    .toolbar__search .field-input { flex: 1; padding-left: 34px; min-width: 0; }
    .toolbar__search .toolbar__search-icon {
        position: absolute; left: 10px; top: 50%; transform: translateY(-50%);
        color: var(--vyoo-text-muted); pointer-events: none;
    }

    /* Unmatched files under the folder they are in, the file named by what the folder does not say. */
    .folders { gap: 28px; }
    .folder { gap: 10px; }
    .folder__head { align-items: flex-end; gap: 12px; padding: 0 2px; }
    .folder__name { font-size: 15px; line-height: 20px; font-weight: 600; color: var(--vyoo-text); overflow-wrap: anywhere; }
    .folder__path { font-size: 12px; line-height: 16px; color: var(--vyoo-text-muted); }
    .table { border-radius: 3px; border: 1px solid var(--vyoo-border-subtle); background-color: var(--vyoo-surface); }
    .table__head {
        align-items: center;
        gap: 14px;
        padding: 10px 16px;
        border-bottom: 1px solid var(--vyoo-border);
    }
    .table__heading { font-size: 12px; font-weight: 600; line-height: 17px; color: var(--vyoo-text-muted); }
    .table__row {
        display: flex;
        flex-direction: row;
        align-items: center;
        gap: 14px;
        padding: 10px 16px;
        border-bottom: 1px solid var(--vyoo-border-subtle);
        outline: none;
    }
    .table__row:last-child { border-bottom: none; }
    .table__row-link { cursor: pointer; }
    .table__row-link.row-meta { display: flex; flex-direction: row; flex-wrap: nowrap; border-radius: 2px; }
    .table__row-link:hover { background-color: var(--vyoo-surface-raised); }
    .table__row-link:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }
    .col-main { flex: 1; min-width: 0; gap: 3px; }
    .col-date { width: 112px; flex: none; font-size: 12px; color: var(--vyoo-text-muted); text-align: right; }
    .col-tag { width: 96px; flex: none; text-align: right; align-items: center; justify-content: flex-end; gap: 4px; }
    .table-action-slot { flex: 0 0 32px; }
    .col-actions { gap: 6px; align-items: center; justify-content: flex-end; }
    .row-symbol { color: var(--vyoo-text-muted); }
    .stream__placeholder { background-color: var(--vyoo-surface-raised); color: var(--vyoo-text-muted); align-items: center; justify-content: center; }
    .stream__path { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .row-title { font-size: 14px; font-weight: 600; color: var(--vyoo-text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .row-path { font-size: 13px; line-height: 18px; color: var(--vyoo-text); overflow-wrap: anywhere; }
    .row-meta { gap: 8px; align-items: center; flex-wrap: wrap; }
    .row-detail { font-size: 12px; color: var(--vyoo-text-muted); }

    .tag {
        padding: 2px 8px;
        border-radius: 2px;
        background-color: var(--vyoo-surface-raised);
        color: var(--vyoo-text-secondary);
        font-size: 11px;
        font-weight: 600;
    }
    .tag--accent { background-color: var(--vyoo-accent-tint); color: var(--vyoo-accent); }
    .tag--error { background-color: var(--vyoo-error-background); color: var(--vyoo-error); }
    .tag--success { color: var(--vyoo-success); }

    .perm-chips { gap: 6px; flex-wrap: wrap; }
    .perm-chip {
        padding: 4px 10px;
        border-radius: 999px;
        border: 1px solid var(--vyoo-accent);
        color: var(--vyoo-text);
        cursor: pointer;
        outline: none;
    }
    .perm-chip:hover { background-color: var(--vyoo-accent-tint); }
    .perm-chip:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }
    .perm-chip-on { background-color: var(--vyoo-accent); color: var(--vyoo-accent-text); }
    .perm-chip-on:hover { background-color: var(--vyoo-accent-hover); }
    .perm-chip-static { cursor: default; }
    .perm-chip__label { font-size: 12px; }

    .token-box {
        padding: 10px 12px;
        border-radius: 3px;
        background-color: var(--vyoo-input-background);
        border: 1px solid var(--vyoo-input-border);
        font-size: 13px;
        color: var(--vyoo-text);
        user-select: text;
        cursor: pointer;
    }

    .streams { flex-wrap: wrap; gap: 16px; }
    .stream {
        flex: 1 1 450px;
        min-width: 0;
        max-width: 610px;
        padding: 14px;
        gap: 12px;
        border-radius: 3px;
        background-color: var(--vyoo-surface);
        border: 1px solid var(--vyoo-border-subtle);
    }
    .stream__head { align-items: center; gap: 12px; }
    .stream__preview { width: 96px; height: 54px; flex: none; border-radius: 2px; overflow: hidden; }
    .stream__section { gap: 8px; }
    .stream__label-row { align-items: center; gap: 6px; color: var(--vyoo-text-muted); }
    .stream__label { font-size: 12px; font-weight: 600; line-height: 17px; color: var(--vyoo-text-muted); }
    .stream__sep { height: 1px; background-color: var(--vyoo-border-subtle); }
    .viewer { align-items: center; gap: 8px; }
    .track { gap: 6px; }
    .track__bar {
        position: relative;
        height: 18px;
        border-radius: 2px;
        overflow: hidden;
        background-color: var(--vyoo-progress-track);
    }
    .track__head { position: absolute; top: 0; bottom: 0; background-color: var(--vyoo-success); opacity: 0.6; }
    .track__head-running { background-color: var(--vyoo-accent-hover); opacity: 0.9; }
    .track__viewer {
        position: absolute;
        top: 0;
        bottom: 0;
        width: 2px;
        margin-left: -1px;
        background-color: var(--vyoo-text-on-media);
    }
    .legend { gap: 14px; align-items: center; }
    .legend__item { gap: 5px; align-items: center; }
    .legend__swatch { width: 9px; height: 9px; border-radius: 2px; background-color: var(--vyoo-success); opacity: 0.6; }
    .legend__swatch-running { background-color: var(--vyoo-accent-hover); opacity: 0.9; }

    @media (max-width: 900px) {
        .settings-rail { width: 200px; padding-left: 24px; }
        .settings-sections { padding-left: 24px; padding-right: 24px; }
        .header .search { flex-basis: 220px; }
    }
    @media (max-width: 640px) {
        .nav-user__name { display: none; }
        .users-table .col-date, .users-table .col-sso, .keys-table .col-date { display: none; }
        .pref { flex-wrap: wrap; }
        .pref__text { min-width: 136px; }
        .pref__controls { margin-left: auto; }
    }
    "
);
