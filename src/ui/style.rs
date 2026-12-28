//! The application stylesheet.
//!
//! Type: Barlow for interface text, Barlow Condensed for titles, numbers and section headings.
//! Artwork is square-cut and progress runs along its bottom edge. Spacing uses steps of 4, 8,
//! 12, 16, 24, 32, 48 and 64 px; page content starts 40 px from the window edge.

use zgui::css;

pub const SHEET: &str = css!(
    ":root {
        background-color: var(--vyoo-background);
        color: var(--vyoo-text);
        --zgui-scrollbar-thumb: var(--vyoo-scrollbar-thumb);
        --zgui-scrollbar-track: var(--vyoo-scrollbar-track);
        --zgui-ring: var(--vyoo-focus);
        --zgui-selection: var(--vyoo-selection-background);
        --zgui-selection-text: var(--vyoo-selection-text);
        font-family: var(--type-body);
        font-size: 14px;
        width: 100%;
        height: 100%;
    }

    .app {
        position: relative;
        width: 100%;
        height: 100%;
        background-color: var(--vyoo-background);
    }

    :root:root {
        --zui-color-background: var(--vyoo-background);
        --zui-color-foreground: var(--vyoo-text);
        --zui-color-muted-foreground: var(--vyoo-text-muted);
        --zui-color-border: var(--vyoo-border);
        --zui-color-input: var(--vyoo-input-border);
        --zui-color-ring: var(--vyoo-focus);
        --zui-color-popover: var(--vyoo-surface);
        --zui-color-popover-foreground: var(--vyoo-text);
        --zui-color-scrim: var(--vyoo-shadow);
        --zui-color-secondary: var(--vyoo-surface-raised);
        --zui-color-secondary-foreground: var(--vyoo-text);
        --zui-color-accent: var(--vyoo-surface-hover);
        --zui-color-accent-foreground: var(--vyoo-text);
        --zui-color-primary: var(--vyoo-accent);
        --zui-color-primary-foreground: var(--vyoo-accent-text);
        --zui-color-destructive: var(--vyoo-error);
        --zui-color-destructive-foreground: var(--vyoo-background);
        --zui-color-control-ring-invalid: var(--vyoo-error-ring);
        --zui-shadow-xs: none;
        --zui-shadow-lg: 0 18px 40px var(--vyoo-shadow);
        --zui-type-family-sans: var(--type-body);
        --zui-radius-sm: 2px;
        --zui-radius-base: 3px;
        --zui-radius-md: 3px;
        --zui-radius-lg: 4px;
        --zui-radius-xl: 6px;
    }

    /* ---- shared ---------------------------------------------------------------------- */

    .brand {
        font-family: var(--type-display);
        font-size: 26px;
        font-weight: 700;
        letter-spacing: -0.3px;
        color: var(--vyoo-accent);
    }
    .brand--large { font-size: 52px; letter-spacing: -1px; }

    .page-title {
        font-family: var(--type-display);
        font-size: 40px;
        line-height: 44px;
        font-weight: 600;
        letter-spacing: -0.4px;
        color: var(--vyoo-text);
    }

    .icon { width: 18px; height: 18px; }
    .icon--play { width: 22px; height: 22px; }
    .icon--sm { width: 16px; height: 16px; }
    .icon--xs { width: 14px; height: 14px; }

    .btn {
        height: 36px;
        padding: 0 16px;
        display: flex;
        flex-direction: row;
        align-items: center;
        justify-content: center;
        gap: 8px;
        border-radius: 3px;
        background-color: var(--vyoo-surface-raised);
        color: var(--vyoo-text);
        font-size: 14px;
        font-weight: 600;
        cursor: pointer;
        outline: none;
        transition-property: background-color, color;
        transition-duration: 120ms;
    }
    .btn:hover { background-color: var(--vyoo-surface-hover); }
    .btn:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-background), 0 0 0 4px var(--vyoo-focus); }
    .btn--primary { background-color: var(--vyoo-accent); color: var(--vyoo-accent-text); }
    .btn--primary:hover { background-color: var(--vyoo-accent-hover); }
    .btn--ghost {
        background-color: var(--vyoo-badge-background);
        color: var(--vyoo-text-on-media);
        border: 1px solid var(--vyoo-media-border);
    }
    .btn--ghost:hover { background-color: var(--vyoo-surface-hover); }
    .btn--large { height: 44px; padding: 0 22px; font-size: 15px; }
    .btn--wide { width: 100%; }
    .btn-busy { opacity: 0.6; }

    .link-btn {
        align-self: center;
        padding: 4px 8px;
        color: var(--vyoo-text-muted);
        font-size: 13px;
        cursor: pointer;
        outline: none;
    }
    .link-btn:hover { color: var(--vyoo-text); }
    .link-btn:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); border-radius: 3px; }

    .icon-btn {
        width: 36px;
        height: 36px;
        flex: none;
        display: flex;
        align-items: center;
        justify-content: center;
        border-radius: 3px;
        color: var(--vyoo-text-secondary);
        cursor: pointer;
        outline: none;
        transition-property: background-color, color;
        transition-duration: 100ms;
    }
    .icon-btn:hover { background-color: var(--vyoo-hover-overlay); color: var(--vyoo-text); }
    .icon-btn:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }

    .spinner {
        width: 34px;
        height: 34px;
        border-radius: 999px;
        border: 3px solid var(--vyoo-spinner-track);
        border-top-color: var(--vyoo-accent);
        animation: spin 800ms linear infinite;
    }
    @keyframes spin { from { transform: rotate(0deg); } to { transform: rotate(360deg); } }

    .empty {
        width: 100%;
        padding: 48px 0;
        align-items: center;
        justify-content: center;
        gap: 10px;
    }
    .empty--tall { padding: 160px 0; }
    .empty__title { font-family: var(--type-display); font-size: 24px; font-weight: 600; }
    .empty__detail { font-size: 14px; color: var(--vyoo-text-muted); max-width: 520px; text-align: center; }
    .empty__actions { gap: 10px; padding-top: 10px; }
    .empty__actions:empty { display: none; }
    .btn.empty-lead { background-color: var(--vyoo-accent); color: var(--vyoo-accent-text); }
    .btn.empty-lead:hover { background-color: var(--vyoo-accent-hover); }

    /* ---- login ----------------------------------------------------------------------- */

    .login {
        width: 100%;
        height: 100%;
        display: flex;
        align-items: center;
        justify-content: center;
        background-color: var(--vyoo-background);
    }
    .login__card {
        width: 380px;
        padding: 36px 32px 28px 32px;
        gap: 16px;
        border-radius: 16px;
        background-color: var(--vyoo-surface);
        border: 1px solid var(--vyoo-border);
        box-shadow: 0 30px 80px var(--vyoo-shadow);
    }
    .login__subtitle { font-size: 14px; color: var(--vyoo-text-muted); margin-top: -8px; margin-bottom: 8px; }
    .login__field { gap: 6px; }
    .login__step { gap: 16px; }
    .login__password { gap: 14px; }
    .login__server {
        align-items: center;
        gap: 8px;
        padding: 8px 4px 8px 12px;
        border-radius: 10px;
        background-color: var(--vyoo-surface-raised);
    }
    .login__server-name {
        flex: 1;
        font-size: 13px;
        color: var(--vyoo-text-secondary);
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
    }
    .device__start, .device__waiting { gap: 10px; }
    .device__note, .device__hint { font-size: 12px; line-height: 1.5; color: var(--vyoo-text-muted); }
    .device__code {
        align-self: center;
        padding: 10px 18px;
        font-size: 34px;
        font-weight: 800;
        letter-spacing: 6px;
        color: var(--vyoo-accent);
        border-radius: 3px;
        background-color: var(--vyoo-surface-raised);
        cursor: pointer;
        user-select: text;
        white-space: pre;
    }
    .device__actions { justify-content: center; }
    .device__status { gap: 10px; align-items: center; justify-content: center; font-size: 13px; color: var(--vyoo-text-muted); }
    .spinner--small { width: 16px; height: 16px; border-width: 2px; }
    .divider { align-items: center; gap: 10px; }
    .divider__line { flex: 1; height: 1px; background-color: var(--vyoo-border); }
    .divider__text { font-size: 12px; color: var(--vyoo-text-muted); }
    .login__error {
        font-size: 13px;
        color: var(--vyoo-error);
        padding: 8px 10px;
        border-radius: 3px;
        background-color: var(--vyoo-error-background);
    }

    /* ---- header ---------------------------------------------------------------------- */

    .screen { width: 100%; height: 100%; }

    .header {
        flex: none;
        height: 56px;
        padding: 0 32px 0 40px;
        gap: 32px;
        align-items: stretch;
        background-color: var(--vyoo-background);
        border-bottom: 1px solid var(--vyoo-border-subtle);
        position: relative;
        z-index: 20;
    }
    .header .brand { align-self: center; }
    .nav-tabs { align-items: stretch; gap: 8px; }
    .nav-tab {
        position: relative;
        display: flex;
        align-items: center;
        padding: 0 10px;
        color: var(--vyoo-text-muted);
        font-size: 15px;
        font-weight: 600;
        cursor: pointer;
        outline: none;
        transition-property: color;
        transition-duration: 120ms;
    }
    .nav-tab:hover { color: var(--vyoo-text); }
    .nav-tab:focus-visible { box-shadow: inset 0 0 0 2px var(--vyoo-focus); }
    .nav-tab-active { color: var(--vyoo-text); }
    .nav-tab__bar {
        position: absolute;
        left: 10px;
        right: 10px;
        bottom: -1px;
        height: 2px;
        background-color: var(--vyoo-accent);
        opacity: 0;
    }
    .nav-tab-active .nav-tab__bar { opacity: 1; }
    .header .header-account { align-self: center; }

    .search {
        position: relative;
        flex: 0 1 340px;
        min-width: 120px;
        align-self: center;
        align-items: center;
    }
    .search__icon {
        position: absolute;
        left: 12px;
        top: 50%;
        transform: translateY(-50%);
        color: var(--vyoo-text-muted);
        pointer-events: none;
    }
    .search .search__input {
        flex: 1;
        height: 36px;
        padding-left: 38px;
        border-radius: 3px;
    }
    .search .search__input,
    .login .zui-input, .login .zui-textarea { background-color: var(--vyoo-input-background); }

    /* What the empty search offers, over the page. */
    .search-panel {
        position: absolute;
        top: calc(100% + 8px);
        right: 0;
        width: 600px;
        padding: 20px;
        gap: 24px;
        border-radius: 4px;
        border: 1px solid var(--vyoo-border);
        background-color: var(--vyoo-surface);
        box-shadow: 0 18px 40px var(--vyoo-shadow);
    }
    .search-panel__section { gap: 12px; }
    .search-panel__head { align-items: center; }
    .search-panel__title { font-family: var(--type-display); font-size: 20px; line-height: 24px; font-weight: 600; color: var(--vyoo-text); }
    .search-panel__hint { font-size: 14px; color: var(--vyoo-text-muted); }
    .search-panel__wait { justify-content: center; padding: 24px 0; }
    .genre-grid { display: grid; grid-template-columns: repeat(3, 1fr); gap: 12px; }
    .genre-tile {
        position: relative;
        height: 84px;
        overflow: hidden;
        background-color: var(--vyoo-surface-raised);
        cursor: pointer;
        outline: none;
        transition-property: box-shadow;
        transition-duration: 120ms;
    }
    .genre-tile:hover { box-shadow: 0 0 0 2px var(--vyoo-text-secondary); }
    .genre-tile:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-surface), 0 0 0 4px var(--vyoo-focus); }
    .genre-tile__img { position: absolute; left: 0; top: 0; width: 100%; height: 100%; object-fit: cover; }
    .genre-tile__shade {
        position: absolute;
        left: 0;
        top: 0;
        width: 100%;
        height: 100%;
        background-image: linear-gradient(to top, var(--vyoo-badge-background) 0%, var(--vyoo-hero-shade-top) 75%);
    }
    .genre-tile__name {
        position: absolute;
        left: 12px;
        right: 12px;
        bottom: 8px;
        font-family: var(--type-display);
        font-size: 20px;
        line-height: 22px;
        font-weight: 600;
        color: var(--vyoo-text-on-media);
    }

    .back-link {
        display: flex;
        flex-direction: row;
        align-items: center;
        align-self: flex-start;
        gap: 4px;
        height: 32px;
        padding: 0 12px 0 6px;
        margin-left: -6px;
        border-radius: 3px;
        color: var(--vyoo-text-secondary);
        cursor: pointer;
        outline: none;
    }
    .back-link:hover { color: var(--vyoo-text); background-color: var(--vyoo-hover-overlay); }
    .back-link:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }
    .back-link__label { font-size: 14px; font-weight: 600; }
    .back-link--media {
        margin-left: 0;
        color: var(--vyoo-text-on-media);
        background-color: var(--vyoo-badge-background);
    }
    .back-link--media:hover { color: var(--vyoo-text-on-media); background-color: var(--vyoo-surface-hover); }
    /* Back sits in the left margin at the height of the page's first row, as on Settings. The
       page keeps a margin wide enough on both sides that the two never meet. */
    .scroll--with-back { position: relative; }
    .page-bar { position: absolute; left: 40px; top: 24px; }
    .page-bar + .page { padding-top: 24px; max-width: min(1400px, calc(100% - 240px)); }

    .scroll { flex: 1; min-height: 0; width: 100%; overflow: auto; }

    /* ---- rows and cards -------------------------------------------------------------- */

    .shelf { gap: 16px; min-width: 0; }
    .shelf__head { align-items: baseline; gap: 16px; }
    .shelf__title, .section-title {
        font-family: var(--type-display);
        font-size: 26px;
        line-height: 30px;
        font-weight: 600;
        color: var(--vyoo-text);
    }
    .shelf__detail { font-size: 14px; color: var(--vyoo-text-muted); }
    /* A scrolling row clips on both axes, so it keeps 8 px of room around the cards for the
       focus ring and the hover frame, and gives it back with a negative margin. */
    .shelf__row {
        gap: 20px;
        overflow-x: auto;
        padding: 8px 8px 4px 8px;
        margin: -8px -8px 0 -8px;
        /* The arrows and the card cut off at the edge say there is more, so no bar does. */
        --zgui-scrollbar-thumb: var(--vyoo-player-shade-clear);
        --zgui-scrollbar-track: var(--vyoo-player-shade-clear);
    }
    .shelf__arrows { align-self: center; gap: 4px; }
    .shelf__arrow {
        width: 32px;
        height: 32px;
        display: flex;
        align-items: center;
        justify-content: center;
        border-radius: 3px;
        background-color: var(--vyoo-surface-raised);
        color: var(--vyoo-text);
        cursor: pointer;
        outline: none;
        transition-property: background-color, color;
        transition-duration: 120ms;
    }
    .shelf__arrow:hover { background-color: var(--vyoo-surface-hover); }
    .shelf__arrow:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }
    .shelf__arrow-end, .shelf__arrow-end:hover { background-color: transparent; color: var(--vyoo-placeholder-art); cursor: default; }
    .section-head { align-items: center; gap: 12px; }

    .grid-wrap { gap: 24px; }
    .grid {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(168px, 1fr));
        gap: 32px 20px;
    }
    .grid .poster-card { width: auto; }
    .grid-stale { opacity: 0.5; }
    .more { justify-content: center; padding-top: 8px; }

    /* Artwork is square-cut; hover draws a frame around it, focus a frame in the accent. */
    .poster-card {
        width: 168px;
        flex: none;
        gap: 4px;
        display: flex;
        flex-direction: column;
        cursor: pointer;
        outline: none;
    }
    .poster {
        position: relative;
        width: 100%;
        aspect-ratio: 2 / 3;
        overflow: hidden;
        background-color: var(--vyoo-surface-raised);
        margin-bottom: 8px;
        transition-property: box-shadow;
        transition-duration: 120ms;
    }
    .poster-card:hover .poster, .entry-card:hover .thumb { box-shadow: 0 0 0 2px var(--vyoo-text-secondary); }
    .poster-card:focus-visible .poster, .entry-card:focus-visible .thumb {
        box-shadow: 0 0 0 3px var(--vyoo-background), 0 0 0 6px var(--vyoo-focus);
    }
    .poster-card:focus-visible .poster-card__title, .entry-card:focus-visible .entry-card__title,
    .episode:focus-visible .episode__title { color: var(--vyoo-accent-hover); }
    .poster__img { width: 100%; height: 100%; object-fit: cover; }
    .poster__fallback {
        width: 100%;
        height: 100%;
        display: flex;
        align-items: center;
        justify-content: center;
        background-color: var(--vyoo-surface-raised);
    }
    .poster__initial { font-family: var(--type-display); font-size: 64px; font-weight: 700; color: var(--vyoo-placeholder-art); }
    .poster-card__title, .entry-card__title {
        font-size: 15px;
        line-height: 20px;
        font-weight: 600;
        color: var(--vyoo-text);
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
    }

    .card-meta { align-items: center; gap: 10px; min-width: 0; height: 18px; }
    .card-meta__item {
        font-size: 13px;
        line-height: 18px;
        color: var(--vyoo-text-muted);
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
    }
    .card-meta__note { color: var(--vyoo-text-secondary); font-weight: 600; }
    .card-meta__kind { flex: none; }
    .card-meta__grow { flex: 1; min-width: 0; }
    .card-meta__left { flex: none; color: var(--vyoo-text-secondary); }
    .card-meta__number {
        flex: none;
        font-family: var(--type-display);
        font-size: 15px;
        font-weight: 600;
        color: var(--vyoo-text-secondary);
    }
    .card-meta__watched { flex: none; color: var(--vyoo-success); align-items: center; }

    .entry-card {
        width: 320px;
        flex: none;
        gap: 4px;
        display: flex;
        flex-direction: column;
        cursor: pointer;
        outline: none;
    }
    .thumb {
        position: relative;
        width: 100%;
        aspect-ratio: 16 / 9;
        flex: none;
        overflow: hidden;
        background-color: var(--vyoo-surface-raised);
        margin-bottom: 8px;
        transition-property: box-shadow;
        transition-duration: 120ms;
    }
    .thumb__img { width: 100%; height: 100%; object-fit: cover; }
    .thumb__play {
        position: absolute;
        left: 50%;
        top: 50%;
        width: 48px;
        height: 48px;
        margin-left: -24px;
        margin-top: -24px;
        display: flex;
        align-items: center;
        justify-content: center;
        border-radius: 999px;
        background-color: var(--vyoo-thumbnail-play-background);
        color: var(--vyoo-text-on-media);
        opacity: 0;
        transition-property: opacity;
        transition-duration: 140ms;
    }
    .entry-card:hover .thumb__play, .episode:hover .thumb__play,
    .entry-card:focus-visible .thumb__play, .episode:focus-visible .thumb__play { opacity: 1; }

    .collection-card {
        position: relative;
        width: 320px;
        flex: none;
        aspect-ratio: 16 / 9;
        overflow: hidden;
        background-color: var(--vyoo-surface-raised);
        cursor: pointer;
        outline: none;
        transition-property: box-shadow;
        transition-duration: 120ms;
    }
    .collection-card:hover { box-shadow: 0 0 0 2px var(--vyoo-text-secondary); }
    .collection-card:focus-visible { box-shadow: 0 0 0 3px var(--vyoo-background), 0 0 0 6px var(--vyoo-focus); }
    .collection-card__img { position: absolute; left: 0; top: 0; width: 100%; height: 100%; object-fit: cover; }
    .collection-card__shade {
        position: absolute;
        left: 0;
        top: 0;
        width: 100%;
        height: 100%;
        background-image: linear-gradient(to top, var(--vyoo-hero-shade-middle) 0%, var(--vyoo-player-shade-clear) 60%);
    }
    .collection-card__name {
        position: absolute;
        left: 16px;
        right: 16px;
        bottom: 12px;
        font-family: var(--type-display);
        font-size: 26px;
        line-height: 28px;
        font-weight: 600;
        color: var(--vyoo-text-on-media);
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
    }

    /* Watch progress: a band along the artwork's bottom edge, dark where it is not watched. */
    .progress {
        position: absolute;
        left: 0;
        right: 0;
        bottom: 0;
        height: 4px;
        background-color: var(--vyoo-badge-background);
    }
    .progress__fill { height: 100%; background-color: var(--vyoo-accent); }

    .facts { align-items: center; gap: 12px; flex-wrap: wrap; }
    .facts__item { font-size: 15px; line-height: 20px; color: var(--vyoo-text-secondary); }
    .facts__item + .facts__item { padding-left: 12px; border-left: 1px solid var(--vyoo-border-hover); }
    .facts__rating { font-weight: 600; }
    .feature__body .facts__item, .backdrop__body .facts__item { color: var(--vyoo-text-on-media); }
    .feature__body .facts__item + .facts__item, .backdrop__body .facts__item + .facts__item { border-left-color: var(--vyoo-media-border); }
    .facts--small .facts__item { font-size: 13px; line-height: 16px; color: var(--vyoo-text-muted); }
    .facts--small .facts__item + .facts__item { padding-left: 10px; }

    /* A page's exclusive choices, the chosen one underlined on the rule they stand on. */
    .tabs { align-items: stretch; gap: 20px; }
    .tabs__label { align-self: center; font-size: 13px; color: var(--vyoo-text-muted); }
    .tab {
        display: flex;
        flex-direction: row;
        align-items: center;
        gap: 6px;
        padding: 10px 0 9px 0;
        border-bottom: 2px solid transparent;
        margin-bottom: -1px;
        color: var(--vyoo-text-muted);
        font-size: 14px;
        font-weight: 600;
        cursor: pointer;
        outline: none;
        transition-property: color;
        transition-duration: 120ms;
    }
    .tab:hover { color: var(--vyoo-text); }
    .tab:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }
    .tab-active { color: var(--vyoo-text); border-bottom-color: var(--vyoo-accent); }
    .tab__count { font-size: 12px; font-weight: 500; color: var(--vyoo-text-muted); }
    .tabs--seasons { border-bottom: 1px solid var(--vyoo-border); flex-wrap: wrap; }

    /* ---- menus on cards -------------------------------------------------------------- */

    /* The dots show over the artwork's corner under the pointer or with the keyboard. */
    .menu-card { flex: none; min-width: 0; display: flex; flex-direction: column; }
    .menu-spot { position: relative; min-width: 0; display: flex; flex-direction: column; }
    .menu-dots {
        position: absolute;
        top: 8px;
        right: 8px;
        width: 32px;
        height: 32px;
        display: flex;
        align-items: center;
        justify-content: center;
        border-radius: 999px;
        background-color: var(--vyoo-thumbnail-play-background);
        color: var(--vyoo-text-on-media);
        opacity: 0;
        cursor: pointer;
        outline: none;
        transition-property: opacity, background-color;
        transition-duration: 140ms;
    }
    .menu-dots:hover { background-color: var(--vyoo-surface-hover); }
    .menu-dots:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }
    .menu-spot:hover .menu-dots, .menu-spot:focus-within .menu-dots,
    .zui-context-menu__area[data-state=\"open\"] .menu-dots { opacity: 1; }
    .menu-alone .menu-dots {
        position: relative;
        top: 0;
        right: 0;
        width: 44px;
        height: 44px;
        border-radius: 3px;
        border: 1px solid var(--vyoo-media-border);
        background-color: var(--vyoo-badge-background);
        opacity: 1;
    }
    .menu-alone .menu-dots:hover { background-color: var(--vyoo-surface-hover); }
    .card-menu.card-menu { min-width: 236px; max-width: 320px; }
    .card-menu__title { color: var(--vyoo-text-muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .card-menu__check { width: 16px; height: 16px; flex: none; display: flex; align-items: center; justify-content: center; color: var(--vyoo-accent-hover); }

    /* What the app just did, over the bottom of any page. */
    .app-message {
        position: absolute;
        left: 0;
        right: 0;
        bottom: 32px;
        display: flex;
        justify-content: center;
        pointer-events: none;
        z-index: 50;
    }
    .app-message__text {
        max-width: 560px;
        padding: 10px 16px;
        border-radius: 3px;
        border: 1px solid var(--vyoo-border-hover);
        background-color: var(--vyoo-surface-raised);
        box-shadow: 0 10px 30px var(--vyoo-shadow);
        font-size: 14px;
        font-weight: 500;
    }

    /* Which episode, how far it is, and what is left of it. */
    .watch-line { gap: 10px; }
    .watch-line__title { align-items: baseline; gap: 10px; font-family: var(--type-display); font-size: 24px; line-height: 28px; color: var(--vyoo-text-on-media); }
    .watch-line__number { flex: none; font-weight: 700; }
    .watch-line__name { font-weight: 500; }
    .watch-line__progress { align-items: center; gap: 12px; }
    .watch-line__track { width: 280px; height: 4px; background-color: var(--vyoo-progress-track); }
    .watch-line__left { font-size: 14px; font-weight: 600; color: var(--vyoo-text-on-media); }

    /* ---- home ------------------------------------------------------------------------ */

    .home { width: 100%; }
    .feature {
        position: relative;
        width: 100%;
        height: clamp(420px, 62vh, 600px);
        flex: none;
        overflow: hidden;
        background-color: var(--vyoo-surface);
    }
    .feature__img, .backdrop__img {
        position: absolute;
        left: 0;
        top: 0;
        width: 100%;
        height: 100%;
        object-fit: cover;
        object-position: 50% 25%;
    }
    .feature__shade, .backdrop__shade {
        position: absolute;
        left: 0;
        top: 0;
        width: 100%;
        height: 100%;
        background-image: linear-gradient(to right, var(--vyoo-badge-background) 0%, var(--vyoo-hero-shade-middle) 14%, var(--vyoo-hero-shade-top) 52%, var(--vyoo-player-shade-clear) 78%);
    }
    .backdrop__fade, .feature__fade {
        position: absolute;
        left: 0;
        bottom: 0;
        width: 100%;
        height: 50%;
        background-image: linear-gradient(to top, var(--vyoo-background) 0%, var(--vyoo-hero-shade-middle) 24%, var(--vyoo-hero-shade-top) 60%, var(--vyoo-player-shade-clear) 100%);
    }
    .feature__body {
        position: absolute;
        left: 40px;
        bottom: 48px;
        width: 560px;
        gap: 14px;
    }
    .feature__logo, .show__logo {
        width: 420px;
        height: 140px;
        object-fit: contain;
        object-position: 0% 100%;
        margin-bottom: 6px;
    }
    .feature__title, .show__title {
        font-family: var(--type-display);
        font-size: 64px;
        line-height: 64px;
        font-weight: 600;
        letter-spacing: -0.6px;
        color: var(--vyoo-text-on-media);
    }
    .feature__text {
        font-size: 16px;
        line-height: 24px;
        max-height: 72px;
        overflow: hidden;
        color: var(--vyoo-text-on-media);
    }
    .feature__actions, .show__actions { gap: 12px; padding-top: 8px; align-items: flex-start; flex-wrap: wrap; }
    .home__rows { padding: 16px 40px 56px 40px; gap: 48px; }
    .home__foot { justify-content: flex-start; }
    /* On Home the rows run to the window's edges, so a card cut there says there is more. */
    .home .shelf__row { margin: -8px -40px 0 -40px; padding-left: 40px; padding-right: 40px; }

    /* ---- library --------------------------------------------------------------------- */

    .library { padding: 32px 40px 56px 40px; gap: 24px; }
    .library__head { align-items: baseline; gap: 16px; }
    .library__count { font-size: 14px; color: var(--vyoo-text-muted); }
    .filters {
        align-items: stretch;
        gap: 24px;
        flex-wrap: wrap;
        border-bottom: 1px solid var(--vyoo-border);
        margin-bottom: 8px;
    }

    /* The Filters button opens a panel of choices that narrow the grid. */
    .filters__more { align-self: center; }
    .filters-panel.filters-panel { width: 480px; max-width: calc(100% - 48px); padding: 20px; }
    .filters-panel { display: flex; flex-direction: column; gap: 20px; }
    .filters-panel__title { font-family: var(--type-display); font-size: 20px; font-weight: 600; color: var(--vyoo-text); }
    .filters-panel__section { gap: 8px; }
    .filters-panel__label { font-size: 13px; font-weight: 600; color: var(--vyoo-text-secondary); }
    .filters-panel__hint { font-size: 12px; color: var(--vyoo-text-muted); }
    .chips { flex-wrap: wrap; gap: 6px; }
    .chip {
        padding: 5px 12px;
        border-radius: 999px;
        border: 1px solid var(--vyoo-border);
        font-size: 13px;
        line-height: 18px;
        color: var(--vyoo-text-secondary);
        cursor: pointer;
        outline: none;
        transition-property: background-color, border-color, color;
        transition-duration: 120ms;
    }
    .chip:hover { color: var(--vyoo-text); border-color: var(--vyoo-text-secondary); }
    .chip:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }
    .chip-on, .chip-on:hover { color: var(--vyoo-accent-hover); background-color: var(--vyoo-accent-tint); border-color: var(--vyoo-accent); }
    .chip--icon { display: flex; flex-direction: row; align-items: center; gap: 6px; }
    .active-filters { align-items: center; margin-top: -12px; }
    .filters-panel__foot { align-items: center; gap: 8px; padding-top: 4px; }

    /* A person's or a studio's page opens on artwork from their best rated title, shorter than a
       details page's, with the portrait or logo and the name on the grid's left edge. */
    .backdrop.backdrop--entity { height: clamp(340px, 44vh, 440px); }
    .entity-hero { position: absolute; left: 40px; right: 40px; bottom: 32px; align-items: flex-end; gap: 24px; }
    .entity-hero__body { gap: 10px; min-width: 0; padding-bottom: 2px; }
    .entity-hero__name { font-size: 56px; line-height: 58px; letter-spacing: -0.8px; color: var(--vyoo-text-on-media); }
    .entity-hero__facts { align-items: baseline; gap: 20px; flex-wrap: wrap; }
    .entity-hero__fact { font-size: 15px; color: var(--vyoo-text-on-media); opacity: 0.8; }
    .entity-hero__facts .link-row { padding-top: 0; }
    .person__photo.entity-hero__photo {
        width: 132px;
        height: 176px;
        margin-bottom: 0;
        border-radius: 3px;
        box-shadow: 0 0 0 1px var(--vyoo-media-border);
    }
    .entity-body { padding-top: 24px; }
    .studio-logo {
        width: 208px;
        height: 117px;
        flex: none;
        padding: 18px;
        display: flex;
        align-items: center;
        justify-content: center;
        border-radius: 3px;
        /* Studio logos are drawn for light paper, so they keep it in either theme. */
        background-color: #f2f2f2;
    }
    .studio-logo__img { max-width: 100%; max-height: 100%; object-fit: contain; }
    .studio-logo__initial { font-family: var(--type-display); font-size: 48px; font-weight: 700; color: #8a8a8a; }
    .studio-links { gap: 4px; align-items: flex-start; }

    .serie-sections { gap: 48px; }
    .thumb__badge {
        position: absolute;
        left: 8px;
        top: 8px;
        padding: 2px 8px;
        border-radius: 3px;
        font-size: 12px;
        font-weight: 600;
        color: var(--vyoo-text-on-media);
        background-color: var(--vyoo-badge-background);
    }

    /* ---- details --------------------------------------------------------------------- */

    .show { width: 100%; }
    .backdrop {
        position: relative;
        width: 100%;
        height: clamp(440px, 64vh, 640px);
        flex: none;
        overflow: hidden;
        background-color: var(--vyoo-surface);
    }
    .backdrop__top { position: absolute; left: 40px; top: 24px; }
    .backdrop__body {
        position: absolute;
        left: 40px;
        bottom: 32px;
        width: 640px;
        gap: 14px;
    }
    .show__tagline {
        font-family: var(--type-display);
        font-size: 22px;
        line-height: 26px;
        font-weight: 500;
        color: var(--vyoo-text-on-media);
    }
    .watch-status, .detail-actions { gap: 6px; align-items: flex-start; }
    .show__actions .zui-button.zui-button { height: 44px; padding: 0 18px; font-size: 15px; }
    .show__actions .zui-button.zui-button[data-size=\"icon\"] { width: 44px; padding: 0; }

    .show__body { padding: 16px 40px 64px 40px; gap: 64px; align-items: flex-start; }
    .show__main { flex: 1; min-width: 0; gap: 48px; }
    .show__aside {
        width: 300px;
        flex: none;
        gap: 32px;
        padding-left: 32px;
        border-left: 1px solid var(--vyoo-border);
    }
    .overview { gap: 16px; }
    .overview__text { font-size: 17px; line-height: 27px; color: var(--vyoo-text); max-width: 720px; }
    .tags { gap: 6px 16px; flex-wrap: wrap; max-width: 720px; }
    .tag-word { font-size: 13px; color: var(--vyoo-text-muted); }
    .tag-more { font-size: 13px; font-weight: 600; color: var(--vyoo-accent); cursor: pointer; outline: none; border-radius: 2px; }
    .tag-more:hover { color: var(--vyoo-accent-hover); }
    .tag-more:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }

    .fact-list { gap: 16px; }
    .fact { gap: 2px; }
    .fact__label { font-size: 12px; line-height: 16px; font-weight: 600; color: var(--vyoo-text-muted); }
    .fact__value { font-size: 15px; line-height: 21px; color: var(--vyoo-text); white-space: pre-line; overflow-wrap: anywhere; }
    .aside-title {
        font-family: var(--type-display);
        font-size: 22px;
        font-weight: 600;
        color: var(--vyoo-text);
        padding-top: 24px;
        border-top: 1px solid var(--vyoo-border);
    }
    .link-row { gap: 16px; flex-wrap: wrap; padding-top: 2px; }
    .text-link {
        display: flex;
        flex-direction: row;
        align-items: center;
        gap: 4px;
        color: var(--vyoo-accent);
        font-size: 15px;
        font-weight: 600;
        cursor: pointer;
        outline: none;
    }
    .text-link:hover { color: var(--vyoo-accent-hover); }
    .text-link:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }

    .person { width: 128px; flex: none; display: flex; flex-direction: column; gap: 2px; cursor: pointer; outline: none; }
    .person .person__photo { transition-property: box-shadow; transition-duration: 120ms; }
    .person:hover .person__photo { box-shadow: 0 0 0 2px var(--vyoo-text-secondary); }
    .person:focus-visible .person__photo { box-shadow: 0 0 0 3px var(--vyoo-background), 0 0 0 6px var(--vyoo-focus); }
    .person:focus-visible .person__name { color: var(--vyoo-accent-hover); }
    .person__photo {
        position: relative;
        width: 128px;
        height: 170px;
        margin-bottom: 8px;
        overflow: hidden;
        display: flex;
        align-items: center;
        justify-content: center;
        background-color: var(--vyoo-surface-raised);
    }
    .person__initials { font-family: var(--type-display); font-size: 34px; font-weight: 600; color: var(--vyoo-placeholder-art); }
    .person__img { position: absolute; left: 0; top: 0; width: 100%; height: 100%; object-fit: cover; }
    .person__name { font-size: 14px; line-height: 18px; font-weight: 600; color: var(--vyoo-text); }
    .person__role { font-size: 13px; line-height: 17px; color: var(--vyoo-text-muted); }

    .part-of {
        position: relative;
        width: 100%;
        max-width: 720px;
        height: 180px;
        overflow: hidden;
        background-color: var(--vyoo-surface-raised);
        cursor: pointer;
        outline: none;
    }
    .part-of:hover { box-shadow: 0 0 0 2px var(--vyoo-text-secondary); }
    .part-of:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-background), 0 0 0 4px var(--vyoo-focus); }
    .part-of__img { position: absolute; left: 0; top: 0; width: 100%; height: 100%; object-fit: cover; }
    .part-of__shade {
        position: absolute;
        left: 0;
        top: 0;
        width: 100%;
        height: 100%;
        background-image: linear-gradient(to right, var(--vyoo-background) 0%, var(--vyoo-hero-shade-middle) 45%, var(--vyoo-player-shade-clear) 100%);
    }
    .part-of__body { position: absolute; left: 24px; bottom: 20px; width: 60%; gap: 6px; }
    .part-of__name {
        font-family: var(--type-display);
        font-size: 30px;
        line-height: 32px;
        font-weight: 600;
        color: var(--vyoo-text-on-media);
    }
    .part-of__text { font-size: 14px; line-height: 20px; max-height: 40px; overflow: hidden; color: var(--vyoo-text-secondary); }

    .action-notice, .action-error { font-size: 13px; overflow-wrap: anywhere; }
    .action-notice { color: var(--vyoo-text-secondary); }
    /* Feedback under a control floats below it, so showing it moves nothing. */
    .detail-actions, .season-tools, .dl { position: relative; }
    .detail-actions > .action-notice, .season-tools > .action-notice, .dl__error {
        position: absolute;
        top: calc(100% + 8px);
        right: 0;
        width: max-content;
        max-width: 360px;
        padding: 6px 10px;
        background-color: var(--vyoo-surface-raised);
        border: 1px solid var(--vyoo-border);
        z-index: 5;
    }
    .detail-actions > .action-notice { left: 0; right: auto; }
    .detail-dialog.detail-dialog-wide { max-width: min(960px, calc(100% - 48px)); }
    .detail-dialog .detail-file-list { max-height: none; flex: 1 1 auto; min-height: 0; }
    .dl__ring {
        position: absolute;
        left: 0;
        top: 0;
        width: 100%;
        height: 100%;
        color: var(--vyoo-accent);
        pointer-events: none;
    }
    .dl__ring-spin { animation: spin 1100ms linear infinite; }
    .dl-done.dl-done, .tool-on.tool-on { color: var(--vyoo-accent-hover); background-color: var(--vyoo-accent-tint); }
    .dl-failed.dl-failed { color: var(--vyoo-error); }
    /* The season's actions sit at the end of the Episodes heading's line. */
    .shelf--episodes { position: relative; }
    .season-tools { position: absolute; top: -4px; right: 0; justify-content: flex-end; align-items: center; gap: 4px; min-height: 38px; }
    .season-download .dl-inline { position: relative; width: 16px; height: 16px; flex: none; }
    .dl__ring.dl__ring-inline { left: -6px; top: -6px; width: 28px; height: 28px; }
    .action-notice.action-error, .action-error { color: var(--vyoo-error); }
    .editor-search { gap: 8px; align-items: center; }
    .editor-search .zui-input { flex: 1; background-color: var(--vyoo-input-background); }
    .mapping-choice { align-items: center; gap: 8px; min-height: 28px; }
    .detail-file-list { max-height: 360px; overflow: auto; gap: 8px; }
    .detail-file-list .zui-button { max-width: 100%; height: auto; min-height: 36px; white-space: normal; overflow-wrap: anywhere; }
    .file-info-row { gap: 12px; }
    .file-info-label { flex: 0 0 74px; color: var(--vyoo-text-muted); }
    .file-info-value { flex: 1; min-width: 0; overflow-wrap: anywhere; }

    .episodes { gap: 0; }
    .episode-row { border-bottom: 1px solid var(--vyoo-border-subtle); }
    .episode-row .menu-spot { flex-direction: row; align-items: center; gap: 8px; }
    .episode-row .menu-dots { position: relative; top: 0; right: 0; width: 36px; height: 36px; flex: none; background-color: transparent; color: var(--vyoo-text-secondary); opacity: 1; }
    .episode-row .menu-dots:hover { background-color: var(--vyoo-hover-overlay); color: var(--vyoo-text); }
    /* What was watched steps back, so the eye lands on what is next. */
    .episode-watched .thumb__img { opacity: 0.55; }
    .episode-watched .episode__title { color: var(--vyoo-text-secondary); }
    .episode {
        flex: 1;
        min-width: 0;
        display: flex;
        flex-direction: row;
        gap: 20px;
        padding: 16px 12px 16px 0;
        cursor: pointer;
        outline: none;
    }
    .episode:hover .episode__title { color: var(--vyoo-accent-hover); }
    .episode:hover .thumb { box-shadow: 0 0 0 2px var(--vyoo-text-secondary); }
    .episode:focus-visible .thumb { box-shadow: 0 0 0 3px var(--vyoo-background), 0 0 0 6px var(--vyoo-focus); }
    .episode-missing { opacity: 0.45; cursor: default; }
    .thumb--episode { width: 240px; margin-bottom: 0; }
    .episode__number {
        width: 32px;
        flex: none;
        font-family: var(--type-display);
        font-size: 30px;
        line-height: 32px;
        font-weight: 600;
        color: var(--vyoo-text-muted);
    }
    .episode__body { flex: 1; min-width: 0; gap: 6px; padding-top: 4px; }
    .episode__title { font-size: 16px; line-height: 21px; font-weight: 600; color: var(--vyoo-text); }
    .episode__description {
        font-size: 14px;
        line-height: 20px;
        color: var(--vyoo-text-secondary);
        max-height: 60px;
        overflow: hidden;
        max-width: 720px;
    }

    /* ---- player ---------------------------------------------------------------------- */

    .watch-loading {
        position: relative;
        width: 100%;
        height: 100%;
        align-items: center;
        justify-content: center;
        gap: 16px;
        background-color: var(--vyoo-player-background);
    }
    .watch-loading__text { font-size: 14px; color: var(--vyoo-text-muted); }
    .watch-error__title { font-size: 18px; font-weight: 700; }
    .watch-error__detail { font-size: 13px; color: var(--vyoo-text-muted); max-width: 640px; text-align: center; }

    .player {
        position: relative;
        width: 100%;
        height: 100%;
        background-color: var(--vyoo-player-background);
        user-select: none;
    }
    .chrome-hidden { cursor: none; }

    .stage {
        width: 100%;
        height: 100%;
        display: flex;
        align-items: center;
        justify-content: center;
        overflow: hidden;
        background-color: var(--vyoo-player-background);
    }
    .video { width: 100%; max-width: 100%; max-height: 100%; aspect-ratio: 16 / 9; }

    .buffering {
        position: absolute;
        left: 50%;
        top: 50%;
        margin-left: -17px;
        margin-top: -17px;
        pointer-events: none;
    }

    .topbar, .deck {
        transition-property: opacity;
        transition-duration: 260ms;
    }
    .chrome-hidden .topbar, .chrome-hidden .deck { opacity: 0; }

    .topbar {
        position: absolute;
        left: 0;
        top: 0;
        width: 100%;
        padding: 16px 20px 40px 16px;
        gap: 12px;
        align-items: center;
        background-image: linear-gradient(to bottom, var(--vyoo-player-shade-top), var(--vyoo-player-shade-clear));
    }
    .topbar__titles { gap: 2px; min-width: 0; }
    .topbar__show { font-size: 17px; font-weight: 700; color: var(--vyoo-text-on-media); }
    .topbar__episode { font-size: 13px; color: var(--vyoo-text-secondary); }
    .watch-back {
        width: 40px;
        height: 40px;
        flex: none;
        display: flex;
        align-items: center;
        justify-content: center;
        border-radius: 999px;
        color: var(--vyoo-text-on-media);
        cursor: pointer;
        outline: none;
    }
    .watch-back:hover { background-color: var(--vyoo-media-hover-overlay); }
    .watch-back:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }
    .watch-back--floating { position: absolute; left: 16px; top: 16px; }

    .notice {
        position: absolute;
        top: 22px;
        right: 22px;
        padding: 8px 14px;
        border-radius: 3px;
        background-color: var(--vyoo-player-panel);
        pointer-events: none;
    }
    .notice__text { font-size: 13px; font-weight: 500; color: var(--vyoo-text); }

    .skip-btn {
        position: absolute;
        right: 28px;
        bottom: 116px;
        height: 42px;
        padding: 0 18px;
        display: flex;
        flex-direction: row;
        align-items: center;
        gap: 8px;
        border-radius: 3px;
        border: 1px solid var(--vyoo-media-border);
        background-color: var(--vyoo-skip-background);
        color: var(--vyoo-text-on-media);
        cursor: pointer;
        outline: none;
        transition-property: opacity, background-color;
        transition-duration: 200ms;
    }
    .skip-btn:hover { background-color: var(--vyoo-accent-hover); color: var(--vyoo-accent-text); border-color: var(--vyoo-accent); }
    .skip-btn__text { font-size: 14px; font-weight: 600; }

    .up-next {
        position: absolute;
        right: 28px;
        bottom: 116px;
        width: 320px;
        overflow: hidden;
        border-radius: 3px;
        background-color: var(--vyoo-player-panel);
        border: 1px solid var(--vyoo-border);
        box-shadow: 0 20px 50px var(--vyoo-shadow);
    }
    .up-next__img { width: 100%; aspect-ratio: 16 / 9; object-fit: cover; }
    .up-next__body { padding: 16px; gap: 4px; }
    .up-next__kicker { font-size: 13px; line-height: 18px; font-weight: 600; color: var(--vyoo-accent-hover); }
    .up-next__title { font-size: 16px; line-height: 21px; font-weight: 600; color: var(--vyoo-text-on-media); }
    .up-next__actions { gap: 8px; padding-top: 12px; }

    /* The Episodes panel's rows. */
    .panel-episode { display: flex; flex-direction: row; align-items: center; gap: 14px; padding: 8px; flex: none; border-radius: 3px; cursor: pointer; outline: none; }
    .panel-episode:hover { background-color: var(--vyoo-surface-raised); }
    .panel-episode:focus-visible { box-shadow: inset 0 0 0 2px var(--vyoo-focus); }
    .panel-episode-on, .panel-episode-on:hover { background-color: var(--vyoo-accent-tint); }
    .panel-episode__thumb.panel-episode__thumb { width: 128px; margin-bottom: 0; }
    .panel-episode__body { flex: 1; min-width: 0; gap: 2px; }
    .panel-episode__title { font-size: 14px; line-height: 19px; font-weight: 600; color: var(--vyoo-text); }
    .panel-episode__state { font-size: 13px; line-height: 17px; color: var(--vyoo-text-muted); }
    .panel-episode-on .panel-episode__state { color: var(--vyoo-accent-hover); font-weight: 600; }

    .deck {
        position: absolute;
        left: 0;
        bottom: 0;
        width: 100%;
        padding: 40px 14px 10px 14px;
        background-image: linear-gradient(to top, var(--vyoo-player-shade-bottom), var(--vyoo-player-shade-clear));
    }

    .timeline {
        position: relative;
        width: 100%;
        height: 22px;
        padding: 0 8px;
        display: flex;
        flex-direction: row;
        align-items: center;
        cursor: pointer;
        outline: none;
    }
    .timeline-disabled { cursor: default; opacity: 0.45; }
    .timeline__tooltip {
        position: absolute;
        left: var(--hover-x, 50%);
        bottom: 24px;
        transform: translateX(-50%);
        padding: 4px 8px;
        border-radius: 2px;
        background-color: var(--vyoo-player-tooltip);
        align-items: center;
        gap: 5px;
        pointer-events: none;
    }
    .timeline__tooltip-preview {
        width: 210px;
        max-width: 95%;
        box-sizing: border-box;
        padding: 6px;
        border-radius: 3px;
        box-shadow: 0 6px 16px rgba(0, 0, 0, 0.45);
    }
    .timeline__preview { flex: none; border-radius: 4px; pointer-events: none; }
    .timeline__tooltip-text {
        max-width: 100%;
        overflow: hidden;
        text-overflow: ellipsis;
        font-size: 12px;
        font-weight: 500;
        color: var(--vyoo-text);
        white-space: nowrap;
    }
    .timeline__rail {
        position: relative;
        width: 100%;
        height: 14px;
        display: flex;
        flex-direction: row;
        align-items: center;
    }
    .timeline__track {
        position: relative;
        width: 100%;
        height: 4px;
        border-radius: 999px;
        background-color: var(--vyoo-player-track);
        overflow: hidden;
        transition-property: height;
        transition-duration: 120ms;
    }
    .timeline:hover .timeline__track, .timeline-scrubbing .timeline__track { height: 6px; }
    .timeline__fill { height: 100%; width: var(--seek, 0%); background-color: var(--vyoo-accent); }
    .timeline__chapter {
        position: absolute;
        top: 0;
        bottom: 0;
        width: 2px;
        margin-left: -1px;
        background-color: var(--vyoo-chapter-marker);
        pointer-events: none;
    }
    .timeline__thumb {
        position: absolute;
        left: var(--seek, 0%);
        width: 14px;
        height: 14px;
        margin-left: -7px;
        border-radius: 999px;
        background-color: var(--vyoo-accent);
        transform: scale(0.6);
        opacity: 0;
        pointer-events: none;
        transition-property: opacity, transform;
        transition-duration: 120ms;
    }
    .timeline:hover .timeline__thumb,
    .timeline:focus-visible .timeline__thumb,
    .timeline-scrubbing .timeline__thumb { opacity: 1; transform: scale(1); }

    .controls { align-items: center; gap: 4px; padding: 4px 4px 0 4px; }
    .player .icon-btn:hover { background-color: var(--vyoo-media-hover-overlay); color: var(--vyoo-text-on-media); }
    .icon-btn--play { width: 42px; height: 42px; color: var(--vyoo-text-on-media); }

    .volume { align-items: center; gap: 2px; }
    .volume__slider {
        width: 90px;
        height: 24px;
        padding: 0 6px;
        display: flex;
        flex-direction: row;
        align-items: center;
        cursor: pointer;
        outline: none;
    }
    .volume__rail { position: relative; width: 100%; height: 14px; display: flex; flex-direction: row; align-items: center; }
    .volume__track {
        position: relative;
        width: 100%;
        height: 4px;
        border-radius: 999px;
        background-color: var(--vyoo-player-track);
        overflow: hidden;
    }
    .volume__fill { height: 100%; width: var(--vol, 100%); background-color: var(--vyoo-text); }
    .volume__slider:hover .volume__fill, .volume-dragging .volume__fill { background-color: var(--vyoo-accent); }
    .volume__thumb {
        position: absolute;
        left: var(--vol, 100%);
        width: 11px;
        height: 11px;
        margin-left: -5.5px;
        border-radius: 999px;
        background-color: var(--vyoo-text-on-media);
        pointer-events: none;
    }

    .timecode { align-items: center; gap: 5px; padding-left: 8px; }
    .timecode__current { font-size: 13px; font-weight: 500; color: var(--vyoo-text-on-media); }
    .timecode__sep { font-size: 12px; color: var(--vyoo-text-muted); }
    .timecode__total { font-size: 13px; color: var(--vyoo-text-secondary); }

    /* Settings' subtitle preview: a dark frame with one line in the chosen style. */
    .sub-preview {
        height: 200px;
        align-items: center;
        border-bottom: 1px solid var(--vyoo-border-subtle);
        background-color: #15181a;
        background-image: linear-gradient(180deg, #2a3236 0%, #121517 100%);
    }
    .sub-preview-dragging { background-image: linear-gradient(180deg, #2f393d 0%, #161a1c 100%); }
    .sub-preview__line { padding: 1px 8px; line-height: 1.3; cursor: move; outline: none; border-radius: 2px; }
    .sub-preview__line:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }

    /* The bottom right tools: one icon per panel, the open one tinted. Subtitles carry a bar
       in the accent while they are on. */
    .tools { align-items: center; gap: 2px; }
    .tool-btn { position: relative; }
    .tool-btn-open, .tool-btn-open:hover { background-color: var(--vyoo-accent-tint); color: var(--vyoo-accent-hover); }
    .tool-btn--text { width: auto; min-width: 40px; padding: 0 8px; }
    .tool-btn__text { font-size: 14px; font-weight: 700; }
    .tool-btn-changed { color: var(--vyoo-accent-hover); }
    .tool-btn__on {
        position: absolute;
        left: 10px;
        right: 10px;
        bottom: 5px;
        height: 2px;
        border-radius: 1px;
        background-color: transparent;
    }
    .tool-btn__on-shown { background-color: var(--vyoo-accent); }

    .popover {
        position: absolute;
        right: 18px;
        bottom: 84px;
        width: 300px;
        max-height: 480px;
        overflow: hidden;
        padding: 6px;
        gap: 2px;
        border-radius: 3px;
        border: 1px solid var(--vyoo-border);
        background-color: var(--vyoo-player-panel);
        box-shadow: 0 18px 40px var(--vyoo-shadow);
    }
    .popover.popover-wide { width: 470px; max-height: 560px; }
    .panel__head { flex: none; align-items: center; gap: 6px; min-height: 36px; padding: 2px 8px 4px 8px; }
    .panel__title { font-size: 15px; font-weight: 600; color: var(--vyoo-text); }
    .panel__back { width: 28px; height: 28px; margin-left: -4px; }
    .panel__reset { padding: 4px 6px; border-radius: 3px; font-size: 13px; font-weight: 600; color: var(--vyoo-accent); cursor: pointer; outline: none; }
    .panel__reset:hover { color: var(--vyoo-accent-hover); }
    .panel__reset:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }
    .panel__reset-hidden { opacity: 0; pointer-events: none; }
    .panel__note { font-size: 12px; line-height: 17px; color: var(--vyoo-text-muted); padding: 0 8px 8px 8px; }
    .panel__list { gap: 1px; flex: 1 1 auto; min-height: 0; overflow: auto; }
    .panel__foot { flex: none; gap: 1px; margin-top: 4px; padding-top: 4px; border-top: 1px solid var(--vyoo-border); }
    .panel__row { display: flex; flex-direction: row; align-items: center; gap: 6px; min-height: 36px; padding: 4px 8px; border-radius: 3px; }
    .panel__row-label { font-size: 13px; color: var(--vyoo-text); }
    .panel__link { cursor: pointer; outline: none; }
    .panel__link:hover { background-color: var(--vyoo-surface-raised); }
    .panel__link:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }
    .panel__chevron { color: var(--vyoo-text-muted); }

    .menu-item {
        display: flex;
        flex-direction: row;
        align-items: center;
        gap: 8px;
        min-height: 34px;
        padding: 0 8px;
        border-radius: 3px;
        color: var(--vyoo-text);
        cursor: pointer;
        outline: none;
    }
    .menu-item:hover { background-color: var(--vyoo-surface-raised); color: var(--vyoo-text); }
    .menu-item:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }
    .menu-active { color: var(--vyoo-accent-hover); }
    .menu-item__check {
        width: 14px;
        height: 14px;
        flex: none;
        display: flex;
        align-items: center;
        justify-content: center;
        color: var(--vyoo-accent);
    }
    .menu-item__label { font-size: 13px; }
    .menu-item__meta { font-size: 12px; color: var(--vyoo-text-muted); padding-left: 12px; }

    .step-btn {
        width: 28px;
        height: 28px;
        flex: none;
        display: flex;
        align-items: center;
        justify-content: center;
        border-radius: 3px;
        background-color: var(--vyoo-surface-raised);
        color: var(--vyoo-text);
        cursor: pointer;
        outline: none;
    }
    .step-btn:hover { background-color: var(--vyoo-surface-hover); }
    .step-btn:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }
    .step-btn__text { font-size: 16px; font-weight: 600; }
    .speed-dial { align-items: center; justify-content: center; gap: 18px; padding: 4px 8px 12px 8px; }
    .speed-dial__value { width: 96px; }
    .speed-dial__value .num-field .zui-input.zui-input { height: 40px; font-family: var(--type-display); font-size: 26px; background-color: transparent; }

    /* Choices side by side, the current one filled in the accent. */
    .segments { flex-wrap: wrap; gap: 4px; padding: 0 8px 8px 8px; }
    .segments.segments--fill { flex: 1; padding: 0; }
    .segments.segments-even { flex-wrap: nowrap; }
    .segments-even .segment { flex: 1; justify-content: center; padding: 0; }
    .segment {
        display: flex;
        flex-direction: row;
        align-items: center;
        gap: 6px;
        height: 28px;
        padding: 0 10px;
        border-radius: 3px;
        background-color: var(--vyoo-surface-raised);
        color: var(--vyoo-text-secondary);
        cursor: pointer;
        outline: none;
    }
    .segment:hover { background-color: var(--vyoo-surface-hover); color: var(--vyoo-text); }
    .segment:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }
    .segment-on, .segment-on:hover { background-color: var(--vyoo-accent); color: var(--vyoo-accent-text); }
    .segment__text { font-size: 12px; font-weight: 600; }
    .segment__swatch { width: 10px; height: 10px; border-radius: 5px; box-shadow: 0 0 0 1px rgba(0, 0, 0, 0.45); }
    /* The subtitle style editor, the same in the player and in Settings. */
    .style-editor { gap: 10px; }
    .style-row { align-items: center; gap: 12px; min-height: 30px; }
    .style-row__label { width: 86px; flex: none; font-size: 13px; color: var(--vyoo-text-secondary); }
    .style-row__control { flex: 1; min-width: 0; align-items: center; gap: 10px; }
    .style-row__value { width: 46px; flex: none; text-align: right; font-size: 12px; font-weight: 600; color: var(--vyoo-text-secondary); }
    .style-slider { flex: 1; min-width: 0; }
    .segment--bold { width: 30px; padding: 0; justify-content: center; flex: none; }
    .segment--bold .segment__text { font-size: 14px; font-weight: 800; }
    /* The font combobox: a field typed into, with the matches floating under it. */
    .font-box { flex: 1; min-width: 0; position: relative; align-items: center; }
    .font-box .zui-input { flex: 1; min-width: 0; padding-right: 64px; }
    .font-box-open .zui-input { border-color: var(--vyoo-accent); }
    .font-box__count { position: absolute; right: 10px; font-size: 12px; color: var(--vyoo-text-muted); pointer-events: none; }
    .font-list {
        width: var(--zui-popper-anchor-width);
        padding: 4px;
        border-radius: 3px;
        border: 1px solid var(--vyoo-border);
        background-color: var(--vyoo-player-panel);
        box-shadow: 0 14px 32px var(--vyoo-shadow);
    }
    .font-list__rows { height: 270px; }
    .font-list__empty { padding: 8px; font-size: 13px; color: var(--vyoo-text-muted); }
    .font-option {
        height: 30px;
        display: flex;
        flex-direction: row;
        align-items: center;
        padding: 0 8px;
        border-radius: 3px;
        font-size: 13px;
        color: var(--vyoo-text);
        cursor: pointer;
        outline: none;
    }
    .font-option-active { background-color: var(--vyoo-surface-hover); }
    .font-option-on { color: var(--vyoo-accent-hover); }
    .font-option__name { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .swatch-btn {
        display: flex;
        flex-direction: row;
        align-items: center;
        gap: 8px;
        height: 28px;
        padding: 0 10px 0 4px;
        flex: none;
        border-radius: 3px;
        background-color: var(--vyoo-surface-raised);
        cursor: pointer;
        outline: none;
    }
    .swatch-btn:hover { background-color: var(--vyoo-surface-hover); }
    .swatch-btn:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }
    .swatch-btn-open, .swatch-btn-open:hover { box-shadow: 0 0 0 1px var(--vyoo-accent); }
    /* Half white, half black behind the colour, so its opacity shows. */
    .swatch-btn__check {
        width: 20px;
        height: 20px;
        border-radius: 2px;
        overflow: hidden;
        background-image: linear-gradient(135deg, #f2f2f2 50%, #1a1a1a 50%);
    }
    .swatch-btn__fill { width: 100%; height: 100%; }
    .swatch-btn__hex { font-size: 12px; font-weight: 600; color: var(--vyoo-text); }
    .color-picker { gap: 8px; margin: -2px 0 4px 98px; padding: 10px 12px; border-radius: 3px; background-color: var(--vyoo-surface-raised); }
    .color-picker__swatches { gap: 6px; padding-bottom: 2px; }
    .color-dot { width: 20px; height: 20px; border-radius: 10px; cursor: pointer; outline: none; box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.18); }
    .color-dot:hover { box-shadow: 0 0 0 2px var(--vyoo-text-secondary); }
    .color-dot:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }
    .color-dot-on, .color-dot-on:hover { box-shadow: 0 0 0 2px var(--vyoo-accent); }
    .color-picker__row { align-items: center; gap: 10px; min-height: 26px; }
    .color-picker__label { width: 74px; flex: none; font-size: 12px; color: var(--vyoo-text-muted); }
    .color-picker__row--hue .zui-slider__track {
        background-image: linear-gradient(90deg, #f00 0%, #ff0 17%, #0f0 33%, #0ff 50%, #00f 67%, #f0f 83%, #f00 100%);
    }
    .color-picker__row--hue .zui-slider__range { background-color: transparent; }
    .color-picker__hex { width: 150px; flex: none; }
    .color-picker__hex .zui-input { width: 100%; min-width: 0; }
    .panel__scroll { flex: 1 1 auto; min-height: 0; overflow: auto; gap: 8px; padding: 4px 8px 8px 8px; }
    .pref-editor { padding: 16px 16px 8px 16px; }
    .pref-editor__foot { align-items: center; gap: 12px; padding: 4px 16px 12px 16px; }

    /* Over the video while the style is open: where subtitles sit, dragged to move them. */
    .sub-zone {
        position: absolute;
        left: 0;
        top: 0;
        right: 0;
        bottom: 0;
        display: flex;
        align-items: center;
        justify-content: center;
        pointer-events: none;
    }
    .sub-zone__video { position: relative; }
    .sub-handle {
        position: absolute;
        display: flex;
        flex-direction: row;
        align-items: flex-end;
        justify-content: center;
        border-radius: 3px;
        border: 1px dashed var(--vyoo-accent-hover);
        background-color: rgba(79, 160, 120, 0.08);
        cursor: move;
        pointer-events: auto;
        outline: none;
    }
    .sub-handle:hover, .sub-handle-dragging { border: 1px solid var(--vyoo-accent-hover); background-color: rgba(79, 160, 120, 0.14); }
    .sub-handle:focus-visible { box-shadow: 0 0 0 2px var(--vyoo-focus); }
    /* With no line on screen the box is a sample line in the style; the row it sits in passes
       presses through, and only the sample takes them. */
    .sub-handle.sub-handle-sample, .sub-handle.sub-handle-sample:hover { border: none; background-color: transparent; pointer-events: none; }
    .sub-handle.sub-handle-sample:focus-visible { box-shadow: none; }
    .sub-handle__sample {
        position: relative;
        padding: 4px 10px;
        border-radius: 3px;
        border: 1px dashed var(--vyoo-accent-hover);
        pointer-events: auto;
    }
    .sub-handle-sample:hover .sub-handle__sample, .sub-handle-dragging .sub-handle__sample { border: 1px solid var(--vyoo-accent-hover); }
    .sub-handle-sample:focus-visible .sub-handle__sample { box-shadow: 0 0 0 2px var(--vyoo-focus); }
    .sub-handle__line { line-height: 1.25; padding: 0 4px; white-space: nowrap; }
    .sub-handle__grip {
        position: absolute;
        top: -10px;
        right: -10px;
        width: 20px;
        height: 20px;
        display: flex;
        align-items: center;
        justify-content: center;
        border-radius: 10px;
        color: var(--vyoo-accent-text);
        background-color: var(--vyoo-accent);
        box-shadow: 0 2px 6px rgba(0, 0, 0, 0.4);
    }

    .delay-val { width: 72px; flex: none; }
    /* A number written in a field, typed over in place. */
    .num-field { width: 100%; }
    .num-field .zui-input.zui-input {
        width: 100%;
        min-width: 0;
        height: 28px;
        padding: 0 6px;
        justify-content: center;
        text-align: center;
        font-weight: 600;
        border-color: transparent;
        background-color: var(--vyoo-background);
    }
    .num-field .zui-input.zui-input:hover { border-color: var(--vyoo-border-hover); }
    .delay-val__text { font-size: 13px; font-weight: 600; }"
);
