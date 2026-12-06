/// The browser-owned connection to the presenter window.
#[derive(Default)]
pub struct Services {
    /// Presenter popup link; absent on native hosts.
    pub presenter: Option<Box<dyn craft::web_host::link::WindowLink>>,
}

/// `(file name, bytes)` → opened, or why not.
pub type OpenExternalFn = Box<dyn FnMut(&str, &[u8]) -> Result<(), String>>;

/// Tinta Office: what the desktop app lends the fork's features. Empty (the default) in tests,
/// the web build and upstream's examples, where those features stay off.
#[derive(Default)]
pub struct TintaHost {
    /// Open a named media file in the system's default player (desktop): how a build without the
    /// patented codecs still shows an H.264 video. See [`crate::media::open_in_system_player`].
    pub open_external: Option<OpenExternalFn>,
    /// Tinta Presenta: the desktop app can convert clips it can't play to WebM with the FFmpeg
    /// installed on the computer ([`crate::tinta_convert`]).
    pub convert_media: bool,
    /// Tinta Office: where the desktop app keeps error reports, set only by builds that can send
    /// them (`tinta_reports_ui`).
    pub error_reports_dir: Option<std::path::PathBuf>,
}
