# hitsounds-rs interface text: English, the source and fallback (D-150, D-151).
# Every other locale file has exactly these keys and arguments; the tests in
# src/i18n.rs check it. Keep osu! terms such as hitnormal and .osu as they are (D-153).

## Language picker, pinned above the App settings tabs (D-150)

language-label = Language
language-hint = The language of the interface. Each language is listed in its own name, so you can always find yours.
# $language is the native name of the system language, such as 日本語.
language-system-default = System default ({ $language })

## Title bar: window buttons and the File, Edit, View, Tools and Help menus (D-61)

# Window caption buttons: close, restore down, maximize and minimize the window.
menu-close = Close
menu-restore = Restore
menu-maximize = Maximize
menu-minimize = Minimize
menu-file = File
menu-new-project-from-mapset = New project from mapset…
menu-new-project-from-a-hitsounded = New project from a hitsounded difficulty…
menu-new-pattern = New pattern…
menu-open-project = Open project…
menu-open-recent = Open recent
menu-the-project-file-could-not = The project file could not be found
menu-save-project = Save project
menu-close-project = Close project
menu-back-to-the-editor = Back to the editor
menu-export = Export…
menu-import-midi = Import MIDI…
menu-import-hitsounds-from-a-difficulty = Import hitsounds from a difficulty…
menu-reload-midi = Reload MIDI
menu-linked-midi = Linked MIDI
menu-reload = Reload
menu-edit-link-settings = Edit link settings…
menu-edit-volume-curve = Edit volume curve of the selected channel
menu-unlink = Unlink
menu-project-settings = Project settings…
menu-change-mapset = Change mapset…
menu-app-settings = App settings…
menu-exit = Exit
menu-edit = Edit
menu-undo = Undo
menu-redo = Redo
menu-select-all-hits = Select all hits
menu-deselect = Deselect
menu-delete-selected-hits = Delete selected hits
menu-cut-selected-hits = Cut selected hits
menu-copy-selected-hits = Copy selected hits
menu-paste-at-the-playhead = Paste at the playhead
menu-place-hit-at-the-playhead = Place hit at the playhead
menu-group-selected-notes-into-moments = Group selected notes into moments
menu-add-channel = Add channel
menu-rename-selected-channel = Rename selected channel
menu-view = View
menu-zoom-in = Zoom in
menu-zoom-out = Zoom out
# The shortcut column for Zoom in and Zoom out: scroll the mouse wheel with Alt held.
menu-zoom-in-gesture = { $alt }+Wheel up
menu-zoom-out-gesture = { $alt }+Wheel down
menu-fit-the-whole-song = Fit the whole song
menu-follow-the-playhead = Follow the playhead
menu-keep-the-playhead-in-place = Keep the playhead in place
menu-show-the-waveform = Show the waveform
menu-show-clips-strip = Show the Clips strip
# The base layer or one difficulty, as the editor shows it.
menu-layer = Layer
menu-base-all-difficulties = Base (all difficulties)
menu-interface-scale = Interface scale
menu-larger = Larger
menu-smaller = Smaller
menu-command-palette = Command palette…
menu-tools = Tools
# The beat snap divisor submenu (1/1, 1/2, 1/4 …).
menu-snap = Snap
menu-listen-to = Listen to
# Listen to the original song.
menu-song = Song
# Listen to the separated drum-only track instead of the song.
menu-drum-stem = Drum stem
menu-no-stem-yet-separate-or = No stem yet: separate or import one in Tools
menu-mute-music = Mute music
menu-mute-all-channels = Mute all channels
menu-next-issue = Next issue
menu-previous-issue = Previous issue
menu-previous-bookmark = Previous bookmark
menu-next-bookmark = Next bookmark
menu-go-to-the-start = Go to the start
menu-refresh-from-the-mapset = Refresh from the mapset
menu-cancel-drum-separation = Cancel drum separation
menu-separate-drum-stem-from-the = Separate drum stem from the song
menu-import-drum-stem = Import drum stem…
menu-help = Help
menu-gestures-and-shortcuts = Gestures and shortcuts
menu-about-hitsounds-rs = About hitsounds-rs
# Two spaces before the count, as a menu badge.
menu-warnings = Warnings  { $count }
menu-make-pattern = Make pattern from selection
menu-collapse-all-groups = Collapse all groups
menu-expand-all-groups = Expand all groups
menu-reset-all-row-heights = Reset all row heights

## Status bar (D-57)

status-unsaved-changes = Unsaved changes
# The project has no unsaved changes.
status-saved = Saved
status-no-project-open = No project open
status-show-the-warnings = Show the warnings
status-warnings =
    { $count ->
        [one] { $count } warning
       *[other] { $count } warnings
    }
# $divisor is the beat snap divisor, such as 4 in 1/4.
status-snap = Snap 1/{ $divisor }
# $count hits are selected.
status-selected = { $count } selected

## Home page: hero, Get set up (D-161) and Recent projects

# The app tagline under its name.
home-a-hitsound-workspace-for-osu = A hitsound workspace for osu!stable
home-new-project-from-mapset = New project from mapset
home-set-skin-folder = Set skin folder
home-open-project = Open project…
home-open-project-json = Open project.json
home-start-from-hitsounds = Start from hitsounds…
home-start-a-project-from-a = Start a project from a hitsounded difficulty (standard, catch or a mania layer diff): merged samples are taken apart into one channel per sound
# Labels on the decorative timeline art of the home page.
home-base-layer = Base layer
home-difficulty-layer = Difficulty layer
# A setup step that is done.
home-ready = Ready
# Collapsed header of the setup card once the required steps are done.
home-setup-ready = Setup · Ready
# Fold or unfold the setup card.
home-collapse = Collapse
home-configure = Configure
home-get-set-up = Get set up
home-choose-your-samples-then-open = Choose your samples, then open or create a project
home-required = Required
home-skin-samples = Skin samples
home-default-samples-configured = Default samples configured
home-for-default-hitsounds-in-preview = For default hitsounds in preview and export
home-choose-folder = Choose folder…
home-osu-songs-folder = osu! Songs folder
home-mapsets-can-be-picked-by = Mapsets can be picked by name
home-pick-mapsets-by-name-instead = Pick mapsets by name instead of browsing for folders
home-optional-extras = Optional extras
home-sample-library = Sample library
home-library-folders-configured = Library folders configured
home-optional-folders-for-your-own = Optional folders for your own samples
home-add-folder = Add folder…
home-drum-separation = Drum separation
home-drums-model-configured = Drums model configured
home-the-model-script-made-a = The model script made a model
home-separate-drum-stems-in-the = Separate drum stems in the app
home-use-model = Use model
home-make-model = Make model…
# Keysounds: song-specific samples such as melody notes (D-96).
home-keysounds = Keysounds
home-kits-in-your-library-and = Kits in your library and SoundFonts added
home-keysound-kits-found-in-your = Keysound kits found in your library
home-soundfonts-added-for-instrument-channels = SoundFonts added for instrument channels
home-kits-or-a-soundfont-for = Kits or a SoundFont for instruments and MIDI
home-add-soundfont = Add SoundFont…
home-recent-projects = Recent projects
home-projects-you-open-will-appear = Projects you open will appear here.
home-pick-up-where-you-left = Pick up where you left off
home-open-a-project-json-to = Open a project.json to get started.
home-open-a-saved-session = Open a saved session
home-project-file-is-missing = Project file is missing
home-remove-from-recent-projects = Remove from recent projects
home-project-file-missing = Project file missing
home-extras-set-up = { $done } of { $total } optional extras set up

## Dialogs: shared titles and buttons, Warnings and Save your changes?

dialog-app-settings = App settings
dialog-project-settings = Project settings
dialog-gestures-and-shortcuts = Gestures and shortcuts
dialog-about-hitsounds-rs = About hitsounds-rs
dialog-warnings = Warnings
dialog-save-your-changes = Save your changes?
dialog-command-palette = Command palette
dialog-choose-a-mapset = Choose a mapset
dialog-close-dialog-esc = Close dialog (Esc)
dialog-settings-are-loading = Settings are loading.
dialog-open-a-project-to-change = Open a project to change its settings.
# Stands in for a project name in dialog-save-before-leaving.
dialog-this-project = this project
dialog-save-and-continue = Save and continue
dialog-discard-changes = Discard changes
dialog-cancel = Cancel
dialog-add-whole-drive = Add a whole drive?
dialog-add-home-folder = Add your whole home folder?
dialog-whole-drive-scan = Scanning it lists every audio file on the drive, system sounds included, and can take minutes. You can stop the scan from its row in the Browser.
dialog-home-folder-scan = Scanning it lists every audio file in your home folder and can take minutes. You can stop the scan from its row in the Browser.
dialog-add-anyway = Add anyway
# $project is the project's name, or dialog-this-project.
dialog-save-before-leaving = Save the changes to { $project } before leaving?
# The X button of the mapset picker.
dialog-close-esc = Close (Esc)

## Project settings: mapset, drum stem (D-70), fallback, lone additions, slider sounds

project-these-settings-are-saved-in = These settings are saved in this project only.
project-project-file = Project file
project-mapset = Mapset
project-the-osu-beatmap-folder-hitsounds = The osu! beatmap folder. hitsounds-rs reloads it when a difficulty changes on disk.
project-change-mapset = Change mapset…
project-point-this-project-at-another = Point this project at another folder, such as the real mapset after working from a copy. Channels and hits stay; undo switches back.
project-refresh-now = Refresh now
project-drum-stem = Drum stem
# No fallback channel.
project-none = None
project-plays-on-every-object-that = Plays on every object that no hit lands on. Each difficulty can choose its own in the Difficulty panel.
project-slider-sounds = Slider sounds
project-applies-wherever-a-slider-plays = Applies wherever a slider plays on a custom index (sliders on index 0 keep the skin's sound). Custom ticks from Difficulty review, Slider ticks override this.
project-slider-slide = Slider slide
project-slider-whistle = Slider whistle
project-slider-tick = Slider tick
project-per-sample-set-normal-soft = Per sample set (Normal / Soft / Drum)
# osu! sample set names; keep them recognisable (D-153).
project-normal = Normal
project-soft = Soft
project-drum = Drum
project-same-as-all = Same as all
project-skin-default = Skin default
project-silent-blank = Silent (blank)
project-custom-file = Custom file
project-play-sample = Play sample
# Choose a sample file.
project-choose = Choose…
project-reset-to-same-as-all = Reset to Same as all
project-clear-to-skin-default = Clear to Skin default
project-separated-in-hitsounds-rs = Separated in hitsounds-rs
project-imported-file = Imported file
project-this-stem-no-longer-matches = This stem no longer matches the song. Separate it again.
project-this-stem-could-not-be = This stem could not be read
project-no-drum-stem-yet = No drum stem yet
project-a-drum-only-track-with = A drum-only track with the same length and offset as the song. Press T in the editor to listen to it instead of the song. Separate runs the HT-Demucs drums model on this computer, in about half the song's length; you can keep editing meanwhile. Import uses a stem made elsewhere, such as a website.
project-separating = Separating…
project-separate-again = Separate again
project-separate-from-song = Separate from song
project-onnx-runtime-onnxruntime-dll-is = { $os ->
    [windows] ONNX Runtime (onnxruntime.dll) is missing next to hitsounds-rs. Reinstall it to separate.
    [macos] ONNX Runtime (libonnxruntime.dylib) is missing from hitsounds-rs. Reinstall it to separate.
   *[other] ONNX Runtime (libonnxruntime.so) is missing next to hitsounds-rs. Reinstall it to separate.
}
project-choose-the-drums-model-in = Choose the drums model in App settings first
project-replace-with-file = Replace with file…
project-import-file = Import file…
# Remove the drum stem from the project.
project-remove = Remove
project-separation-needs-the-drums-model = Separation needs the drums model.
project-set-it-up-in-app = Set it up in App settings
# $count of the sample sets override the default.
project-per-sample-set-overridden = Per sample set ({ $count } overridden)

## App settings (D-161): Setup & Libraries, Editor & Audio, Shortcuts, Updates

settings-these-settings-apply-to-every = These settings apply to every project on this computer.
settings-setup-libraries = Setup & Libraries
settings-skin-songs-and-projects-folders = Skin, Songs and Projects folders, sample folders, SoundFonts and the drums model
settings-editor-audio = Editor & Audio
settings-playback-hit-volume-lane-interface = Playback, hit volume lane, interface scale and motion
# App settings tabs and their hints.
settings-shortcuts = Shortcuts
settings-search-and-change-every-keyboard = Search and change every keyboard shortcut
settings-updates = Updates
settings-check-for-and-install-updates = Check for and install updates
settings-skin-sample-folder = Skin sample folder
settings-the-folder-with-osu-s = The folder with osu!'s default hitsounds (normal-hitnormal.wav and so on). Channels without their own sample play from here, in the editor and in exports.
settings-this-folder-is-not-available = This folder is not available
settings-change-folder = Change folder…
settings-choose-folder = Choose folder…
# Forget the chosen folder or file.
settings-clear = Clear
settings-osu-songs-folder = osu! Songs folder
settings-new-project-and-change-mapset = New project and Change mapset list the mapsets in this folder by name, as osu!'s song select does. The list is kept between runs and checked for changes each time it opens.
settings-found-in-your-osu-install = Found in your osu! install
settings-no-osu-install-was-found = { $os ->
    [macos] No osu! app was found in Applications
    [linux] osu! under Wine isn't found automatically: choose the Songs folder in its Wine prefix
   *[other] No osu! install was found in the usual place
}
settings-use-the-osu-install = { $os ->
    [linux] Clear
   *[other] Use the osu! install
}
settings-forget-this-folder-and-use = { $os ->
    [linux] Forget this folder
   *[other] Forget this folder and use the Songs folder of your osu! install, if there is one
}
settings-projects-folder = Projects folder
settings-new-projects-are-created-here = New projects are created here, named after their mapset, without asking. Without a folder, hitsounds-rs asks where each one goes. Projects stay outside the mapset, since unused files must be removed before ranking.
settings-this-folder-is-not-available-2 = This folder is not available, so new projects ask where to go
settings-ask-each-time = Ask each time
settings-sample-folders = Sample folders
settings-folders-with-your-own-hitsound = Folders with your own hitsound samples. They appear in the Browser.
settings-remove-this-folder-from-the = Remove this folder from the Browser
settings-add-folder = Add folder…
settings-soundfonts = SoundFonts
settings-soundfont-sf2-files-whose-presets = SoundFont (.sf2) files whose presets instrument channels can play. Notes are rendered into the project once per key and length.
settings-remove-this-soundfont-from-the = Remove this SoundFont from the list
settings-add-soundfont = Add SoundFont…
settings-drum-separation-model = Drum separation model
settings-the-ht-demucs-ft-drums = The HT-Demucs FT drums model as an ONNX file, used by Separate from song in Project settings. hitsounds-rs can't include it, because the licence of the Demucs weights is unclear, so you make it once on this computer.
settings-this-file-is-not-available = This file is not available
settings-onnx-runtime-onnxruntime-dll-is = { $os ->
    [windows] ONNX Runtime (onnxruntime.dll) is missing next to hitsounds-rs, so separation is unavailable.
    [macos] ONNX Runtime (libonnxruntime.dylib) is missing from hitsounds-rs, so separation is unavailable.
   *[other] ONNX Runtime (libonnxruntime.so) is missing next to hitsounds-rs, so separation is unavailable.
}
# make-drums-model.ps1 / make-drums-model.sh are file names; keep them.
settings-make-drums-model-ps1-made = { $os ->
    [windows] make-drums-model.ps1 made a model:
   *[other] make-drums-model.sh made a model:
}
settings-use-this-model = Use this model
settings-hitsounds-rs-loads-the-file = hitsounds-rs loads the file once to check it is the drums model
settings-1-write-the-script-explorer = { $os ->
    [windows] 1. Write the script. Explorer opens on it.
    [macos] 1. Write the script. Finder opens on it.
   *[other] 1. Write the script. Your file manager opens on it.
}
settings-make-the-model-script = Make the model script…
settings-2-right-click-make-drums = { $os ->
    [windows] 2. Right-click make-drums-model.ps1 and choose Run with PowerShell.
   *[other] 2. Open Terminal there and run ./make-drums-model.sh.
}
settings-it-downloads-the-official-weights = It downloads the official weights (80 MB) and the Python tools to convert them (about 1 GB), then removes the tools. Expect a few minutes.
settings-3-when-it-says-done = 3. When it says Done, Use this model appears here.
settings-already-have-the-onnx-file = Already have the .onnx file? Choose it instead.
settings-change-model = Change model…
settings-choose-model = Choose model…
settings-slowed-playback = Slowed playback
settings-below-1-00-the-song = Below 1.00× the song plays slower at its own pitch, so quiet and low parts stay audible. Turn this off to slow it like a tape instead: lower in pitch, but every attack stays as sharp as at full speed, which can make timing easier to judge.
settings-keep-the-songs-pitch-when = Keep the song's pitch when slowed down
settings-sample-set-merges = Sample set merges
settings-when-channels-of-different-sample = When channels of different sample sets play the same kind of sound at once, the higher channel's set wins and the others are mixed into it, as in Mapping Tools. The map sounds as you built it, but a player who ignores beatmap hitsounds hears only the winning set's skin sound there. Turn this on to see it in a difficulty: an amber mark on each merged channel's rack row and under each merged hit, and a Sets merged issue in the Difficulty review.
settings-show-where-sample-sets-merge = Show where sample sets merge
settings-hit-volume-lane = Hit volume lane
settings-adding-a-volume-point-takes = Adding a volume point takes { $ctrl }+click, so a stray click can't change the curve. Turn this on to add points with a plain click; { $undo } undoes one added by mistake.
settings-add-volume-points-with-a = Add volume points with a plain click
settings-overview-lock-help = Clicking or dragging the bar under the lanes moves the playhead there. Lock the playhead to look around the song with the bar instead: the view moves and the playhead stays where it is.
settings-overview-lock-playhead = Lock the playhead on the song overview
settings-interface-scale = Interface scale
settings-makes-text-and-controls-larger = Makes text and controls larger or smaller, on top of the system display scale. The Larger and Smaller interface keys ({ $larger } and { $smaller } unless you changed them) step through the sizes.
settings-the-window-would-not-fit = The window would not fit on this display at this size
# Heading for the reduce-motion (animation) settings.
settings-motion = Motion
settings-reduce-motion = Reduce motion
settings-follow-the-windows-setting = Follow the system setting
settings-following-the-windows-animation-setting = Following the system animation setting.
settings-keyboard-shortcuts = Keyboard shortcuts
settings-search-shortcuts = Search shortcuts
settings-clear-the-search = Clear the search
settings-click-change-and-press-the = Click Change and press the new key, with { $ctrl }, { $shift } or { $alt } if you like. A key that another action uses moves to the new one. Esc, { $copy }, { $cut } and { $paste } can't be changed.
settings-no-shortcut-matches-that-search = No shortcut matches that search.
settings-reset-every-shortcut = Reset every shortcut
settings-press-a-key-esc-cancels = Press a key (Esc cancels)
settings-no-key = No key
# Between two keys, as in "Ctrl+Z or Ctrl+Y".
settings-or = or
# Start listening for a new key for this shortcut.
settings-change = Change
settings-remove-the-key = Remove the key
settings-back-to-no-key-as = Back to no key, as it starts
settings-hitsounds-rs-asks-github-releases = hitsounds-rs asks GitHub Releases for a newer version when it starts, downloads it in the background and installs it when you close the app. Nothing else is sent.
settings-check-for-updates-when-hitsounds = Check for updates when hitsounds-rs starts
settings-restart-to-update = Restart to update
settings-whats-new = What's new
settings-check-now = Check now
settings-close-hitsounds-rs-asking-to = Close hitsounds-rs (asking to save first), install the update and open it again
settings-presets =
    { $count ->
        [one] { $count } preset
       *[other] { $count } presets
    }
# $key is key notation such as Ctrl+C; $reason is one of the keys-reserved-* sentences.
settings-key-reserved = { $key } can't be used. { $reason }
# $action is the shortcut's action name.
settings-key-moved = { $key } moved here from { $action }, which has no key now.
# $keys lists the default keys, joined with settings-or.
settings-back-to-default = Back to the default: { $keys }
settings-version = Version { $version }

## Help (F1): How it works (D-161)

# Help (F1) tabs and their hints.
help-shortcuts-gestures = Shortcuts & gestures
help-every-key-and-mouse-gesture = Every key and mouse gesture, with your own bindings
help-how-it-works = How it works
help-the-four-ideas-behind-a = The four ideas behind a hitsound project
help-base-vs-difficulty-layers = Base vs. Difficulty layers
# osu! has 3 sample sets × 4 sounds = 12 slots.
help-3-4-osu-slots-priority = 3×4 osu! slots & priority
help-osu-has-twelve-sounds-three = osu! has twelve sounds: three sample sets in rows (Normal, Soft, Drum) and four sounds in columns (Normal, Whistle, Finish, Clap). Give sounds that play together different columns. When channels share a slot, the channel higher in the rack wins, so drag rack rows to set the priority.
help-three-volume-controls = Three volume controls
help-channel-volume-sets-the-balance = Channel volume sets the balance between channels and is exported. The Hit volume lane shapes the volume over time and is exported as greenline volume. The Mixer's Listening levels only change what you hear while editing and are never exported.
help-safe-export-backups = Safe export & backups
help-direct-export-backs-up-every = Direct export backs up every .osu and sample file it touches first, and you can restore them from Export › Backups. Hitsound-only copies never touch the mapset at all.
help-open-the-hitsounds-rs-wiki = Open the hitsounds-rs Wiki
help-layers-body = Build your arrangement once on Base, and every difficulty starts from it. Switch to a difficulty tab to review its issues and to make changes that only that chart gets.
# $next and $previous are key names, such as N and Shift+N.
help-layers-body-keys = Build your arrangement once on Base, and every difficulty starts from it. Switch to a difficulty tab to review its issues ({ $next } / { $previous } step through them) and to make changes that only that chart gets.

## Help (F1): Shortcuts & gestures sheet (D-92)

# Each row: what you do, then how (a gesture or a key).
help-sheet-placing-hits = Placing hits
help-sheet-place-a-hit = Place a hit
help-sheet-click-a-step = Click a step
help-sheet-delete-a-hit = Delete a hit
help-sheet-right-click-it = Right-click it
help-sheet-move-hits = Move hits
help-sheet-drag-across-time-or-channels = Drag, across time or channels
help-sheet-select-hits = Select hits
help-sheet-drag-a-box = Drag a box
help-sheet-add-to-the-selection = Add to the selection
help-sheet-place-at-the-playhead = Place at the playhead
help-sheet-place-pattern = Place a pattern
help-sheet-delete-the-selection = Delete the selection
help-sheet-select-all = Select all
help-sheet-clear-the-selection = Clear the selection
help-sheet-copy-cut-the-selection = Copy / cut the selection
help-sheet-paste-at-the-playhead = Paste at the playhead
help-sheet-tools = Tools
help-sheet-select-box-select-only = Select: box select only
help-sheet-select-then-right-click = Select them, then right-click empty lane space
help-sheet-draw-place-and-move = Draw: place and move
help-sheet-paint-drag-to-fill-every = Paint: drag to fill every snap step
help-sheet-delete-click-or-drag-over = Delete: click or drag over hits
help-sheet-listening = Listening
help-sheet-play-pause = Play / pause
help-sheet-go-to-the-start = Go to the start
help-sheet-step-one-snap = Step back / forward one snap (a beat while playing)
help-sheet-previous-next-bookmark = Previous / next bookmark
help-sheet-bookmark-keys-on-another-keyboard = Bookmark keys on another keyboard layout
help-sheet-rebind-in-app-settings-shortcuts = Rebind in App settings › Shortcuts
help-sheet-song-or-drum-stem = Song or drum stem
# Jump the playhead to a time.
help-sheet-seek = Seek
help-sheet-click-the-ruler-or-waveform = Click the ruler or waveform
help-sheet-step-by-snap-four-steps = Step by snap / four steps
help-sheet-step-four-snaps = Step back / forward four snaps
help-sheet-wheel-shift-wheel = Wheel / { $shift }+wheel
# Mouse gestures with a held key, shown as keycaps.
help-sheet-ctrl-click = { $ctrl }+click
help-sheet-alt-wheel = { $alt }+wheel
help-sheet-ctrl-wheel = { $ctrl }+wheel
help-sheet-zoom-at-the-pointer = Zoom at the pointer
help-sheet-change-the-snap-divisor = Change the snap divisor
help-sheet-channels = Channels
help-sheet-mute-solo = Mute / solo
help-sheet-click-right-click-the-light = Click / right-click the light
help-sheet-volume = Volume
help-sheet-volume-steps = Volume steps
help-sheet-drag-the-knob = Drag the knob
help-sheet-nudge-a-mixer-level = Nudge a mixer level
help-sheet-wheel-over-a-fader = Wheel / { $shift }+wheel over a fader
help-sheet-rename = Rename
help-sheet-double-click-the-name = Double-click the name
help-sheet-double-click-its-bottom-edge = Double-click its bottom edge
help-sheet-double-click-its-clip = Double-click one of its clips
help-sheet-change-priority = Change priority
help-sheet-drag-the-row-handle = Drag the row handle
help-sheet-channel-menu = Channel menu
help-sheet-right-click-the-name = Right-click the name
help-sheet-scroll-channels = Scroll channels
help-sheet-wheel-over-the-rack = Wheel over the rack
help-sheet-hit-volume = Hit volume
help-sheet-add-a-point = Add a point
help-sheet-move-a-point = Move a point
help-sheet-move-clip = Move / stretch a clip
help-sheet-drag-it = Drag it
help-sheet-drag-its-bottom-edge = Drag its bottom edge in the rack
help-sheet-drag-it-onto-the-header = Drag it onto the group's header
help-sheet-drag-it-or-its-end = Drag it / drag its end
help-sheet-switch-ramp-and-step = Switch ramp and step
help-sheet-click-a-point = Click a point
help-sheet-click-its-header = Click its header
help-sheet-delete-a-point = Delete a point
help-sheet-difficulties = Difficulties
help-sheet-next-previous-issue = Next / previous issue
help-sheet-add-a-hit-on-an = Add a hit on an object
help-sheet-right-click-the-objects-lane = Right-click the Objects lane
help-sheet-right-click-the-header = Right-click the header
help-sheet-right-click-the-clips-strip = Right-click the Clips strip
help-sheet-mute-or-replace-a-channel = Mute or replace a channel
help-sheet-right-click-its-name = Right-click its name
help-sheet-panels-and-files = Panels and files
help-sheet-channel-settings = Channel settings
help-sheet-channel-settings-volume-curve = Channel settings › Volume curve
help-sheet-difficulty-review = Difficulty review
help-sheet-browser = Browser
help-sheet-mixer = Mixer
help-sheet-piano-roll = Piano roll
help-sheet-show-or-hide-the-waveform = Show or hide the waveform
help-sheet-export = Export
help-sheet-command-palette = Command palette
help-sheet-new-open-project = New / open project
help-sheet-new-group = Put a channel in a new group
help-sheet-new-pattern = New empty pattern
help-sheet-save-close-project = Save / close project
help-sheet-undo-redo = Undo / redo
help-sheet-app-settings = App settings
help-sheet-interface-scale-larger-smaller = Interface scale larger / smaller
help-sheet-interface-scale-100 = Interface scale 100%
help-sheet-this-sheet = This sheet
help-sheet-no-key = No key
help-sheet-change-any-key-in-app = Change any key in App settings, under Keyboard shortcuts.
help-sheet-resize-a-row = Resize a row
help-sheet-reset-a-row = Reset a row's height
help-sheet-groups = Groups
help-sheet-collapse-expand-group = Collapse or expand a group
help-sheet-join-group = Move a channel into a group
help-sheet-group-menu = Rename or ungroup
help-sheet-patterns = Patterns
help-sheet-make-pattern = Make a pattern from hits
help-sheet-in-the-edit-menu = Edit menu or command palette
help-sheet-edit-pattern = Edit a pattern
help-sheet-volume-curve = A channel's volume curve

## About and its encore (D-56)

# About is an Easter egg (D-56): a deadpan product launch for an app with one user. Keep the joke.
about-introducing-hitsounds-rs = Introducing hitsounds-rs
about-engineered-for-an-audience-of = Engineered for an audience of one.
# Shown on the hidden encore; shouted on purpose.
about-standing-ovation-from-100-of = STANDING OVATION FROM 100% OF THE AUDIENCE
# The Easter-egg tagline of About (D-56): a mock product launch for a one-user app.
about-version = Version { $version }  ·  Market of One

## Drum separation card (D-72) and toast buttons

toast-cancelling-separation = Cancelling separation…
toast-separating-drums = Separating drums
toast-stop-the-separation-after-the = Stop the separation after the current segment
toast-dismiss-message = Dismiss message
toast-restart-now = Restart now
toast-whats-new = What's new
toast-later = Later
# A linked MIDI file changed on disk.
toast-reload = Reload
toast-apply-what-changed-in-the = Apply what changed in the file. Anything you edited in the app stays as it is
# Review the MIDI file's changes before applying them.
toast-review = Review
toast-open-the-import-tab-with = Open the import tab with the link's settings and see the changes as ghosts
# Recover unsaved changes after a crash.
toast-restore = Restore
toast-open-the-project-with-the = Open the project with the changes it had. They stay unsaved until you save
# Throw away the recovered changes.
toast-discard = Discard
toast-throw-the-unsaved-changes-away = Throw the unsaved changes away. The project keeps its last save
toast-separate-drum-stem = Separate drum stem
toast-run-drum-separation-on-the = Run drum separation on the song now (Project settings has the same button)
toast-not-now = Not now

## Keyboard shortcuts (D-92): action names in menus, the palette and App settings

keys-action-play-pause = Play / pause
keys-action-go-to-start = Go to the start
keys-action-toggle-monitor = Switch song and drum stem
keys-action-previous-bookmark = Previous bookmark
keys-action-next-bookmark = Next bookmark
keys-action-seek-back = Back one snap
keys-action-seek-forward = Forward one snap
keys-action-seek-back-far = Back four snaps
keys-action-seek-forward-far = Forward four snaps
keys-action-tool-select = Select tool
keys-action-tool-draw = Draw tool
keys-action-tool-paint = Paint tool
keys-action-tool-delete = Delete tool
keys-action-place-hit = Place a hit at the playhead
keys-action-select-all = Select all hits
keys-action-delete-selection = Delete the selected hits
keys-action-undo = Undo
keys-action-redo = Redo
keys-action-next-issue = Next issue
keys-action-previous-issue = Previous issue
keys-action-panel-channel = Channel settings
keys-action-panel-review = Difficulty review
keys-action-panel-browser = Browser
keys-action-panel-mixer = Mixer
keys-action-panel-piano = Piano roll
keys-action-group-notes = Group the selected notes into moments
keys-action-note-up = Move the selected notes up a semitone
keys-action-note-down = Move the selected notes down a semitone
keys-action-octave-up = Move the selected notes up an octave
keys-action-octave-down = Move the selected notes down an octave
keys-action-toggle-waveform = Show or hide the waveform
keys-action-new-project = New project
keys-action-open-project = Open project
keys-action-save = Save project
keys-action-close-project = Close project
keys-action-export = Review and export
keys-action-palette = Command palette
keys-action-settings = App settings
keys-action-help = Gestures and shortcuts
keys-action-scale-up = Larger interface
keys-action-scale-down = Smaller interface
keys-action-scale-reset = Default interface size

# Groups in App settings > Shortcuts.
keys-group-playback = Playback
keys-group-tools = Tools
keys-group-editing = Editing
keys-group-piano-roll = Piano roll
keys-group-view = View
keys-group-app = App

# Why a key can't be bound.
keys-reserved-clipboard = { $copy }, { $cut } and { $paste } stay copy, cut and paste.
keys-reserved-escape = Esc always cancels and closes.
keys-reserved-tab = Tab moves between controls.
# Ctrl+Shift+Alt+H opens a hidden Easter egg; keep it coy.
keys-reserved-encore = That one is taken.
keys-reserved-macos = macOS reserves that shortcut.

## Command palette, Ctrl+K (D-59). English searches find every command (D-153).

palette-search-hint = Type a command
palette-no-match = No command matches.
# $language is a native language name, such as Español.
palette-language = Language: { $language }
# $scale is a percentage such as 110%.
palette-scale-larger = Interface scale: larger ({ $scale })
palette-scale-smaller = Interface scale: smaller ({ $scale })
palette-play = Play
palette-pause = Pause
palette-mute-channels = Mute all channels
palette-unmute-channels = Unmute all channels
palette-mute-music = Mute music
palette-unmute-music = Unmute music
# Switches playback to the separated drum track.
palette-listen-stem = Listen to the drum stem
palette-listen-song = Listen to the song
# $difficulty is a difficulty's name from the .osu file.
palette-edit-difficulty = Edit difficulty: { $difficulty }
# $channel is a channel name the user chose.
palette-go-to-channel = Go to channel: { $channel }
# $tool is an editor tool's name, such as Draw.
palette-tool = Tool: { $tool }
# $panel is a docked panel's name, such as Mixer.
palette-toggle-panel = Show or hide: { $panel }
palette-zoom-in = Zoom in
palette-zoom-out = Zoom out
palette-fit = Fit the whole song
palette-follow = Follow the playhead on or off
palette-keep-playhead = Keep the playhead in place on or off
palette-select-all = Select all hits
palette-copy = Copy selected hits
palette-cut = Cut selected hits
palette-paste = Paste hits at the playhead
palette-separate = Separate drum stem from the song
palette-separate-again = Separate drum stem again
# $name is a linked MIDI file's name.
palette-midi-link-settings = Edit MIDI link settings: { $name }
palette-unlink-midi = Unlink MIDI: { $name }
palette-app-settings = App settings
palette-help = Gestures and shortcuts
palette-about = About hitsounds-rs
palette-scale-reset = Interface scale: 100%
palette-new-project = New project from mapset
palette-open-project = Open project
palette-new-from-hitsounds = New project from a hitsounded difficulty
palette-new-pattern = New pattern
palette-choose-skin = Choose skin folder
palette-add-library = Add sample library folder
palette-rescan-library = Rescan sample library folders
palette-back-to-editor = Back to the editor
palette-save = Save project
palette-go-to-start = Go to start
palette-next-issue = Next issue
palette-previous-issue = Previous issue
palette-edit-base-layer = Edit the base layer
palette-edit-volume-curve = Edit volume curve: { $channel }
palette-add-channel = Add channel
palette-next-bookmark = Next bookmark
palette-previous-bookmark = Previous bookmark
palette-export = Review and export
palette-undo = Undo
palette-redo = Redo
palette-group-notes = Group selected notes into moments
palette-toggle-waveform = Show or hide the waveform
palette-project-settings = Project settings
palette-refresh = Refresh from the mapset
palette-change-mapset = Change mapset
palette-cancel-separation = Cancel drum separation
palette-import-midi = Import MIDI
palette-import-hitsounds = Import hitsounds from a difficulty
palette-reload-midi = Reload MIDI
palette-import-stem = Import drum stem
palette-remove-stem = Remove drum stem
palette-warnings = Show project warnings
palette-close-project = Close project
palette-make-pattern = Make pattern from selection
palette-collapse-groups = Collapse all groups
palette-expand-groups = Expand all groups
palette-reset-row-heights = Reset all row heights
palette-show-clips-strip = Show the Clips strip
palette-hide-clips-strip = Hide the Clips strip

## Mapset picker (D-87): New project, Change mapset and Find the mapset

mapsets-title-create = New project
mapsets-title-change = Change mapset
# Shown when a project's mapset folder has moved.
mapsets-title-relocate = Find the mapset
mapsets-action-create = Create project
mapsets-action-change = Use this mapset
mapsets-action-relocate = Open with this mapset
mapsets-action-disabled = Select a mapset with a standard or catch difficulty
# $folder is the projects folder's path.
mapsets-subtitle-create = Choose the mapset to hitsound. The project goes in { $folder }.
mapsets-subtitle-create-ask = Choose the mapset to hitsound. You choose where the project goes next.
mapsets-subtitle-change = Channels, hits and overrides stay. Difficulty settings carry over by file name.
# $project is the project's name; $folder is the mapset folder it used.
mapsets-subtitle-relocate = The mapset folder of { $project } is gone ({ $folder }). Choose where it is now; saving the project keeps the new folder.
# Sort buttons: newest first, by artist, by title.
mapsets-sort-newest = Newest
mapsets-sort-newest-hint = Most recently changed first
mapsets-sort-artist = Artist
mapsets-sort-artist-hint = By artist, then title
mapsets-sort-title = Title
mapsets-sort-title-hint = By title, then artist
mapsets-search-hint = Search artist, title, mapper, difficulty or set ID
mapsets-empty-folder = No mapsets in this folder. Choose the Songs folder in App settings, or browse for the mapset.
# $query is what the user typed.
mapsets-no-match = No mapset matches "{ $query }".
# $count picks the plural; $shown is the same number with thousands separators.
mapsets-count =
    { $count ->
        [one] { $shown } mapset
       *[other] { $shown } mapsets
    }
# $matching mapsets match the search, out of $shown. $matching and $shown are formatted
# with thousands separators; use $matching_count and $count (raw numbers) to pick plurals.
mapsets-count-filtered =
    { $count ->
        [one] { $matching } of { $shown } mapset
       *[other] { $matching } of { $shown } mapsets
    }
mapsets-refresh = Refresh
mapsets-refresh-hint = Read the Songs folder again for new and changed mapsets
mapsets-refresh-busy = Checking the Songs folder for changes
mapsets-unreadable =
    { $count ->
        [one] { $count } unreadable folder skipped
       *[other] { $count } unreadable folders skipped
    }
# Before the Songs folder path the mapsets are read from.
mapsets-folder-label = Folder:
mapsets-browse = Browse for a folder…
mapsets-browse-hint = Choose the mapset folder in a file dialog instead
# osu!catch, the game mode.
mapsets-tag-catch = Catch
mapsets-tag-mania = Mania only
mapsets-tag-taiko = Taiko only
mapsets-tag-unusable = No standard or catch
mapsets-unusable-hint = hitsounds-rs works on standard and catch difficulties, and this mapset has neither
# $creator is the mapper's name.
mapsets-mapped-by = mapped by { $creator }
# Difficulties in other game modes (taiko, mania) that can't be hitsounded here.
mapsets-other-modes =
    { $count ->
        [one] +{ $count } other mode
       *[other] +{ $count } other modes
    }
mapsets-changed-today = changed today
mapsets-changed-yesterday = changed yesterday
mapsets-changed-days =
    { $count ->
        [one] changed { $count } day ago
       *[other] changed { $count } days ago
    }
mapsets-changed-weeks =
    { $count ->
        [one] changed { $count } week ago
       *[other] changed { $count } weeks ago
    }
mapsets-changed-months =
    { $count ->
        [one] changed { $count } month ago
       *[other] changed { $count } months ago
    }
mapsets-changed-years =
    { $count ->
        [one] changed { $count } year ago
       *[other] changed { $count } years ago
    }
mapsets-no-songs-title = Set your osu! Songs folder
mapsets-no-songs-body = { $os ->
    [macos] hitsounds-rs lists the mapsets in it so you can pick one by name. No osu! app was found in Applications, so choose the folder once; it's kept in App settings. For a folder inside osu!.app, press Cmd+Shift+G in the dialog and type its path.
    [linux] hitsounds-rs lists the mapsets in it so you can pick one by name. osu! under Wine isn't found automatically, so choose the Songs folder in its Wine prefix once; it's kept in App settings.
   *[other] hitsounds-rs lists the mapsets in it so you can pick one by name. No osu! install was found in the usual place, so choose the folder once; it's kept in App settings.
}
mapsets-choose-songs = Choose Songs folder…
mapsets-scan-checking = Checking for changes…
# $done and $total count mapset folders.
mapsets-scan-checking-progress = Checking for changes… { $done } of { $total }
mapsets-scan-reading = Reading the Songs folder…
mapsets-scan-reading-progress = Reading the Songs folder… { $done } of { $total }
mapsets-scan-failed = The Songs folder could not be read.

## Export view (D-52, D-94, D-149, D-160)

export-back = Back to editor
export-title = Export hitsounds
export-error-title = Export needs attention
export-refresh-preview = Refresh preview
export-preparing = Preparing preview
export-preparing-detail = Checking the difficulties, samples, and output paths.
export-review = Review
export-difficulties =
    { $count ->
        [one] { $count } difficulty
       *[other] { $count } difficulties
    }
export-samples =
    { $count ->
        [one] { $count } sample
       *[other] { $count } samples
    }
# A tag on the preview: the circle-only difficulty for Mapping Tools' Hitsound Copier.
export-base-tag = Base hitsound difficulty
export-blocked = Export blocked
export-warnings = Warnings ({ $count })
# "Edges" are hit moments on the base layer.
export-empty-edges = Empty edges will return to default hitsounds. Changed difficulties are backed up.
export-choose-difficulty = Choose a difficulty under What to export.
# Greenlines are osu!'s inherited timing points.
export-stats-base =
    { $edges ->
        [one] { $edges } circle
       *[other] { $edges } circles
    }, one per base-layer moment  ·  { $greenlines ->
        [one] { $greenlines } greenline
       *[other] { $greenlines } greenlines
    }
# $before → $after greenlines; the plural follows $after.
export-stats-changed =
    { $objects ->
        [one] { $objects } object changed
       *[other] { $objects } objects changed
    }  ·  { $after ->
        [one] { $before } → { $after } greenline
       *[other] { $before } → { $after } greenlines
    }
export-stats-changed-removed =
    { $objects ->
        [one] { $objects } object changed
       *[other] { $objects } objects changed
    }  ·  { $after ->
        [one] { $before } → { $after } greenline
       *[other] { $before } → { $after } greenlines
    } ({ $removed } redundant removed)
# How each hit found its sample: matched, fallback, muted, empty or orphaned.
export-stats-matching = { $matched } matched  ·  { $fallback } fallback  ·  { $muted } muted  ·  { $empty } empty  ·  { $orphaned } orphaned
export-stats-sliders =
    { $ticks ->
        [one] { $ticks } custom tick
       *[other] { $ticks } custom ticks
    }  ·  { $bodies ->
        [one] { $bodies } slider body override
       *[other] { $bodies } slider body overrides
    }
export-hide-comparison = Hide comparison
export-compare = Compare .osu
export-generated-samples = Generated samples ({ $count })
export-skin-samples = This export uses skin samples.
# $content describes the sample's sources; $bytes is its size.
export-sample-size =
    { $bytes ->
        [one] { $content }  ·  { $bytes } byte
       *[other] { $content }  ·  { $bytes } bytes
    }
# $ms is a duration with one decimal, such as 12.5.
export-issue-too-short = Too short ({ $ms } ms)
export-issue-late-peak = Late impact ({ $ms } ms)
export-issue-silent-not-blank = Silent sample is longer than 44 bytes
export-issue-too-small =
    { $bytes ->
        [one] Under 1 KB ({ $bytes } byte): osu! plays it as silence
       *[other] Under 1 KB ({ $bytes } bytes): osu! plays it as silence
    }
export-fix-trimmed = Trimmed { $ms } ms of leading silence
export-fix-padded = Padded to { $ms } ms
export-stale-files = Remove previous generated files ({ $count })
export-taken-over = Back up existing mapset samples ({ $count })

### Export options

export-where = Where to write
export-mode-direct = Into the mapset
export-mode-direct-help = Updates every included difficulty in place. Each changed file is backed up first.
export-mode-copies = Hitsound-only copies
export-mode-copies-help = Writes separate .osu files and samples into the project folder. The mapset is not touched.
export-base-only = Base hitsounds only
export-base-only-help-direct = Writes a standalone circle-based base hitsound difficulty into the mapset for Mapping Tools' Hitsound Copier. Untick every difficulty below to write it alone.
export-base-only-help-copies = Writes a standalone circle-based base hitsound difficulty into the export folder for Mapping Tools' Hitsound Copier. Untick every difficulty below to write it alone.
export-what = What to export
export-no-difficulties = This project has no difficulties yet.
export-file-missing = { $difficulty } (file missing)
export-what-help = Difficulties left out are not touched and keep their hitsounds. The same switch is in each difficulty's Rules.
export-advanced = Advanced options
export-sample-files = Sample files
# A sample made from one source.
export-format-single = Single
# A sample that combines several sources.
export-format-mixed = Mixed
export-format-help = Single: a sample made from one source. Same as source copies it as it is when it is a WAV or OGG at full volume. Mixed: a sample that combines several sources. Silent samples are always the 44-byte WAV.
export-ogg-help = OGG files are checked after encoding: the decoded audio must keep its length and timing.
export-format-source = Same as source
export-format-wav16 = WAV 16-bit
export-format-wav-float = WAV 32-bit float
export-format-ogg = OGG Vorbis
export-indices = Sample indices
export-start-at = Start at
export-ticks-start-at = Ticks start at
export-indices-help = The first custom sample index used for hits, and the first one used for custom slider ticks.
export-allow-growth = Allow new indices when needed
export-mixing = Mixing
# Followed by a time in ms.
export-group-within = Group within
export-group-help = Hits closer together than this are mixed into one sample.
export-lone-difficulty-set = Skin hitnormal of the difficulty's set
export-lone-additions-set = Skin hitnormal of the additions' set
export-lone-skin-soft = Skin soft-hitnormal
export-lone-skin-normal = Skin normal-hitnormal
export-lone-skin-drum = Skin drum-hitnormal
export-lone-silent = Silent
export-checks = Checks and cleanup
export-auto-fix = Fix short samples and leading silence
export-slider-sounds = Slider sounds
export-slider-sounds-help = Default slide, whistle and tick sounds at custom indices.
export-remove-greenlines = Remove greenlines that change nothing
export-remove-greenlines-hint = Includes the mapper's own. SV, kiai and every sound stay the same.
export-take-over = Replace existing mapset samples (backed up)
# A button that opens Project settings.
export-configure = Configure…
export-configure-hint = Open Project settings
export-slider-skin-defaults = Skin defaults
export-slider-skin = skin
export-slider-silent = silent
export-slider-custom = custom
export-slider-slide = Slide
export-slider-whistle = Whistle
export-slider-tick = Tick
# $sound is Slide, Whistle or Tick; $sample is skin, silent or a file name.
export-slider-part = { $sound }: { $sample }
# $sound is Slide, Whistle or Tick; $sample is skin, silent or a file name;
# "+per-set" means some sample sets override it.
export-slider-part-per-set = { $sound }: { $sample } (+per-set)

## The one-line summary under the closed Advanced options header, joined with " · "

export-summary-defaults = Using defaults
export-summary-start-index = start index { $index }
export-summary-ticks-from = ticks from { $index }
export-summary-no-new-indices = no new indices
export-summary-group-within = group within { $ms } ms
export-summary-slider-sounds = custom slider sounds
export-summary-auto-fix-off = auto-fix off
export-summary-keeps-greenlines = keeps redundant greenlines
export-summary-replaces-samples = replaces mapset samples

## The write button (§5.7)

export-write-direct =
    { $count ->
        [one] Back up and write { $count } difficulty
       *[other] Back up and write { $count } difficulties
    }
export-write-copies =
    { $count ->
        [one] Write { $count } hitsound-only copy
       *[other] Write { $count } hitsound-only copies
    }
export-write-base-only = Write the base hitsound difficulty
export-write-direct-with-base =
    { $count ->
        [one] Back up and write { $count } difficulty and the base hitsound difficulty
       *[other] Back up and write { $count } difficulties and the base hitsound difficulty
    }
export-write-copies-with-base =
    { $count ->
        [one] Write { $count } hitsound-only copy and the base hitsound difficulty
       *[other] Write { $count } hitsound-only copies and the base hitsound difficulty
    }

## Changed lines and the finished export

# $difficulty is the difficulty's name.
export-changed-lines = Changed lines · { $difficulty }
export-no-changed-lines = The difficulty has no changed lines.
export-complete = Export complete
export-complete-counts =
    { $diffs ->
        [one] { $diffs } difficulty written
       *[other] { $diffs } difficulties written
    }  ·  { $samples ->
        [one] { $samples } sample written
       *[other] { $samples } samples written
    }  ·  { $removed ->
        [one] { $removed } file removed
       *[other] { $removed } files removed
    }
export-output-folder = Output folder
export-open-output = Open output folder
export-backup-folder = Backup folder
export-restore-this = Restore this backup…
# F5 reloads the song list at osu!stable's song select.
export-reload-hint = If osu!stable is open, press F5 at song select to reload the mapset.

## Backups (D-149)

export-backups = Backups
export-backups-count = Backups ({ $count })
export-backups-empty = Direct exports back up every changed file before writing, so you can restore them here.
export-older-backups = Older backups ({ $count })
export-restore = Restore…
export-restore-hint = Restore these backed-up files into the mapset
# $files is a summary of what the backup holds: export-difficulties and/or
# export-samples joined with " · ", such as "3 difficulties · 2 samples".
export-restore-confirm = Restore { $files } into the mapset and remove files from later exports? Current files are backed up first.
export-restore-backup = Restore backup
# The last line of a list of files, for the ones not listed.
export-backup-more = … and { $count } more
export-time-unknown = Unknown time
export-time-just-now = just now
# Short ages: 5m ago, 3h ago, 2d ago.
export-time-minutes = { $count }m ago
export-time-hours = { $count }h ago
export-time-days = { $count }d ago

## Updates (D-84, D-128): App settings status line and the dialog shown after closing

update-status-idle = Not checked yet.
update-status-checking = Checking for updates…
# $version is a version number such as 1.2.0.
update-status-up-to-date = hitsounds-rs { $version } is the latest version.
# $percent is a whole number from 0 to 100.
update-status-downloading = Downloading hitsounds-rs { $version }… { $percent } %
update-status-ready = hitsounds-rs { $version } is downloaded and installs when you close the app.
update-status-available = hitsounds-rs { $version } is out. Get it from the releases page.
# $error is one of the update-error-* or update-unavailable-* sentences.
update-status-failed = The last check failed. { $error }
update-unavailable-source = Builds made from source don't update themselves.
update-unavailable-folder = hitsounds-rs could not find its own folder.
update-unavailable-read-only = hitsounds-rs can't write to its folder, so get new versions from the releases page.
update-unavailable-download-folder = No local app data folder is available for downloads.
update-error-start = The update check could not start.
update-error-rate-limited = GitHub is limiting requests from this network. Try again later.
update-error-not-found = The releases page could not be found.
# $detail is the system's own error text, untranslated.
update-error-unreachable = Could not reach GitHub ({ $detail }).
# A failure only the system describes; $detail is its untranslated text.
update-error-other = { $detail }
update-error-not-github = The release file is not on GitHub Releases.
update-error-too-large = The release file is unexpectedly large.
update-error-unlisted = The release's signed checksum list doesn't name its file.
update-error-digest = GitHub's checksum of the release file doesn't match the signed one.
update-error-folder = Could not create the download folder: { $detail }
update-error-unsigned = The release isn't signed, so it wasn't downloaded.
update-error-signature = The release's signature doesn't match, so it wasn't downloaded.
update-error-key = The update key is unreadable.
update-error-download = The download failed: { $detail }
update-error-checksum = The downloaded file did not match its checksum, so it was discarded.
# The errors below follow "could not be installed:", so they start in lower case.
update-error-open = the downloaded update can't be opened ({ $detail }).
update-error-changed = the downloaded update changed since it was checked, so it was discarded.
# $detail is the program's file name, hitsounds-rs.exe.
update-error-archive-no-exe = the archive has no { $detail }.
update-error-archive-unreadable = the archive is unreadable ({ $detail }).
update-error-archive-folders = the archive has folders, which the portable build never has.
update-error-archive-name = the archive has a file with an unsafe name.
update-error-archive-twice = the archive has the same file twice.
update-error-archive-too-large = the archive unpacks to more than any release does.
update-error-not-put-back = some files could not be put back: { $detail }. Remove ".old" from the end of their names in the hitsounds-rs folder.
# Title of the Windows dialog shown after the window has closed.
update-exit-title = hitsounds-rs update
update-exit-waiting = hitsounds-rs { $version } will install when every hitsounds-rs window is closed.
update-exit-failed = hitsounds-rs { $version } could not be installed: { $error }
update-exit-retry = hitsounds-rs will try again the next time it closes.
update-exit-not-started = hitsounds-rs { $version } is installed, but could not be started: { $error }

## Crash and startup dialogs (D-75). crash.log itself stays in English.

crash-title = hitsounds-rs crashed
crash-ending = hitsounds-rs ran into a bug and has to close.
crash-ending-dev = hitsounds-rs ran into a bug. This dev build keeps running, but may misbehave.
# $path is the full path of crash.log.
crash-details = The details are in { $path }. Include that file when you report this.
# A Yes / No question; Yes opens File Explorer at crash.log.
crash-show-in-explorer = Show it in File Explorer?
crash-no-log = The crash log could not be written.
startup-error-title = hitsounds-rs could not start

## Shared list formatting

# Joins the items of a list, such as channel names or index numbers. Keep the quotes:
# they hold the trailing space.
list-separator = {", "}

## Warnings dialog: project, mapset and App settings warnings (D-48). $detail is an
## operating system or decoder error and stays as it is.

notice-skipped-mode = Skipped { $file } (only standard and catch are supported).
notice-diff-unreadable = Could not read { $file }: { $detail }
# $difficulty and $reference are difficulty names; redlines are uninherited timing points.
notice-different-timing = { $difficulty } has different timing. The base layer uses { $reference }'s redlines.
notice-different-audio = { $difficulty } uses a different audio file. Monitoring uses { $reference }'s song.
notice-audio-output = No sound: { $detail }. Reopen the project to try again.
notice-no-audio-filename = The reference difficulty has no readable AudioFilename. Hitsound preview can play on its own.
notice-song-failed = Song: { $detail }
notice-stem-failed = Stem: { $detail }
notice-length-differs = The song and stem differ in length by { $ms } ms. Check that the stem is aligned.
notice-live-sync = Live sync unavailable: { $detail }. Use Refresh mapset to rescan.
notice-stem-song-changed = The song changed since the drum stem was separated from it. Separate it again in Project settings.
notice-stem-drifted = The drum stem is not the song's length: an older build decoded the song with frames missing, so the stem drifts from it. Separate it again in Project settings.
notice-missing-diff = { $difficulty } is missing or unreadable. Refresh after restoring it, or remove it from the project on its Difficulty panel or the Export page.
notice-unavailable-keys =
    { $count ->
        [one] { $channel }: { $count } note needs keys the kit folder no longer has. Choose the kit again from the channel menu.
       *[other] { $channel }: { $count } notes need keys the kit folder no longer has. Choose the kit again from the channel menu.
    }
notice-untrusted-link = { $path } is on a network location you haven't chosen in hitsounds-rs, so it wasn't opened. Choose it again to use it.
# $name is a linked MIDI file's name.
notice-link-missing = { $name } is missing. Its link is kept; Unlink it in the File menu if it's gone for good.
notice-link-failed = { $detail }. It's tried again when the file changes.
notice-settings-reset = App settings were unreadable and have been reset: { $detail }
notice-settings-unreadable = App settings could not be read: { $detail }
notice-schema-not-saved = Export succeeded. The index schema still needs to be saved: { $detail }

## Export review: problems that block an export and warnings that don't (D-48).
## $file is a file name and $time a song position in milliseconds.

notice-export-project-inside = the project folder must be outside the mapset
notice-export-nothing-enabled = no difficulty is enabled for export
notice-export-mapset-unreadable = cannot read the mapset folder { $dir }: { $detail }
notice-export-not-a-difficulty = { $file } is not a readable difficulty in the mapset
notice-export-not-utf8 = { $file }: not valid UTF-8
notice-export-no-header = { $file }: missing osu! file format header
notice-export-unsupported-mode = { $file }: only osu!standard and catch difficulties can be exported (D-04)
notice-export-needs-v14 = { $file }: slider body overrides require the v14 beatmap format
notice-export-file-failed = { $file }: { $detail }
notice-export-base-no-hits = the base layer has no hits, so there is no hitsound difficulty to write
notice-export-base-foreign = { $file } already exists in the mapset and was not written by hitsounds-rs. Rename or remove it to write the base hitsound difficulty
notice-export-no-base-template = the mapset has no readable difficulty to base the hitsound difficulty on
notice-export-read-back = { $file }: the written difficulty could not be read back
notice-export-slider-interference = { $file }: slider changes interfere with the hit at { $time } ms
notice-export-verification-failed = { $file }: verification failed at { $time } ms: the written hit does not resolve to the intended sounds
notice-export-more-failures =
    { $count ->
        [one] { $file }: ...and { $count } more verification failure
       *[other] { $file }: ...and { $count } more verification failures
    }
notice-export-timing-conflict = { $file }: neighboring timing changes conflict at { $time } ms
notice-export-tick-mismatch = { $file }: custom tick at { $time } ms did not resolve to its assigned sample
# $reason is a technical trace of what played instead; it stays in English.
notice-export-body-mismatch = { $file }: custom slider body at { $time } ms did not resolve to its assigned sample ({ $reason })
notice-export-foreign-sample = { $file } already exists in the mapset and was not written by hitsounds-rs
notice-export-manifest-read = could not read { $path }: { $detail }
notice-export-manifest-invalid = export manifest { $path } is unreadable: { $detail }
notice-export-usage-unknown = Could not read { $file } to determine sample usage. Existing indices are preserved.
notice-export-bodies-need-direct = { $file }: hitsound-only circles carry edge and tick hitsounds. Slider body settings apply to direct export.
notice-export-take-over = taking over the mapset's sample files can change difficulties that are not enabled for export
# $indices lists the custom sample index numbers already in use, such as 1, 2, 5.
notice-export-foreign-hitsounds =
    { $count ->
        [one] the mapset has { $count } hitsound file hitsounds-rs did not write; its index numbers ({ $indices }) are avoided. Files no difficulty uses any more must be removed before ranking, or turn on "take over existing sample files"
       *[other] the mapset has { $count } hitsound files hitsounds-rs did not write; their index numbers ({ $indices }) are avoided. Files no difficulty uses any more must be removed before ranking, or turn on "take over existing sample files"
    }
# RC is the osu! Ranking Criteria.
notice-export-late-peaks =
    { $count ->
        [one] { $count } sample file reaches its impact later than 5 ms (RC): { $files }
       *[other] { $count } sample files reach their impact later than 5 ms (RC): { $files }
    }
notice-export-silent-keys =
    { $count ->
        [one] { $channel }: { $count } note on keys its kit has no sample for makes no sound
       *[other] { $channel }: { $count } notes on keys its kit has no sample for make no sound
    }
notice-export-silent-no-kit =
    { $count ->
        [one] { $channel }: { $count } note with no kit or SoundFont chosen makes no sound
       *[other] { $channel }: { $count } notes with no kit or SoundFont chosen make no sound
    }

## What a rendered sample file is a mix of, in the export review's sample list

# A silent part of a sample file.
notice-source-silence = silence
# $file is an osu! default sample name from the skin, such as soft-hitnormal.
notice-source-skin = skin { $file }
# A source mixed in at a reduced volume, such as "kick.wav 50%".
notice-source-gain = { $source } { $gain }%
notice-source-copied = { $content } (source file copied as is)
notice-pattern-needs-hits = Select hits of sample channels on the Base layer first
notice-pattern-needs-base = Patterns live on the Base layer. Switch to Base first

## Editor workspace: docked panels (D-61) and pointer tools (D-62, D-86)

panel-browser = Browser
panel-channel = Channel settings
panel-review = Difficulty review
panel-mixer = Mixer
panel-piano = Piano roll
# Short panel names on the toolbar's panel switches.
panel-short-browser = Browser
panel-short-channel = Channel
panel-short-review = Review
panel-short-mixer = Mixer
panel-short-piano = Piano
panel-summary-browser = Browser: find and preview samples, then drag them onto channels
panel-summary-channel = Channel settings: sample, osu! hitsound, volume and colour
panel-summary-review = Difficulty review: issues, rules and changes for one difficulty
panel-summary-mixer = Mixer: a volume fader for every channel
panel-summary-piano = Piano roll: draw and edit an instrument channel's notes
# The timeline's pointer tools.
tool-select = Select
tool-draw = Draw
tool-paint = Paint
tool-delete = Delete
tool-summary-select = Select: drag a box around hits, then move, copy or delete them
tool-summary-draw = Draw: click to place a hit, drag a hit to move it
tool-summary-paint = Paint: drag to place a hit on every snap step
tool-summary-delete = Delete: click or drag across hits to delete them
# The kinds of osu! hit object edge a hit can play on.
edge-circle = Circle
edge-slider-head = Slider head
edge-slider-repeat = Slider repeat
edge-slider-end = Slider end
edge-spinner-end = Spinner end

## Key names in the hint bar. Each pairs a gesture with what it does.

key-click = Click
key-double-click = Double-click
key-right-click = Right-click
key-drag = Drag
key-wheel = Wheel
key-alt-wheel = { $alt }+Wheel
key-ctrl-wheel = { $ctrl }+Wheel
key-ctrl-click = { $ctrl }+Click
key-shift-drag = { $shift }+Drag
key-alt-click = { $alt }+Click
key-paste = { $paste }
key-find = { $find }
key-click-or-drag = Click or drag
key-drag-across = Drag across
key-release = Release
key-drop-sample = Drop sample
# The Delete pointer tool, used as a gesture.
key-delete-tool = Delete tool

## Editor toolbar, transport, timecode (D-159) and layer strip (D-50)

editor-paste-needs-folder = Add a sample folder first, then paste files into it
editor-paste-pick-folder = Click a folder in the Browser first, then paste
editor-rescan = Rescan the sample folders
editor-add-folder = Add a sample folder
editor-drop-where = Drop samples on a sample channel, on Add channel, on a slider body, or on a Browser folder
editor-speed = Speed
editor-speed-hint = Playback speed. Slow down to place hits by ear
editor-snap = Snap
editor-snap-hint = Beat snap divisor: how many steps each beat is split into
editor-undo = Undo
editor-redo = Redo
editor-export = Export
editor-export-hint = Review what will be written to the mapset, then export
editor-hide-panel = Hide this panel
editor-play = Play
editor-pause = Pause
editor-stop = Stop
editor-stop-hint = Stop and return to the start
editor-jump = Jump to a time
editor-timecode-hint = Song position in minutes:seconds, then bar:beat
editor-timecode-wheel = Step by snap on the timeline
editor-timecode-click = Jump to timestamp
# Example inputs for the time box; keep the numbers and the b (bar) prefix.
editor-jump-placeholder = 01:23.456 or b34:2
editor-jump-invalid = That isn't a time. Try 01:23.456, 00:11:272, 11272 or b34:2
# Before the layer tabs: which layer edits go to.
editor-editing = Editing
editor-next-issue = Jump to the next issue
editor-previous-issue = Jump to the previous issue
editor-to-review = { $count } to review
editor-nothing-to-review = Nothing to review
editor-changes-apply-to = Changes here apply to { $difficulty } only
editor-base-plays-everywhere = Hits on the base layer play in every difficulty
# The base layer's tab: hits shared by every difficulty.
editor-base = Base
editor-base-hint = Base layer: the hitsounds shared by every difficulty
editor-diff-missing = { $difficulty }: Its .osu file is missing from the mapset folder
editor-diff-left-out = { $difficulty }: Left out of export
editor-diff-nothing-left = { $difficulty }: Nothing left to review
editor-diff-still-to-review = { $difficulty }: Objects or hits still to review
editor-diff-not-checked = { $difficulty }: Not checked yet
editor-diff-click = Review and edit this difficulty only

## SoundFont preset picker (D-100): what the chosen preset is for

presets-for-channel = for { $channel }
presets-for-this-channel = for this channel
presets-for-new-channel = for a new instrument channel
presets-for-midi-track = for this MIDI track

## Timeline (D-61): hint bar actions. Each follows a gesture such as Click or Drag.

canvas-do-add-point = Add point
canvas-do-add-sound = Add a hit or slider sound
canvas-do-add-to-selection = Add to selection
canvas-do-body-sound = Slider body sound
canvas-do-change-snap = Change snap
canvas-do-choose-slide-or-whistle = Choose Slide or Whistle
canvas-do-delete = Delete
canvas-do-delete-hits = Delete hits
canvas-do-delete-moments = Delete moments
canvas-do-delete-point = Delete point
canvas-do-move = Move
canvas-do-move-point = Move point
canvas-do-move-view = Move the view
canvas-do-multi-select = Multi-select
canvas-do-open-piano = Open piano roll
canvas-do-paint = Paint hits on every snap step
canvas-do-place-hit = Place hit
canvas-do-ramp-or-step = Ramp or step
canvas-do-seek = Seek
canvas-do-select = Select
canvas-do-select-and-seek = Select and seek
canvas-do-select-bodies = Select slider bodies
canvas-do-select-body = Select slider body
canvas-do-select-hits = Select hits
canvas-do-select-moments = Select moments
canvas-do-slide-or-whistle = Slide or whistle
canvas-do-step-by-snap = Step by snap
canvas-do-type-value = Type value
canvas-do-zoom = Zoom
canvas-do-expand-group = Expand the group

## Timeline readouts, notices and the slider body drop choice (D-147)

canvas-song-overview = Song overview
canvas-guide-hint = Guide: another difficulty's objects, read-only
canvas-below-last-channel = Below the last channel
# $hover is the readout of what is under the pointer.
canvas-notes-in-piano-roll = { $hover }  ·  Notes are drawn in the piano roll
# $time is a song position such as 01:23.456.
canvas-volume-at = Volume { $volume }% at { $time }
canvas-bookmark-at = Bookmark at { $time }  ·  Click to seek
canvas-guide-object = { $time }  ·  { $object } from { $difficulty }  ·  Click to seek
# $object is an edge name such as Slider head.
canvas-object-at = { $object } at { $time }
edge-slider-tick = Slider tick
# What plays on a slider body, in the hover readout.
canvas-body-skin = skin
canvas-body-silent = silent
canvas-body-file = file
canvas-body-default = default
canvas-body-file-gain = { $file } { $volume }%
# $set is an osu! sample set name (Normal, Soft, Drum); slide and whistle are osu! terms.
canvas-body-slide = { $set } slide: { $slide }
canvas-body-slide-whistle = { $set } slide: { $slide }, whistle: { $whistle }
canvas-slider-body = Slider body at { $time } ({ $duration } ms)
canvas-slider-body-sounds = Slider body at { $time } ({ $duration } ms)  ·  { $sounds }
canvas-hit-at = { $channel } at { $time }
# $merge says which sample set a merged hit plays in (D-134).
canvas-hit-at-merged = { $channel } at { $time }  ·  { $merge }
canvas-stacked-mix = mixed into { $channel }
canvas-stacked-drop = skipped under { $channel }
canvas-no-bookmarks = No bookmarks in this map
# Put on the clipboard when hits are copied.
canvas-hits-copied =
    { $count ->
        [one] hitsounds-rs: { $count } hit copied
       *[other] hitsounds-rs: { $count } hits copied
    }
# Screen reader name of the timeline surface.
canvas-editing-timeline = Editing timeline
canvas-place-hit-here = Place hit here
canvas-make-pattern = Make pattern from selection
canvas-make-pattern-hint = Turn the selected hits into a reusable pattern clip. Editing the pattern updates every copy.
# A dragged file with no name.
canvas-sample = sample
canvas-drop-on-body = Drop { $file } on slider body at { $time }
canvas-drop-audio-on-body = Drop audio on slider body at { $time }
canvas-drop-audio-kinds = Drop a WAV, OGG, MP3 or FLAC file onto a slider body
canvas-set-file-as =
    { $count ->
        [one] Set { $file } on slider as:
       *[other] Set { $file } on { $count } sliders as:
    }
# The slider body sounds a dropped file can become.
canvas-slide = Slide
canvas-whistle = Whistle
canvas-cancel = Cancel

## Empty timeline card (D-155)

canvas-start-title = Start building hitsounds
canvas-start-detail = Starter channels use your skin samples until you drop your own samples onto them.
canvas-add-starter-kit = Add starter drum kit
# The starter kit's channel names stay in English in every language.
canvas-add-starter-kit-hint = Add four channels, Kick, Snare, Hat and Finish, in one step
canvas-add-blank-channel = Add blank channel
canvas-add-blank-channel-hint = Add one empty sample channel
canvas-import-hitsounds = Import hitsounds…
canvas-import-hitsounds-hint = Take the hitsounds of an existing difficulty apart into channels
canvas-import-midi = Import MIDI…
canvas-import-midi-hint = Turn a MIDI file into channels and hits

## Difficulty review issue kinds (D-99, D-125, D-134)

issue-empty = Empty
issue-fallback = Fallback
issue-orphaned = Orphaned
issue-tick = Custom tick
issue-missing-key = No sample for this key
issue-cut-short = Cut short
issue-sets-merged = Sets merged
# Stands in for a channel whose name is unknown.
issue-a-channel = A channel
# $set is an osu! sample set in lower case (normal, soft or drum); $channel names the
# highest channel playing.
issue-merge-note = Plays in the { $set } set here, under { $channel }
# One merged channel and its osu! sample file, such as "Kick (soft-hitnormal)".
issue-merged-channel = { $channel } ({ $file })
# $channels lists the merged channels; $winner is the highest channel playing; $kind is
# "additions" or "hitnormals".
issue-merge-detail =
    { $count ->
        [one] { $channels } is mixed into the { $set } set, because { $winner } is the highest channel playing { $kind ->
                [additions] additions
               *[hitnormals] hitnormals
            } here. Players who ignore beatmap hitsounds hear the { $set } skin sound.
       *[other] { $channels } are mixed into the { $set } set, because { $winner } is the highest channel playing { $kind ->
                [additions] additions
               *[hitnormals] hitnormals
            } here. Players who ignore beatmap hitsounds hear the { $set } skin sound.
    }

## Right dock tabs (D-61)

inspector-tab-channel = Channel
inspector-tab-difficulty = Difficulty
inspector-tab-midi = MIDI import
inspector-tab-midi-hint = MIDI import: line the file up with the song, map its sounds, then import
# The hitsound import tab (design.md §13.5).
inspector-tab-import = Import
inspector-tab-import-hint = Hitsound import: check each sound's slot and order, then import
inspector-no-channel = No channel selected
inspector-no-channel-detail = A channel is one sound: a sample and the osu! hitsound it becomes. Add one, then click steps on its row to place hits.
inspector-add-channel = Add channel

## Difficulty review (D-158)

review-included = Included in export
review-left-out = Left out of export
review-osu-missing = This difficulty's .osu file is missing. Restore it, then use Tools, Refresh from mapset.
review-how-base-lands = How the base layer lands here
# Counts of how the base layer's hits land on this difficulty's objects.
review-matched = Matched
review-matched-hint = Objects with a hit from the base layer or this difficulty
review-empty = Empty
review-empty-hint = Objects with no hitsound. They play the default hitnormal
review-fallback = Fallback
review-fallback-hint = Objects with no hit that are filled by the fallback channel
review-orphaned = Orphaned
review-orphaned-hint = Hits with no object under them in this difficulty. They are not exported
review-muted-ends = Muted ends
review-muted-ends-hint = Slider ends silenced by the slider end rule below
review-custom-ticks = Custom ticks
review-custom-ticks-hint = Slider ticks that get their own sample
# Screen reader name of a count row that filters the issue list.
review-filter-to = Filter issues to { $kind }
# $what is one of the count rows' explanations above.
review-stat-none = { $what }. No issues of this kind
review-stat-filter = { $what }. Click to filter issues below
review-stat-clear = { $what }. Click to filter issues below (click again to clear)
# Section title with the number of open issues; two spaces before the count.
review-issues = Issues  { $count }
review-nothing-left = Nothing left to review in this difficulty.
review-issues-help = Objects and hits that still need a decision. Click one to jump to it.
# Buttons that step through the issue list.
review-previous = Previous
review-next = Next
review-all-kinds = All kinds
review-no-issues-of-kind = No issues of this kind.
review-selected-object = Selected object
review-selected-object-help = Right-click it in the Objects lane to add a hit there.
review-rules = Rules for this difficulty
# Section title with the number of overrides; two spaces before the count.
review-changes = Changes from the base layer  { $count }
review-no-changes = None yet. Place, move or delete hits while this difficulty is open and they are listed here.
review-jump-to-change = Jump to this change
review-undo-change = Undo this change for the difficulty
review-on-base = You are on the base layer
review-on-base-detail = Hits on the base layer play in every difficulty, wherever that difficulty has an object. Open a difficulty to see how they land, fix what is missing and make changes for that difficulty only.
review-no-difficulties = This mapset has no difficulties yet.
# Badges beside each difficulty on the base layer's Difficulty tab.
review-badge-missing = Missing
review-remove-difficulty = Remove from project. Its rules and settings go with it; undo brings them back.
review-remove-this-difficulty = Remove from project
review-badge-clear = Clear
review-badge-issues =
    { $count ->
        [one] { $count } issue
       *[other] { $count } issues
    }
review-badge-not-checked = Not checked

## Channel settings (D-61, D-99, D-100, D-107, D-112)

channel-hitsound-in-osu = Hitsound in osu!
# $file is the osu! sample file the channel exports as, such as soft-hitclap.
channel-exports-as = Exports as { $file }. Rows are sample sets, columns are sounds.
channel-when-stacked = On shared hits
channel-stacked-keep = Keep
channel-stacked-drop = Drop
channel-stacked-mix = Mix in
channel-stacked-keep-hint = Keep: play as its own hitsound, in the set of the highest channel of its kind
channel-stacked-drop-hint = Drop: skip this channel when a higher row plays at the same time
channel-stacked-mix-hint = Mix in: bake into the highest channel's sample (no extra whistle or clap)
channel-stacked-keep-help = Where a higher channel plays too, this one still adds its own hitsound, in the set of the highest channel of its kind. Alone, it plays { $file }.
channel-stacked-drop-help = Where a higher channel plays too, this one is left out. Alone, it plays { $file }.
channel-stacked-mix-help = Where a higher channel plays too, its sound is baked into the highest channel's custom sample and it sets no hitsound of its own, so players with beatmap hitsounds off don't hear a stray skin whistle or clap. It may add custom indices. Alone, it plays { $file }.
channel-stacked-top = Nothing sits above the top channel, so it always plays its own slot. Move it down to give it a rule.
channel-level = Level
channel-volume = Volume
channel-level-curve-add = Volume curve
channel-level-curve-edit = Edit volume curve
channel-level-curve-hide = Done
channel-level-curve-hint = Show this channel's volume curve on the Hit volume lane: its share of every mix, in percent of its volume
channel-level-curve-remove = Remove the volume curve, so the channel plays at its volume throughout
channel-level-curve-help = Add points on the lane as on Hit volume. The volume curve changes this channel's share inside mixes, and each new mix can need another custom index. The greenline volume still follows Hit volume.
channel-listening = Listening
channel-mute = Mute
channel-solo = Solo
channel-listening-help = Mute and solo only change what you hear. A muted channel is still exported.
channel-appearance = Appearance
channel-name = Name
channel-colour = Colour
channel-delete = Delete channel
channel-delete-hint = Remove this channel and all of its hits. Undo brings it back
channel-sample = Sample
# What the channel's sample is.
channel-plays = Plays
channel-skin-sample-hint = The sample from your skin folder
channel-preview = Preview
channel-preview-hint = Play this channel's sample once
channel-choose-file = Choose file…
channel-choose-file-hint = Pick an audio file. You can also drag one from the browser onto the channel
channel-use-skin = Use skin sample
channel-use-skin-hint = Drop the custom file and play the skin's sample for the slot below
channel-sound = Sound
channel-no-sound = No sound yet. Choose a keysound kit, drag one from the Browser onto this channel, or pick a SoundFont preset.
channel-missing-keys =
    { $count ->
        [one] { $count } note is on a key this sound has no sample for. It makes no sound.
       *[other] { $count } notes are on keys this sound has no sample for. They make no sound.
    }
channel-change-kit = Change kit
# A keysound kit: a folder of samples, one per key.
channel-kit = Kit
channel-soundfont-preset = SoundFont preset
channel-keys = Keys
channel-keys-count =
    { $count ->
        [one] { $count } key
       *[other] { $count } keys
    }
# $lengths is how many note-length variants the kit has.
channel-keys-lengths =
    { $count ->
        [one] { $count } key
       *[other] { $count } keys
    } · { $lengths } lengths
channel-middle-c = Middle C
channel-play-middle-c = Play middle C (MIDI 60) with this kit
# $note is a note name such as C4; $key its MIDI number.
channel-play-nearest-c = This kit has no middle C here. Play { $note } (MIDI { $key }), its nearest
channel-no-keys = This kit has no keys under this setting
channel-middle-c-help = The name this kit's files give middle C. 88 keys from A1 to C9 is C5 (FL Studio), A0 to C8 is C4. Changing it moves the kit's files by octaves; your notes stay on their keys.
channel-midi-numbered = Files are named by MIDI number, so there's no middle C to set.
channel-by-note-length = By note length
# A kit's length variant, such as "short (250 ms)".
channel-variant = { $variant } ({ $length } ms)
channel-length = Length
channel-by-note-length-help = By note length plays the shortest variant at least as long as each note, or the longest.
channel-cut-at-end = Cut at note end
channel-cut-at-end-on = Each note stops at its length, rounded up to 125, 250, 500, 1000, 2000 or 4000 ms, with a short fade. Notes held longer, or longer than the sample, play it whole.
channel-cut-at-end-off = Each note plays its sample to the end, however long it's held, as osu! plays any hitsound.
channel-soundfont = SoundFont
channel-preset = Preset
channel-preset-hint = Choose another preset of this SoundFont
channel-soundfont-not-listed = Add this SoundFont in App settings to choose another of its presets.
channel-render-velocity = Render velocity
channel-render-velocity-help = Every note is rendered at this velocity. A note's own velocity sets its hit volume instead, so it never counts twice.
channel-pick-colour = Pick any colour
channel-index-cost =
    { $change ->
        [more] { $count ->
            [one] +1 custom index ({ $from } → { $to })
           *[other] +{ $count } custom indices ({ $from } → { $to })
        }
        [fewer] { $count ->
            [one] −1 custom index ({ $from } → { $to })
           *[other] −{ $count } custom indices ({ $from } → { $to })
        }
       *[same] No extra custom indices ({ $to })
    }

## Difficulty review: rules for one difficulty

rules-export = Export
rules-include = Include this difficulty
rules-match-within = Match within
rules-match-within-help = How far a hit may sit from an object and still count as landing on it.
rules-empty-objects = Empty objects
rules-project-fallback = Project fallback
rules-empty-objects-help = The channel that fills objects no hit lands on. The project fallback is set in File, Project settings.
rules-slider-ticks = Slider ticks
# Leave hits on slider ticks alone.
rules-ticks-leave = Leave
rules-ticks-leave-hint = Hits on slider ticks are ignored in this difficulty
rules-ticks-custom = Custom sound
rules-ticks-custom-hint = Hits on slider ticks become custom slidertick samples
rules-slider-ends = Slider ends
rules-mute-ends = Mute ends without a hit
rules-mute-ends-help = A slider end is muted when it has no hit and sits on one of the chosen snaps.
rules-shortest-slider = Shortest slider
# After a number of beats. Keep the quotes: they hold the leading space.
rules-beats-suffix = {" beats"}
rules-spinners = Spinners
rules-mute-spinners = Mute spinner ends too
rules-snaps-to-test = Snaps to test
rules-snaps-invalid = Enter snap divisors separated by commas, such as 1, 2, 4.
rules-snaps-help = Snap divisors in the order they are tried. The first one an end sits on decides.
rules-mute-on = Mute on
rules-muted-set = Muted set
rules-muted-index = Muted index
# Turns on a custom sample index for muted ends.
rules-set-index = Set
rules-muted-volume = Muted volume
rules-ends-muted-now =
    { $count ->
        [one] { $count } end muted right now
       *[other] { $count } ends muted right now
    }

## Difficulty review: Selected slider body (D-144, D-147, D-148)

body-mixed = Mixed
body-project-default = Project default
body-skin-default = Skin default
body-silent-blank = Silent (blank)
body-custom-file = Custom file
# Where a slider body's sample comes from.
body-from-override = override
body-from-project-default = project default
body-from-mapset = mapset
# $from is one of the three sources above.
body-silent-from = Silent ({ $from })
body-file-from = { $file } ({ $from })
body-file-gain-from = { $file } { $volume }% ({ $from })
body-selected-one = Selected slider body · { $time }
body-selected-many = Selected slider bodies ({ $count })
body-play-slide = Play slide sample
body-play-whistle = Play whistle sample
# $set is an osu! sample set name; $sample what plays.
body-set-sample = { $set } · { $sample }
body-whistle-sample = Whistle · { $sample }
# Counts in a summary of several selected slider bodies.
body-count-custom = { $count } custom
body-count-silent = { $count } silent
body-count-whistle = { $count } whistle
# The Auto sample set, and the set it resolves to here.
body-auto-set = Auto ({ $set })
body-sample-set = Sample set
body-whistle = Whistle
body-play-whistle-check = Play sliderwhistle
body-play-whistle-mixed = Play sliderwhistle (mixed)
body-play-whistle-in-osu = Play sliderwhistle (on in .osu)
body-slide-sample = Slide sample
body-whistle-sample-row = Whistle sample
body-play-sample = Play sample
body-choose = Choose…
body-currently = Currently: { $sample }
body-clear-override = Clear override

## Difficulty review: the list of changes from the base layer

change-removed-channel = Removed channel
change-whole-difficulty = whole difficulty
# A time range, such as 00:12.000–00:20.000.
change-span = { $start }–{ $end }
change-added = Added { $channel } at { $time }
change-removed = Removed { $channel } at { $time }
change-muted = Muted { $channel }, { $span }
change-replaced = { $channel } plays as { $other }, { $span }
change-body-whistle-file = whistle: { $file }
# $set is an osu! sample set name; $sounds is "slide" or "slide-whistle"; $files lists
# the custom files.
change-slider-body = Slider body { $set } { $sounds ->
        [slide-whistle] slide + whistle
       *[slide] slide
    } at { $time }
change-slider-body-files = Slider body { $set } { $sounds ->
        [slide-whistle] slide + whistle
       *[slide] slide
    } ({ $files }) at { $time }

## Channel rack (D-61, D-115, D-124): drops, Add channel, and the lane headers

rail-instrument-no-sample = An instrument channel plays a kit or SoundFont preset. Drop a sample on a sample channel or Add channel
rail-drop-into = Drop to load the sample into { $channel }
rail-drop-samples-where = Drop samples on a sample channel or Add channel
rail-kit-on-add-channel = Drop a kit on Add channel to make an instrument channel
rail-add-channel = Add channel
rail-add-instrument-hint = Add an instrument channel from a kit or SoundFont
rail-drop-channel-each = Drop to make a channel for each sample
rail-add-channel-hint = Add a channel. Drop a sample or a keysound kit here to create one from it. Right-click for an instrument
# A short tag on channels a pending import would create.
rail-new = new
rail-channels = Channels
rail-priority-hint = Row order is priority: when channels share a hit, the higher row decides the sample set. Drag a row to reorder
rail-fit = Fit the whole song
rail-zoom-in = Zoom in
rail-zoom-out = Zoom out
rail-follow = Follow the playhead while it moves
rail-show-waveform = Show the song waveform
rail-listen-to = Listen to
rail-stem-waveform = Drum stem waveform
rail-song-waveform = Song waveform
# What plays behind the hitsounds: the song, or the separated drum stem (D-70).
rail-song = Song
rail-song-hint = Play the full song behind the hitsounds
rail-stem = Stem
rail-stem-hint = Play only the drum stem behind the hitsounds
rail-no-stem-hint = No drum stem yet. Click to separate drums from the song or import a stem
rail-drum-stem = Drum stem
rail-separating = Separating drums…
rail-cancel = Cancel
rail-separate = Separate drums from song
rail-no-runtime = { $os ->
    [windows] ONNX Runtime (onnxruntime.dll) is missing next to hitsounds-rs.
    [macos] ONNX Runtime (libonnxruntime.dylib) is missing from hitsounds-rs.
   *[other] ONNX Runtime (libonnxruntime.so) is missing next to hitsounds-rs.
}
rail-set-up-model = Set up drums model…
rail-set-up-model-hint = Open App settings on Setup & Libraries to make the drums model
rail-import-stem = Import drum stem…
rail-hit-volume = Hit volume
rail-level-title = { $channel } volume curve
rail-level-note = Mix share · may add custom indices
rail-level-done = Done
rail-level-done-hint = Show the hit volume again
rail-own-curve = This difficulty's own curve
rail-shared-curve = One curve for all difficulties
rail-use-shared = Use shared
rail-use-shared-hint = Drop this difficulty's own volume curve and follow the shared one again
# The Base layer's read-only strip of another difficulty's objects (D-154).
rail-guide = Guide
rail-guide-off = Off
rail-guide-hint = Guide: show another difficulty's object times here, read-only, while you build the base layer
rail-clips = Clips
clips-strip = Clips
clips-strip-hint = Pattern clips repeat a drum pattern across the timeline. Editing a pattern updates every clip of it.
clips-do-place = Place a pattern here
clips-clip-hint = Clip of { $pattern }
clips-clip-overlap-hint = Clip of { $pattern }. It overlaps another clip, so their hits mix there
clips-do-move = Move it, or drag its end to stretch it
clips-do-edit = Edit the pattern
clips-edit-pattern = Edit pattern…
clips-edit-named = Edit { $pattern }…
clips-duplicate = Duplicate right after
clips-make-unique = Make unique
clips-copy-name = { $pattern } (copy)
clips-unlink = Convert to hits
clips-unlink-hint = Remove the clip but keep its hits as ordinary hits
clips-delete = Delete clip
clips-place = Place pattern
clips-unused = Not placed yet
clips-delete-named = Delete { $pattern }
pattern-default-name = Pattern { $number }
pattern-title = Pattern
pattern-name = Name
pattern-length = Length
pattern-beats =
    { $count ->
        [one] 1 beat
       *[other] { $count } beats
    }
pattern-snap = Snap
pattern-no-channels = A pattern holds hits of sample channels. Add one first.
pattern-used-by =
    { $count ->
        [0] No clip uses it yet. Right-click the Clips strip to place it.
        [one] Used by 1 clip. A change here changes it.
       *[other] Used by { $count } clips. A change here changes all of them.
    }
pattern-delete = Delete pattern and all its clips
pattern-cell = { $channel }, beat { $beat }, step { $step }
pattern-hidden-steps =
    { $count ->
        [one] 1 step sits on a finer snap than { $snap } and is hidden. Choose a finer snap to see it.
       *[other] { $count } steps sit on a finer snap than { $snap } and are hidden. Choose a finer snap to see them.
    }
rail-objects = Objects
rail-legend-tick = Slider tick with a custom sound
rail-legend-empty = Empty: no hitsound lands here
rail-legend-muted = Muted slider end
rail-legend-fallback = Fallback: filled by the fallback channel
rail-legend-matched = Matched: a hit lands on this object

## Channel rack rows: drag handle, mute light, solo, volume knob, slot chip, name plate

# Screen reader names; $channel is the channel's name.
rail-reorder = Reorder { $channel }
rail-reorder-hint = Drag to change priority. Higher rows win when channels share a hit
rail-row-height = Row height
rail-row-height-value = Row height: { $height } pt
rail-do-resize = Resize the row
rail-do-reset-height = Reset to the default height
rail-group-fold = Collapse { $group }
rail-group-unfold = Expand { $group }
rail-group-hint = Groups hide rows only: audio, priority and export stay the same
rail-group-reorder-hint = Drag to move the whole group. Higher rows win when channels share a hit
rail-drop-into-group = Drop to move the channel into { $group }
rail-drop-to-join = Drop to join { $group }
rail-drop-to-leave = Drop to leave { $group }
rail-do-fold = Collapse or expand
rail-fold = Collapse
rail-unfold = Expand
rail-ungroup = Ungroup
rail-new-group = Put in new group
rail-new-group-name = Group { $number }
rail-remove-from-group = Remove from group
rail-move-to-group = Move to group
rail-mute-channel = Mute { $channel }
rail-muted-hint = Muted while listening. Export is not affected
rail-audible = Audible
rail-do-mute = Mute
rail-do-solo = Solo
rail-solo-channel = Solo { $channel }
# The one-letter label of the solo button.
rail-solo-letter = S
rail-solo-hint = Solo: listen to this channel alone
rail-volume-of = Volume of { $channel }
rail-channel-volume = Channel volume { $volume }%
rail-do-change = Change
# Shift+Drag moves the knob in fine steps.
rail-do-fine = Fine
rail-do-reset = Reset
rail-slot-of = Hitsound slot of { $channel }
# $file is an osu! sample file such as soft-hitclap.
rail-plays-as = Plays as { $file } in osu!
rail-do-choose-slot = Choose sample set and sound
rail-do-select = Select
rail-do-rename = Rename
rail-do-menu = Menu
rail-merged-label =
    { $count ->
        [one] { $count } hit of { $channel } merged into another sample set
       *[other] { $count } hits of { $channel } merged into another sample set
    }
rail-merged-hint =
    { $count ->
        [one] Sets merged: { $count } hit of { $channel } plays in a higher channel's sample set
       *[other] Sets merged: { $count } hits of { $channel } play in a higher channel's sample set
    }
rail-do-next = Go to the next
rail-no-instrument = No kit or SoundFont yet
rail-kit-named = Kit { $kit }
rail-skin-sample = Skin sample
rail-sample = Sample
# A slot shared with other channels; $channels lists them.
rail-slot-shared = { $file } · Also used by: { $channels }
rail-slot-help = Rows are sample sets, columns are sounds. The channel exports to this slot.

## Add channel menu (D-115, D-155), kit and SoundFont menus, channel context menu

rail-sample-channel = Sample channel
rail-instrument-from-kit = Instrument from a kit
rail-instrument-from-soundfont = Instrument from a SoundFont
rail-no-kits = No kits in your library folders
rail-choose-folder = Choose folder…
# A keysound kit's size, such as "88 keys · A1–C9"; $low and $high are key names
# from the kit's own files.
kit-keys =
    { $count ->
        [one] { $count } key
       *[other] { $count } keys
    }
kit-keys-range =
    { $count ->
        [one] { $count } key · { $low }–{ $high }
       *[other] { $count } keys · { $low }–{ $high }
    }
# $keys is one of the two above; $count how many note-length variants the kit has.
kit-lengths = { $keys } · { $count } lengths
rail-no-soundfonts = No SoundFonts yet
rail-presets =
    { $count ->
        [one] { $count } preset
       *[other] { $count } presets
    }
rail-add-soundfont = Add SoundFont…
rail-preview-sample = Preview sample
rail-choose-sample = Choose sample file…
rail-choose-sample-whole = Choose again without trimming…
rail-choose-sample-whole-hint = Load a sample with its silence kept, for a sound whose quiet start or tail matters
rail-use-skin-sample = Use the skin's sample
rail-rename = Rename
rail-open-piano = Open piano roll
rail-move-up = Move up (higher priority)
rail-move-down = Move down (lower priority)
# Stands in for a difficulty whose name is unknown.
rail-this-difficulty = difficulty
rail-mute-in = Mute in { $difficulty }
rail-replace-in = Replace in { $difficulty } with…
rail-whole-difficulty = Whole difficulty
rail-selected-range = Selected time range  { $start } – { $end }
rail-add-here = Add { $channel } here
rail-add-another-here = Add another channel here
rail-slider-body-sound = Slider body sound
rail-slider-body-at = Slider body at { $time }
rail-selected-slider-bodies = { $count } selected slider bodies
# Slider body sounds; slide and whistle are osu! terms.
rail-slide = Slide
rail-slide-and-whistle = Slide and whistle
rail-custom-slide = Custom slide sample…
rail-custom-whistle = Custom whistle sample…
rail-silent-slide = Silent slide
rail-audio-only = Only audio files (WAV, OGG, MP3, FLAC) can be dropped here
rail-one-sample = A channel plays one sample, so { $channel } got the first. Drop several on Add channel for a channel each
rail-reset-row-height = Reset row height
rail-state-drop = On shared hits: Drop
rail-state-mix = On shared hits: Mix in
rail-state-curve = Has a volume curve

## Browser dock (D-61, D-99, D-114, D-124)

browser-add-folder-first = Add a sample folder first, then drop files on it to copy them there
browser-no-folders = No sample folders yet
browser-no-folders-help = Add the folders where you keep your hitsound samples. You can then preview them here and drag them onto channels.
browser-add-folder = Add folder…
browser-search = Search samples
browser-help = Click a sample to hear it.
browser-preview-selected = Preview the selected sample
browser-load-into = Load into { $channel }
browser-load-into-hint = Replace the selected channel's sample with this file
browser-new-channel = New channel
browser-new-channel-hint = Create a channel that plays this sample
browser-drop-on-folder = Drop the files on a folder to copy them into it
browser-reading = Reading folders…
browser-no-match = No samples match.
browser-drop-into = Drop to copy the files into { $folder }
# $summary is a kit's size, such as "88 keys · A1–C9".
browser-kit-hint = Keysound kit  ·  { $summary }
browser-do-select-open = Select and open
browser-do-select = Select
browser-do-use-kit = Use this kit
browser-do-drop-kit = Drop on Add channel or an instrument channel
browser-do-preview = Preview
browser-do-load = Load into the selected channel
browser-do-drop-sample = Drop on a channel
browser-matches =
    { $count ->
        [one] { $count } match
       *[other] { $count } matches
    }
browser-scanning =
    { $count ->
        [one] Scanning… { $count } file
       *[other] Scanning… { $count } files
    }
browser-checking = Checking…
browser-stopped =
    { $count ->
        [one] Stopped at { $count } file
       *[other] Stopped at { $count } files
    }
browser-stop = Stop scanning
browser-resume = Scan again
browser-recent = Recent
browser-favourites = Favourites
browser-show-all = Show all { $count }
browser-add-favourite = Add to Favourites
browser-remove-favourite = Remove from Favourites
browser-remove-recent = Remove from Recent
browser-clear-recent = Clear Recent
browser-search-in = Search in this folder
# The search box's chip while a search is kept to one folder.
browser-scope = in { $folder }
browser-clear-scope = Search the whole library
browser-show-in-folder = Show in folder
browser-reveal = { $os ->
    [windows] Show in File Explorer
    [macos] Show in Finder
   *[other] Show in the file manager
}
browser-rescan-folder = Rescan this folder
browser-remove-folder = Remove from library
browser-collapse-all = Collapse all folders
browser-folder = Folder
browser-folder-files =
    { $count ->
        [one] { $count } audio file
       *[other] { $count } audio files
    }
browser-do-open = Open or close
browser-do-subtree = Open or close everything inside
browser-do-menu = More actions
browser-do-paste = Paste copied files here
browser-preview-kit = Preview this kit: a few notes around middle C
browser-use-on = Use on { $channel }
browser-use-on-hint = Play the selected instrument channel's notes with this kit
browser-new-instrument = New instrument channel
browser-new-instrument-hint = Create an instrument channel that plays this kit

## Mixer (D-61) and listening levels (D-77)

mixer-empty = Add a channel to see its mixer strip.
mixer-fader-of = Fader of { $channel }
mixer-channel-volume = { $channel } volume { $volume }%
# The one-letter label of a mute button.
mixer-mute-letter = M
# Hover hint on a mixer strip's mute button: what clicking it does.
mixer-mute-hint = Mute while listening. Export is not affected
mixer-listening = Listening
mixer-all-muted = All channels muted
mixer-not-exported = Not exported
mixer-listening-hint = Listening levels, like osu!'s volume options. They only change what you hear here
# The three listening levels, as osu!'s volume options name them.
mixer-master = Master
mixer-music = Music
mixer-effects = Effects
# $level is one of the three listening levels.
mixer-level-volume = { $level } volume
mixer-level-value = { $level } volume value
mixer-level-at = { $level } volume { $volume }%
mixer-master-hint = Master volume { $volume }%: everything you hear
mixer-music-hint = Music volume { $volume }%: the song or drum stem
mixer-effects-hint = Effects volume { $volume }%: hitsounds and sample auditions
mixer-do-type = Type a value
mixer-mute-music = Mute music
mixer-mute-music-hint = Mute the music while listening
mixer-mute-all = Mute all channels
mixer-mute-all-hint = Mute all channels while listening. Their own mute and solo stay as they are
# Under "Hit volume": the value where the playhead is.
mixer-at-playhead = at playhead
mixer-hit-volume-hint = The hit volume curve at the playhead. Draw it on the Hit volume lane of the timeline

## Timeline lanes, painted (D-44, D-154)

lane-waveform-hidden = Waveform hidden
lane-no-hits = No hits yet. Click a step to place one, or press Space to listen first.
lane-no-waveform = No waveform available
lane-volume-empty-click = Every hit at full volume. Click here to add a volume point
lane-volume-empty-ctrl-click = Every hit at full volume. { $ctrl }+click here to add a volume point
lane-guide-off = Guide off

## SoundFont preset picker (D-116)

presets-title = Choose a preset
# $soundfont is the file's name; $target says what the preset is for, such as "for Piano".
presets-help = { $soundfont } · { $target }. A preset's notes are rendered the first time they're needed.
presets-search = Search by name or number, such as piano or 48
presets-not-listed = This SoundFont isn't in App settings any more.
presets-no-match = No presets match.
# Marks the preset a MIDI track's program asks for; $preset is "000:048  Strings".
presets-track-program = { $preset }  (the track's program)

## Piano roll (D-97, D-106, D-117)

piano-no-sound = No sound yet
piano-keysound-kit = Keysound kit
piano-named-kit = { $kit } kit
# $preset is a bank and program number, such as 000:048.
piano-soundfont-preset = SoundFont { $soundfont } · { $preset }
piano-fold = Fold
piano-fold-hint = Fold: show only the keys this channel uses
piano-remove-only = { $difficulty }: remove moments only
# Beside a hollow note's glyph: it is not heard in the chosen difficulty.
piano-not-heard = not heard there
piano-hollow-hint = A hollow note has no object of the chosen difficulty under it, so it makes no sound there
piano-objects-none = None
piano-check-against = Check against
piano-check-against-hint = Check against: the difficulty whose objects show as guide lines. Notes are written once, for every difficulty, but a note is only heard where an object lands on it
# $note is a note name such as C4; $key its MIDI number.
piano-key = { $note } (MIDI { $key })
piano-key-no-sample = { $note } (MIDI { $key }): no sample for this key
piano-do-play = Play
piano-do-scroll-keys = Scroll keys
piano-group = Group selected notes into moments
piano-delete-selected = Delete selected notes
piano-cut-selected = Cut selected notes
piano-copy-selected = Copy selected notes
piano-paste-at-playhead = Paste notes at the playhead
piano-place-at-playhead = Place note at the playhead
piano-remove-moments = Remove their moments here
piano-select-all = Select all notes
piano-velocity = Velocity
piano-velocity-value = Velocity { $velocity }%
piano-note-velocity = { $note } at { $time }: { $velocity }%
piano-note = { $note } at { $time }, { $length } ms, { $velocity }%
piano-key-at = { $note } at { $time }
piano-key-at-no-sample = { $note } at { $time }: no sample for this key
piano-this-difficulty = this difficulty
piano-edited-on-base = { $difficulty }: notes are edited on the base layer
piano-do-remove-moment = Remove a moment
piano-do-set-velocity = Set velocity
piano-do-draw-line = Draw a line
piano-do-delete-notes = Delete notes
piano-do-paint = Paint a note on every snap step
piano-do-resize = Resize
piano-do-place-note = Place note
piano-do-select-notes = Select notes
# Put on the clipboard when notes are copied.
piano-notes-copied =
    { $count ->
        [one] hitsounds-rs:{ $count } note
       *[other] hitsounds-rs:{ $count } notes
    }
piano-group-needs-two = Select two or more notes to group them
piano-nothing-to-group = Nothing to group
# $notes notes became $count moments.
piano-grouped =
    { $count ->
        [one] Grouped { $notes } notes into { $count } moment
       *[other] Grouped { $notes } notes into { $count } moments
    }
piano-no-instruments = No instrument channels yet
piano-no-instruments-help = An instrument channel plays notes from a keysound kit or a SoundFont preset. Make one, or import a MIDI file:
piano-new-from-kit = New instrument from a kit
piano-new-from-soundfont = New instrument from a SoundFont
piano-drag-kit-help = You can also drag a kit from the Browser onto Add channel.
piano-pick-instrument = The selected channel plays a sample. Pick an instrument channel to edit its notes:
piano-no-notes = No notes yet. Click with the Draw tool to place one.
piano-no-notes-diff = This channel has no notes. Notes are drawn on the base layer.
piano-diff-strip = Notes are edited on the base layer. In { $difficulty } you can only remove moments.

## MIDI import tab (design.md §12.9 to §12.11, D-118)

midi-advanced = Snap, grouping and velocity
midi-snap-to-grid = Snap to the beat grid
midi-snap-to-grid-hint = Each note or chord moves to the nearest 1/1 to 1/16 tick within the tolerance
midi-tolerance = Tolerance
midi-grouping = Grouping
midi-leniency = Leniency
midi-grouping-help = Notes this close together become one moment, at the time of the note on the highest channel, as export does. A chord played a few ms apart then lands on one object in every difficulty. 0 turns it off.
midi-scale-velocity = Scale so the loudest note is 100 %
midi-velocity-help = A note's velocity sets its hit volume. Drum hits keep their channel's volume.
midi-see-summary =
    { $count ->
        [one] { $count } warning: see Summary, at the end
       *[other] { $count } warnings: see Summary, at the end
    }
midi-totals =
    { $channels ->
        [one] { $channels } new channel
       *[other] { $channels } new channels
    } · { $hits ->
        [one] { $hits } hit
       *[other] { $hits } hits
    } · { $notes ->
        [one] { $notes } note
       *[other] { $notes } notes
    }
midi-file = File
midi-editing-link = Editing this linked file's settings. Apply reloads it with them: only what changes is applied, and anything you edited in the app stays.
# The MIDI file's time division: pulses per quarter note.
midi-ticks-per-beat = { $count } ticks per beat
# SMPTE timing: frames per second and ticks per frame.
midi-smpte = SMPTE { $fps } fps × { $per-frame }
# $format is the MIDI file format number (0, 1 or 2); $length a duration such as 02:31.000.
midi-file-info = Format { $format } · { $tracks ->
        [one] { $tracks } track
       *[other] { $tracks } tracks
    } · { $notes ->
        [one] { $notes } note
       *[other] { $notes } notes
    } · { $length } long
midi-file-timing = { $tempos ->
        [one] { $tempos } tempo change
       *[other] { $tempos } tempo changes
    } · { $signatures ->
        [one] { $signatures } time signature
       *[other] { $signatures } time signatures
    } · { $division }
midi-timing = Timing
midi-absolute = Absolute
midi-absolute-hint = Absolute: times from the MIDI's own tempo map, for a DAW project lined up with the song
midi-map-timing = Map timing
midi-map-timing-hint = Map timing: the MIDI's beats laid onto the map's red lines from an anchor
midi-map-timing-smpte = Map timing needs beats, and this file is timed in SMPTE frames
midi-offset = Offset
midi-offset-help = Play the song and nudge until the notes line up. The arrow keys nudge by 1 ms while the field has focus, with { $shift } by 10.
midi-align-first-note = Align first note to playhead
midi-anchor = Anchor
# Before the anchor's bar and beat numbers.
midi-bar = Bar
midi-beat = beat
midi-on-map-time = On map time
midi-set-to-playhead = Set to playhead
midi-anchor-help = That bar and beat of the MIDI lands on this map time, and every quarter note after it is one beat of the map's red lines.
midi-mapping = Mapping
midi-mapping-help = One row per drum sound and per instrument. Drop a Browser sample on a drum row, or pick or drop a kit on an instrument row, to make its new channel play it.
midi-saved-mapping = Saved mapping
# The Saved mapping picker's empty choice: no saved mapping (a mapping, not a difficulty).
midi-saved-map-none = None
midi-save-as = Save as
midi-name-mapping = Name this mapping
midi-skip = Skip
midi-deleted-channel = A deleted channel
midi-new-sample-channel = New sample channel
midi-notes =
    { $count ->
        [one] { $count } note
       *[other] { $count } notes
    }
# One MIDI row's source: its track and channel, key range and velocity range.
midi-row-info-key = track { $track } · channel { $channel } · key { $low } · velocity { $vlow }–{ $vhigh }
midi-row-info-keys = track { $track } · channel { $channel } · keys { $low }–{ $high } · velocity { $vlow }–{ $vhigh }
midi-instrument-locked = Notes are imported on the base layer. In a difficulty only drums import, as that difficulty's hits.
midi-no-sound = No sound yet: pick a kit or SoundFont
midi-as-drums = Treat this track as drums
midi-as-drums-hint = Split the track into one row per key, like channel 10
midi-as-instruments = Treat this track as instruments
midi-drop-sample-drum = Drop a sample on a drum row
midi-drop-kit-instrument = Drop a kit on an instrument row
midi-summary = Summary
midi-skipped =
    { $count ->
        [one] { $count } note from skipped sounds left out
       *[other] { $count } notes from skipped sounds left out
    }
# $widest is in milliseconds.
midi-chords-grouped =
    { $count ->
        [one] { $count } chord grouped, widest { $widest } ms
       *[other] { $count } chords grouped, widest { $widest } ms
    }
midi-off-grid =
    { $count ->
        [one] { $count } note off the grid, left where it is
       *[other] { $count } notes off the grid, left where they are
    }
midi-outside-song =
    { $count ->
        [one] { $count } note outside the song, left out
       *[other] { $count } notes outside the song, left out
    }
midi-duplicates-merged =
    { $count ->
        [one] { $count } duplicate merged
       *[other] { $count } duplicates merged
    }
midi-out-of-range =
    { $count ->
        [one] { $count } note on a key its kit has no sample for
       *[other] { $count } notes on keys their kit has no sample for
    }
midi-on-no-object =
    { $count ->
        [one] { $count } moment on no object in { $difficulty }, never heard there
       *[other] { $count } moments on no object in { $difficulty }, never heard there
    }
midi-custom-indices = Custom indices: { $before } now, { $after } with the import
# A red line is an uninherited timing point.
midi-red-line-off-beat = Red line at { $time } isn't on a beat
midi-keep-linked = Keep linked
midi-link-one-off = An import into a difficulty is one-off: only base layer imports stay linked.
midi-link-reload = When the file changes, you're offered a reload that applies only what changed.
midi-apply = Apply
midi-import = Import

## Hitsound import tab (design.md §13, D-138)

# Why a rebuilt hit differs; $expected and $got are osu! sample sets, $sound an osu!
# sample such as hitclap.
hsimport-reason-wrong-set = { $expected } { $sound } rebuilt in { $got }
hsimport-reason-missing = a sound is missing here
hsimport-reason-extra = an extra sound plays here
hsimport-reason-unmuted = blank hitnormal rebuilds as skin hitnormal
hsimport-mixes-title = Mixes ({ $count })
hsimport-rebuild-exactly = { $matched } of { $total } hits rebuild exactly
hsimport-new-channels =
    { $count ->
        [one] { $count } new channel
       *[other] { $count } new channels
    }
hsimport-reused = { $count } reused
hsimport-hits =
    { $count ->
        [one] { $count } hit
       *[other] { $count } hits
    }
# Per-difficulty overrides.
hsimport-overrides =
    { $count ->
        [one] { $count } override
       *[other] { $count } overrides
    }
hsimport-slider-bodies =
    { $count ->
        [one] { $count } slider body
       *[other] { $count } slider bodies
    }
hsimport-source = Source
hsimport-choose-osu = Choose .osu…
# $mode is the game mode's name, osu!mania.
hsimport-mania-layers = { $mode } layers
hsimport-source-help = Merged samples are taken apart: each sound that was ever mixed in becomes one channel on its own slot, and export merges them again, with any keysounds you add.
hsimport-override-diffs = Overrides from other difficulties
hsimport-override-diffs-count = Overrides from other difficulties ({ $count })
hsimport-override-diffs-help = Check already-hitsounded difficulties whose differences from the base difficulty should import as per-diff overrides. Leave unhitsounded difficulties unchecked.
hsimport-added = +{ $count } added
hsimport-removed = −{ $count } removed
hsimport-custom-volume = custom volume
hsimport-matches-base = matches base
hsimport-diff-only-channels =
    { $count ->
        [one] { $count } diff-only channel added with no base hits (override-only)
       *[other] { $count } diff-only channels added with no base hits (override-only)
    }
# Why a sound's home slot is what it is. $slot is an osu! slot such as "Soft clap".
hsimport-home-alone = alone { $count }× on { $slot }
hsimport-home-moved = moved to { $set } { $count }×
hsimport-home-guessed = guessed: never alone, { $count }× in { $set } mixes
hsimport-home-skin = the skin's sound
hsimport-home-chosen = set by hand
hsimport-sounds = Sounds
hsimport-sounds-help = One row per sound, in rack order: the top one wins where sample sets merge. Change a home slot, the order, or merge two rows that are one sound.
hsimport-merged-into = { $from } is merged into { $into }
hsimport-play-sound = Play this sound
hsimport-lower = Lower priority
hsimport-higher = Higher priority
hsimport-keep-place = Existing channels keep their place unless Reorder existing channels is on
hsimport-channel-volume = Channel volume
# $home is the sound's home slot line above.
hsimport-in-mixes =
    { $count ->
        [one] { $home } · in { $count } mix
       *[other] { $home } · in { $count } mixes
    }
hsimport-unresolved = Unresolved: this file holds a sound never heard alone, so it stays whole
hsimport-off-volume =
    { $count ->
        [one] { $count } hit at another volume in a mix comes back at { $volume } %
       *[other] { $count } hits at another volume in a mix come back at { $volume } %
    }
hsimport-skin-own-set = A skin sound belongs to its own set
hsimport-reused-own-slot = Reused channels keep their own slot
hsimport-add-to = Add to { $channel }
hsimport-add-to-slot = Add to { $channel } ({ $slot })
hsimport-merge-into = Merge into…
hsimport-mixes-help = Each mixed file and the sounds it was split into. Play it next to its rebuild to hear the split.
hsimport-rebuilt = Rebuilt
hsimport-rebuilt-hint = Play the parts mixed again
hsimport-original = Original
hsimport-original-hint = Play the file as it is
# $parts lists each part and its gain, such as "kick.wav ×0.80 + clap.wav ×0.50".
hsimport-mix-parts = = { $parts } · { $left } % left over
hsimport-channel-order = Channel order
hsimport-reorder = Reorder existing channels to match imported priority
hsimport-reorder-help = A reused channel currently sits out of order for the imported merges. Turn this on to move reused and new channels into the planned priority order while leaving other channels in place.
# Greenlines are inherited timing points, which carry volume.
hsimport-replace-volume = Replace the hit volume curve with the difficulty's greenlines
hsimport-no-curve = Every hit is at 100 %, so there's no curve to take.
hsimport-no-curve-clears = Every hit is at 100 %: replacing clears the project's curve.
hsimport-volume-points =
    { $count ->
        [one] The greenlines make { $count } volume point.
       *[other] The greenlines make { $count } volume points.
    }
hsimport-volume-points-replace =
    { $count ->
        [one] The greenlines make { $count } volume point. The project already has a curve.
       *[other] The greenlines make { $count } volume points. The project already has a curve.
    }
hsimport-slider-bodies-title = Slider bodies
hsimport-import-bodies = Import custom slider body and tick sounds
# $count slider bodies use $files custom files.
hsimport-bodies-detail =
    { $count ->
        [one] { $count } slider body
       *[other] { $count } slider bodies
    } ({ $files ->
        [one] { $files } custom file
       *[other] { $files } custom files
    }) import as per-difficulty slider body overrides.
hsimport-tick-file-detail = Uniform custom slider tick file imports into Project settings › Slider sounds.
hsimport-thresholds = Split thresholds
hsimport-same-sound = Same sound
hsimport-most-left-over = Most left over
hsimport-faintest-part = Faintest part
hsimport-thresholds-help = Two files are one sound at this correlation or more. A mix is split only if its parts leave at most this much of its energy over. Changing these analyses the files again and resets the choices above.
hsimport-guessed =
    { $count ->
        [one] { $count } sound never heard alone; its set is guessed
       *[other] { $count } sounds never heard alone; their set is guessed
    }
hsimport-kept-whole =
    { $count ->
        [one] { $count } mix kept whole: it holds a sound never heard alone
       *[other] { $count } mixes kept whole: they hold a sound never heard alone
    }
hsimport-off-volume-summary =
    { $count ->
        [one] { $count } hit at another volume in a mix comes back at its channel's volume
       *[other] { $count } hits at another volume in a mix come back at their channel's volume
    }
# $above and $below are sound names.
hsimport-broken =
    { $count ->
        [one] { $above } can't rank above { $below } everywhere: { $count } moment
       *[other] { $above } can't rank above { $below } everywhere: { $count } moments
    }
hsimport-and-more = and { $count } more
hsimport-mute-slides = Slider slides are blanks on every slider index, so export mutes them
hsimport-mute-ticks = Slider ticks are blanks on every slider index, so export mutes them
hsimport-bodies-will-import =
    { $count ->
        [one] { $count } slider body
       *[other] { $count } slider bodies
    } ({ $files ->
        [one] { $files } custom file
       *[other] { $files } custom files
    }) will import as per-difficulty overrides
hsimport-ticks-not-imported =
    { $count ->
        [one] { $count } slider tick sound not imported (non-uniform per-tick samples)
       *[other] { $count } slider tick sounds not imported (non-uniform per-tick samples)
    }
# $files is a list of file names; $count how many there are.
hsimport-unreadable =
    { $count ->
        [one] Couldn't read { $files }; it plays nothing
       *[other] Couldn't read { $files }; they play nothing
    }
hsimport-copy-failed =
    { $count ->
        [one] Couldn't copy { $files }. Import again, or skip that sound
       *[other] Couldn't copy { $files }. Import again, or skip those sounds
    }
hsimport-silent-normals =
    { $count ->
        [one] { $count } hit used a blank hitnormal file and rebuilds with a skin hitnormal
       *[other] { $count } hits used a blank hitnormal file and rebuild with a skin hitnormal
    }
hsimport-close =
    { $count ->
        [one] { $count } hit with a sound at another volume
       *[other] { $count } hits with a sound at another volume
    }
hsimport-different = These hits rebuild differently. Hover for why; click one to go there:
hsimport-mania-no-check = Mania notes aren't objects a difficulty plays, so there's nothing to check them against.

## Busy status: what the project worker is doing (D-57)

busy-loading-settings = Loading settings
busy-creating-project = Creating project
busy-reading-hitsounds = Reading hitsounds
busy-splitting-hitsounds = Taking merged hitsounds apart
busy-updating-hitsound-import = Updating hitsound import
busy-auditioning = Auditioning sample
busy-importing-hitsounds = Importing hitsounds
busy-changing-mapset = Changing mapset
busy-opening-project = Opening project
busy-closing-project = Closing project
busy-restoring-recovery = Restoring unsaved changes
busy-discarding-recovery = Discarding unsaved changes
busy-closing-app = Closing hitsounds-rs
busy-saving-project = Saving project
busy-refreshing-mapset = Refreshing mapset
busy-updating-skin-folder = Updating skin folder
busy-updating-songs-folder = Updating Songs folder
busy-updating-projects-folder = Updating projects folder
busy-updating-library-folders = Updating library folders
busy-saving-settings = Saving settings
busy-updating-stem = Updating drum stem
busy-checking-model = Checking the drums model
busy-copying-to-library = Copying into the library
busy-adding-channels = Adding channels
busy-writing-model-script = Writing the model script
busy-preparing-separation = Preparing drum separation
busy-updating-fallback = Updating default fallback
busy-undoing = Undoing change
busy-redoing = Redoing change
busy-switching-monitor = Switching monitor source
busy-switching-layer = Switching layer
busy-updating-timeline = Updating timeline
busy-adding-channel = Adding channel
busy-loading-sample = Loading sample
busy-loading-kit = Loading kit
busy-rendering-sound-font = Rendering SoundFont notes
busy-updating-kit = Updating kit
busy-updating-sound-fonts = Updating SoundFonts
busy-reading-midi = Reading MIDI file
busy-updating-midi-import = Updating MIDI import
busy-saving-midi-map = Saving MIDI mapping
busy-checking-midi-links = Checking linked MIDI files
busy-reloading-midi = Reloading MIDI
busy-unlinking-midi = Unlinking MIDI
busy-importing-midi = Importing MIDI
busy-building-export-preview = Building export preview
busy-comparing-osu-lines = Comparing .osu lines
busy-writing-export = Writing export
busy-restoring-backup = Restoring backup

## Project worker: notices, errors, file dialogs and their filters. $detail is an
## operating system error and stays as it is.

# A linked MIDI file reloaded; $added and $removed count hits.
worker-reload-done = { $name }: +{ $added } −{ $removed }
# A linked MIDI file changed on disk and a reload is offered.
worker-reload-offered = { $name } changed: +{ $added } −{ $removed }
worker-reload-changed = { $count } changed
worker-reload-kept =
    { $count ->
        [one] kept { $count } note you edited
       *[other] kept { $count } notes you edited
    }
worker-reload-missing = { $count } on deleted channels skipped
worker-reload-new-sources =
    { $count ->
        [one] { $count } new sound needs a channel
       *[other] { $count } new sounds need a channel
    }
# $problems lists what a saved MIDI mapping couldn't apply.
worker-map-problems = The mapping “{ $name }” couldn't use everything: { $problems }
# A part of a mixed sample file with no name.
worker-part = part { $number }
worker-playback-busy = Playback is unavailable while the project is busy.
# The default name of a project with no mapset name.
worker-new-project = New project
worker-dialog-create-project = Create the project outside the mapset folder
worker-filter-project = hitsounds-rs project
worker-mapset-moved = The mapset moved, so the project now uses { $folder }. Save to keep it.
worker-project-created = Project created: { $folder }
worker-dialog-mapset = Choose the osu! mapset folder
worker-dialog-hitsounded-diff = Choose the hitsounded difficulty to start from
worker-filter-osu = osu! difficulty
worker-dialog-mapset-for-hitsounds = No standard or catch difficulties next to it. Choose the mapset these hitsounds are for
worker-read-hitsounds = Read the hitsounds of { $difficulty }. Check the sounds in the Import tab, then Import.
worker-dialog-change-mapset = Choose the mapset folder for this project
worker-mapset-changed = Mapset changed
worker-dialog-open-project = Open a hitsounds-rs project
worker-filter-project-file = Project file
worker-project-opened = Project opened
worker-dialog-relocate = Choose where this project's mapset is now
worker-opened-relocated = Project opened at the new mapset folder. Save to keep it
worker-project-closed = Project closed
worker-recovery-restored = Unsaved changes restored. Save to keep them
worker-recovery-discarded = Unsaved changes discarded
worker-project-saved = Project saved
worker-mapset-refreshed = Mapset refreshed
worker-skin-set = Skin folder set
worker-skin-cleared = Skin folder cleared
worker-songs-set = Songs folder set
worker-songs-detected = Using the Songs folder of your osu! install
worker-songs-cleared = Songs folder cleared
worker-projects-set = Projects folder set
worker-projects-cleared = New projects will ask where to go
worker-library-added = Library folder added
worker-library-removed = Library folder removed
worker-recent-removed = Removed from recent projects
worker-stem-imported = Drum stem imported
worker-stem-cleared = Drum stem cleared
worker-model-ready = Drums model ready
worker-model-script = { $os ->
    [windows] Right-click make-drums-model.ps1 and choose Run with PowerShell
   *[other] Open Terminal in that folder and run ./make-drums-model.sh
}
worker-model-cleared = Drums model cleared
worker-soundfont-added = SoundFont added
worker-soundfont-removed = SoundFont removed
worker-dialog-skin = Choose the osu! skin sample folder
worker-dialog-songs = Choose the osu! Songs folder
worker-dialog-projects = Choose where new projects go
worker-projects-in-songs = Choose a projects folder outside the Songs folder, so project files never end up in a mapset.
worker-dialog-library = Add a sample library folder
worker-filter-audio = Audio
worker-dialog-stem = Choose the aligned drum stem
worker-dialog-model = Choose the drums model (.onnx)
worker-filter-onnx = ONNX model
worker-no-app-data = hitsounds-rs couldn't find your local app data folder
worker-model-script-failed = Couldn't write the model script: { $detail }
worker-model-missing = Choose the drums model in App settings first. tools/demucs-export makes it.
worker-stem-separated = Drum stem separated
worker-stem-reused = Drum stem restored from the earlier separation of this song
# $db is how far the stem was turned down, in decibels, such as 1.5.
worker-stem-separated-quieter = Drum stem separated. Turned down { $db } dB so it doesn't clip
worker-stem-reused-quieter = Drum stem restored from the earlier separation of this song. Turned down { $db } dB so it doesn't clip
# The default name of a new channel.
worker-channel-name = Channel { $id }
worker-dialog-channel-sample = Choose a channel sample
worker-dialog-channel-sample-whole = Choose a sample to load whole
worker-channel-gone = This channel no longer exists.
worker-dialog-kit = Choose a keysound kit folder
worker-kit-loaded =
    { $count ->
        [one] { $count } key from { $kit }
       *[other] { $count } keys from { $kit }
    }
worker-kit-loaded-variants =
    { $count ->
        [one] { $count } key from { $kit } in { $variants } length variants
       *[other] { $count } keys from { $kit } in { $variants } length variants
    }
# $loaded is one of the two messages above.
worker-kit-duplicates =
    { $count ->
        [one] { $loaded }. { $count } file named a key another file had
       *[other] { $loaded }. { $count } files named a key another file had
    }
worker-kit-untrimmed =
    { $count ->
        [one] { $loaded } 1 key is MP3 or FLAC, so it keeps any silence it starts with.
       *[other] { $loaded } { $count } keys are MP3 or FLAC, so they keep any silence they start with.
    }
worker-dialog-midi = Import a MIDI file
worker-map-needs-name = Give the mapping a name.
worker-no-midi-import = There's no MIDI import open.
worker-map-saved = Saved the mapping “{ $name }”
worker-pick-preset-row = Pick a SoundFont preset for an instrument row.
worker-no-link-changed = No linked MIDI file changed.
worker-unlinked = Unlinked { $name }; its hits stay.
worker-dialog-hitsound-import = Import hitsounds from a difficulty
worker-dialog-soundfont = Add a SoundFont
worker-not-in-library = That folder isn't in the sample library.
worker-choose-audio = Choose a WAV, OGG, MP3 or FLAC file.
worker-dialog-slider-sample = Choose a slider sample
worker-dialog-slider-body-sample = Choose a slider body sample
worker-diff-gone = This difficulty no longer exists.
worker-diff-not-in-preview = This difficulty is outside the export preview.
# Files copied into a sample library folder (D-124).
worker-copied-one = Copied { $file } into { $folder }
worker-copied-many = Copied { $count } samples into { $folder }
worker-present-one = Already there: { $file }
worker-present-many = Already there: { $count } samples
worker-skipped-not-audio =
    { $count ->
        [one] Skipped { $count } file that isn't audio
       *[other] Skipped { $count } files that aren't audio
    }
worker-nothing-to-copy = Nothing to copy
worker-no-project = Open or create a project first.
worker-folder-unreadable = Could not read the folder { $folder }. { $detail }
worker-sample-trimmed = Loaded { $file } (trimmed { $start } ms start, { $end } ms tail)
worker-samples-trimmed =
    { $count ->
        [one] Trimmed silence from 1 sample
       *[other] Trimmed silence from { $count } samples
    }

## App shell: startup lines (D-56), toasts, recovery (D-131), drum separation card (D-72)

# One of these shows while hitsounds-rs starts, in the tone of its launch parody: a
# one-person concert getting ready. Adapt freely; keep them short and dry.
app-startup-stage = Preparing the stage for one.
app-startup-front-row = Checking the front row.
app-startup-audience = Counting in the audience.
app-settings-unavailable = Settings are unavailable. Restart hitsounds-rs to try again.
app-separation-failed = Could not start the separation: { $detail }
app-drop-samples-no-project = Open a project first, then drop samples on a channel or the Browser.
app-separation-cancelled = Separation cancelled
app-separation-preparing = Reading the song and loading the model
app-separation-segment = Segment { $segment } of { $total }
app-separation-segment-soon = Segment { $segment } of { $total } · under a minute left
app-separation-segment-minutes = Segment { $segment } of { $total } · about { $minutes } min left
app-separation-starting = Starting
app-separation-writing = Writing and checking stems/drums.ogg
app-worker-lost = The project worker stopped. Restart hitsounds-rs to open or save projects.
app-update-ready = hitsounds-rs { $version } is ready. It installs when you close the app.
app-recovery-offer = hitsounds-rs closed with unsaved changes to { $project }. Restore them?
# Shown once at the next start after a crash, on macOS and Linux, where nobody sees the
# crash dialog Windows shows. $path is the full path of crash.log.
app-crash-notice = hitsounds-rs closed unexpectedly last time. The details are in { $path }. Include that file when you report this.
app-export-written = Export written
app-folder-gone = That folder no longer exists.
app-file-gone = That file no longer exists.
app-separation-running = A drum separation is already running.
app-separation-wait = Wait for drum separation to finish or cancel it first.
app-wait-busy = Wait for the current action to finish.
app-drop-midi-no-project = Open a project first, then drop the MIDI file on it.
app-restore-matches = Mapset already matches this backup
# What a backup restore put back: $diffs difficulties and $samples samples, and
# $removed files the export had generated that were removed.
app-restored = { $diffs ->
        [0] { $samples ->
            [0] Backup restored
           *[other] Restored { $samples ->
                [one] { $samples } sample
               *[other] { $samples } samples
            } from backup
        }
       *[other] Restored { $diffs ->
            [one] { $diffs } difficulty
           *[other] { $diffs } difficulties
        }{ $samples ->
            [0] {""}
           *[other] {" "}and { $samples ->
                [one] { $samples } sample
               *[other] { $samples } samples
            }
        } from backup
    }{ $removed ->
        [0] {""}
        [one] {" "}({ $removed } generated file removed)
       *[other] {" "}({ $removed } generated files removed)
    }

## Keysound folding in hitsound import & multi-audio mapset chooser

hsimport-group-keysounds = Group detected keysounds into piano roll ({ $count })
hsimport-group-keysounds-help = Folds pitched keysounds on the same slot into instrument channels instead of creating one sample channel per key.
hsimport-play-instrument = Preview this instrument's keys
hsimport-include-channel = Include this channel in the import
hsimport-instrument-meta =
    { $keys ->
        [one] { $keys } key
       *[other] { $keys } keys
    } · { $range } · { $notes ->
        [one] { $notes } note
       *[other] { $notes } notes
    }
hsimport-instruments-count =
    { $count ->
        [one] 1 piano roll
       *[other] { $count } piano rolls
    }
hsimport-overflow-keysounds =
    { $count ->
        [one] 1 pitched sound stayed as a sample row (shared pitch or small group).
       *[other] { $count } pitched sounds stayed as sample rows (shared pitch or small group).
    }
hsimport-unfold-instrument = Unfold
hsimport-unfold-instrument-hint = Split this piano roll back into individual sample rows
hsimport-override-keysounds-note = Folded keysound piano rolls import to Base only. Unfold to capture per-difficulty keysound overrides.
worker-hs-imported-both =
    Imported { $instruments ->
        [one] 1 piano roll
       *[other] { $instruments } piano rolls
    } and { $channels ->
        [one] 1 channel
       *[other] { $channels } channels
    }. Double-click an instrument lane to open the Piano Roll.
worker-hs-imported-instruments =
    Imported { $instruments ->
        [one] 1 piano roll
       *[other] { $instruments } piano rolls
    }. Double-click an instrument lane to open the Piano Roll.
worker-project-creation-cancelled = Project creation cancelled.

dialog-choose-song-audio = Choose song audio
audio-choice-warning = This mapset uses more than one song audio file (for example, rate-changed or practice difficulties). Choose which song audio and base timing this project should use.
audio-choice-from-imported = From imported difficulty
audio-choice-most-diffs = Most difficulties
audio-choice-used-by =
    { $count ->
        [one] Used by { $count } difficulty: { $diffs }
       *[other] Used by { $count } difficulties: { $diffs }
    }
audio-choice-continue = Continue
audio-choice-create = Create project
audio-choice-combo-item =
    { $count ->
        [one] { $file } ({ $count } diff)
       *[other] { $file } ({ $count } diffs)
    }
project-song-audio = Song audio
project-song-audio-help = This mapset uses more than one song audio file. Choose which song and base timing the Base layer uses; switching to another difficulty still plays its own audio.
project-stem-inactive-on-diff = Not active on this difficulty (stem is for { $ref }; this difficulty plays { $diff }).
rail-stem-other-audio-hint = Drum stem is for { $ref }; this difficulty plays { $diff }

# --- v1.5.0 Default hitnormal & Sample shaping ---
# Project settings: what objects no hit lands on play.
project-fallback = Fallback
project-default-hitnormal = Default hitnormal
project-dh-sound = Sound
project-dh-custom = Custom sample…
project-dh-preview = Play the default hitnormal
project-dh-set = Sample set
project-dh-set-auto-hint = Play in the set the difficulty gives the object
project-dh-volume = Volume
# The default hitnormal is as loud as the hit it plays under.
project-dh-volume-match = Match hit
project-dh-volume-match-hint = As loud as the hit it plays under
project-dh-volume-fixed = Fixed
project-dh-volume-fixed-hint = Always this loud
project-dh-layer = Also layer under other hitnormals
project-dh-layer-hint = Mix it in under hits that already have a hitnormal channel too
project-dh-help = osu! always plays a hitnormal. This one plays under whistles, finishes and claps with no hitnormal channel, and on empty objects when it is the fallback.
export-default-hitnormal = Default hitnormal
export-default-hitnormal-help = Plays under additions with no hitnormal channel, and on empty objects when it is the fallback.
export-dh-match-hit = matches the hit
export-dh-layered = also under hitnormals
export-summary-default-hitnormal = default hitnormal changed
worker-dialog-default-hitnormal = Choose a default hitnormal
channel-fx-file-only = Gain, trim and speed work on custom sample files.
channel-fx-wave = Shaped sample
channel-fx-wave-hint = Click to play. Drag the edges to trim, the top corner to fade out.
channel-fx-start-handle = Trim start
channel-fx-end-handle = Trim end
channel-fx-fade-handle = Fade-out length
channel-fx-expand = Open a wider waveform
channel-fx-window = Sample waveform · { $name }
channel-fx-peak = Peak { $db } dB
# Gain pushes the sample past 0 dB; it is cut flat.
channel-fx-clip = CLIP +{ $db } dB
# Gain pushes the sample past 0 dB; it is rounded off.
channel-fx-soft = SOFT +{ $db } dB
channel-fx-length = { $ms } ms
channel-fx-late-peak = Late peak (> 5 ms)
channel-fx-late-peak-hint = The impact comes more than 5 ms in, which the ranking criteria flag. Trim the start.
channel-fx-short = < 25 ms
channel-fx-short-hint = Shorter than 25 ms, which the ranking criteria flag. Auto-fix pads it with silence on export.
channel-fx-gain = Gain
channel-fx-normalize = Normalize
channel-fx-normalize-hint = Set the gain so the trimmed sample peaks at 0 dB
channel-fx-soft-clip = Soft clip
channel-fx-soft-clip-hint = Round off peaks past 0 dB instead of cutting them flat
channel-fx-reset = Reset
channel-fx-reset-hint = Undo all shaping on this sample
channel-fx-trim-speed = Trim & speed
channel-fx-start = Start
channel-fx-end = End
channel-fx-fade = Fade out
channel-fx-anti-click = 2 ms fade-in
channel-fx-anti-click-hint = A tiny fade at the start, against clicks
channel-fx-speed = Speed
# Pitch shift in semitones.
channel-fx-semitones = { $st } st
channel-fx-keep-pitch = Keep pitch
channel-fx-keep-pitch-hint = Change the length, not the pitch. The attack stays as it is.
channel-fx-rendered = Shaped, so the export renders this sample instead of copying the file as it is.

# --- v1.5.0 Edge auto-scroll & Precise volume ---
key-click-percent = Click %
mixer-channel-value = { $channel } volume value
canvas-bubble-type = Double-click: type
rail-set-volume = Set volume…
rail-volume-value-of = Volume value of { $channel }

# --- v1.5.0 FL-style patterns ---
notice-in-place-locked = Only the spotlighted span is editable. Press Esc to finish editing in place
notice-pick-a-pattern = Pick a pattern first, in the Browser's Patterns list
notice-clips-paste-base = Clips live on the Base layer. Switch to Base to paste them
canvas-from-pattern = From pattern “{ $pattern }”
clips-do-toggle = Add to or take out of the selection
clips-do-clone = Copy it there
clips-do-stamp = Place the active pattern
clips-do-paint = Paint the active pattern
clips-do-box = Select clips
clips-copied =
    { $count ->
        [one] hitsounds-rs: 1 clip copied
       *[other] hitsounds-rs: { $count } clips copied
    }
clips-active-pattern = Active pattern: { $pattern }
clips-active-pattern-hint = The pattern a click or paint on the Clips strip places
clips-in-place-banner =
    { $count ->
        [one] Editing “{ $pattern }” (used by 1 clip)
       *[other] Editing “{ $pattern }” (used by { $count } clips)
    }
clips-in-place-grid = Step grid
clips-in-place-done = Done ({ $key })
clips-edit-in-place = Edit in place
clips-paste-here = Paste clips here
pattern-switch = Pattern
pattern-loop = Loop
pattern-stop-loop = Stop
pattern-loop-hint = Play the pattern in a loop at the tempo at the playhead. Space stops it
pattern-in-place-hint = Edit a clip of this pattern on the timeline lanes
pattern-double = ×2
pattern-double-hint = Double the length; the steps repeat in the new half
pattern-clear = Clear
pattern-clear-hint = Remove every step
pattern-mute = Mute { $channel }
pattern-solo = Solo { $channel }
browser-tab-samples = Samples
browser-tab-patterns = Patterns
browser-tab-samples-hint = The sample library
browser-tab-patterns-hint = The project's patterns
browser-new-pattern = New pattern
browser-patterns-base-only = Patterns are placed on the Base layer.
browser-no-patterns = No patterns yet.
browser-loop = Loop { $pattern }
browser-stop-loop = Stop looping { $pattern }
browser-rename-pattern = Rename
browser-duplicate-pattern = Duplicate pattern
keys-action-duplicate-clip = Duplicate the selected clips
palette-duplicate-clip = Duplicate selected clips
palette-loop-pattern = Loop the active pattern
palette-stop-pattern-loop = Stop the pattern loop
menu-duplicate-clip = Duplicate clips
help-sheet-stamp-pattern = Place the active pattern
help-sheet-click-or-paint-the-clips-strip = Click or paint the Clips strip
help-sheet-clone-clip = Copy a clip
help-sheet-duplicate-clip = Duplicate clips right after
help-sheet-trim-clip = Trim a clip's start
help-sheet-drag-its-left-edge = Drag its left edge

menu-delete-clips = Delete selected clips
menu-copy-clips = Copy selected clips
menu-cut-clips = Cut selected clips
help-sheet-volume-entry = Click % under a fader or right-click a rack knob
help-sheet-fine-volume = { $shift }+drag: fine · { $shift }+wheel: bigger steps
help-sheet-expand-wave = Click the arrow in the corner
help-sheet-gain = Drag or type 10–400%
help-sheet-trim-speed = Expand to enter times and speed or keep pitch
help-sheet-pattern-picker = Pick a pattern
help-sheet-picker-location = Browser › Patterns or the Clips dropdown
help-sheet-clip-select = { $ctrl }+click to toggle, or drag a box with Select
help-sheet-clip-clipboard = Copy / cut / paste clips on Base
help-sheet-in-place = Right-click a clip, then edit the lit span. Esc to finish

## Hitsound templates (D-216)

browser-tab-templates = Templates
browser-tab-templates-hint = Channel setups to reuse in any project
# The starter kit's channel names stay in English in every language.
template-starter-kit = Starter drum kit
# The heading over the templates that come with the app.
template-built-in = Built-in
template-none = No saved templates yet.
template-help = Double-click a template to add its channels.
template-search = Search templates
template-no-match = No templates match.
template-channels =
    { $count ->
        [one] { $count } channel
       *[other] { $count } channels
    }
template-samples =
    { $count ->
        [one] { $count } sample
       *[other] { $count } samples
    }
# The setup is the project's sample channels with their groups and samples.
template-save-setup = Save current setup
template-save-as = Save current setup as template
template-save-disabled-import = Finish or cancel the import first
template-save-disabled-empty = Add a sample channel first
template-save-disabled-instruments = Templates save sample channels only
template-open-folder = Open templates folder
template-rescan = Rescan templates
template-expand = Show the channels of { $template }
template-collapse = Hide the channels of { $template }
template-add = Add to project
template-add-hint = Add its channels below yours, as one undo step
template-add-layout = Add without samples
template-without-samples = Without samples
template-add-layout-hint = Add only its channels and groups, using skin samples
# One channel of an open template, from its own menu.
template-add-channel = Add channel to project
template-add-channel-layout = Add without sample
# What dragging a template or its channel does, then what letting go of it does.
template-do-drop = Drop on the timeline
template-drop = Drop to add channels below yours
template-drop-channel = Drop to add channel below yours
template-update = Update from current setup…
template-update-ask =
    { $new ->
        [one] Replace { $template } ({ $old }) with this project's { $new } channel?
       *[other] Replace { $template } ({ $old }) with this project's { $new } channels?
    }
template-update-yes = Replace
template-delete = Delete…
template-delete-ask = Delete { $template } and its samples?
template-delete-yes = Delete
template-default-hitnormal-hint = Applied with samples when the project uses its default hitnormal
template-fallback-hint = Applied when the project has no fallback yet
template-slider-sounds-hint = Applied with samples when the project uses default slider sounds
# A menu that lists the templates to add.
template-from = From template
template-use = Use template
rail-save-group-template = Save group as template
palette-add-template = Add template: { $template }
palette-save-template = Save setup as template
palette-rescan-templates = Rescan templates
busy-adding-template = Adding template
busy-saving-template = Saving template
busy-updating-templates = Updating templates
worker-no-templates-folder = This computer has no app data folder to keep templates in.
worker-template-added =
    { $count ->
        [one] Added { $template } ({ $count } channel)
       *[other] Added { $template } ({ $count } channels)
    }
worker-template-added-layout =
    { $count ->
        [one] Added { $template } ({ $count } channel, without samples)
       *[other] Added { $template } ({ $count } channels, without samples)
    }
worker-template-channel-added = Added { $channel } from { $template }
worker-template-channel-added-layout = Added { $channel } from { $template } (without sample)
worker-template-channel-gone = That channel isn't in the template any more.
# These follow "Added …" when the template also set the project's own sounds.
worker-template-hitnormal = Default hitnormal set
worker-template-fallback = Fallback set
worker-template-sliders = Slider sounds set
worker-template-saved = Saved { $template }
worker-template-updated = Updated { $template }
# Follows "Saved …" or "Updated …": templates hold sample channels only.
worker-template-left-out =
    { $count ->
        [one] Left out { $count } instrument channel
       *[other] Left out { $count } instrument channels
    }
worker-template-deleted = Deleted { $template }
worker-templates-found =
    { $count ->
        [0] No saved templates
        [one] { $count } saved template
       *[other] { $count } saved templates
    }
worker-templates-skipped =
    { $count ->
        [one] Skipped { $count } that can't be read ({ $names })
       *[other] Skipped { $count } that can't be read ({ $names })
    }
help-sheet-template-save = Browser › Templates or the Edit menu
help-sheet-template-add = Double-click it, or drag it onto the timeline
help-sheet-template-add-channel = Add one channel of a template
help-sheet-template-open-and-add = Open the template, then double-click or drag the channel
help-sheet-template-hear = Hear a template's channel
help-sheet-template-open-and-click = Open the template and click the channel
help-sheet-template-change = Rename, update or delete a template
