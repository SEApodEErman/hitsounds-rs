//! How the timeline is shown and followed: the choices behind the View menu, and the App
//! settings that change what a click does.

pub struct ViewOptions {
    /// Keep the playhead in view while playing and after a seek.
    pub follow: bool,
    /// While playing, keep the playhead in place and scroll the lanes under it, as the
    /// osu! editor does, instead of turning the page (D-122).
    pub keep_playhead: bool,
    /// A plain click on empty Hit volume lane adds a point, without Ctrl (D-123). The
    /// app copies it from App settings every frame.
    pub plain_click_adds: bool,
    /// The song overview moves only the view and leaves the playhead alone (D-194,
    /// issue #4). The app copies it from App settings every frame.
    pub lock_playhead: bool,
    /// The song waveform is drawn; hidden, its strip shrinks to the monitor switch
    /// (D-92).
    pub show_wave: bool,
    /// The Clips strip shows on Base once there is a pattern (D-181); View can hide it
    /// to give the lanes its height (D-191).
    pub show_clips: bool,
    /// Which difficulty's objects the Base layer's read-only Guide strip shows (D-154):
    /// `None` picks the one with the most objects, `Some("")` hides the guide, and
    /// `Some(file)` pins that difficulty. It lasts for the session.
    pub guide_diff: Option<String>,
}

impl Default for ViewOptions {
    fn default() -> Self {
        Self {
            follow: true,
            keep_playhead: true,
            plain_click_adds: false,
            lock_playhead: false,
            show_wave: true,
            show_clips: true,
            guide_diff: None,
        }
    }
}

impl ViewOptions {
    /// What a newly opened project starts with: the choices that are saved between runs
    /// stay, and the rest start over. The guide names a difficulty of the old project.
    pub fn for_new_project(&self) -> Self {
        Self {
            keep_playhead: self.keep_playhead,
            show_wave: self.show_wave,
            show_clips: self.show_clips,
            ..Self::default()
        }
    }
}
