# hitsounds-rs interface text: English, the source and fallback (D-150, D-151).
# Every other locale file has exactly these keys and arguments; the tests in
# src/i18n.rs check it. Keep osu! terms such as hitnormal and .osu as they are (D-153).

## Language picker, pinned above the App settings tabs (D-150)

language-label = Language
language-hint = The language of the interface. Each language is listed in its own name, so you can always find yours.
# $language is the native name of the language Windows uses, such as 日本語.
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
menu-add-starter-drum-kit = Add starter drum kit
menu-rename-selected-channel = Rename selected channel
menu-view = View
menu-zoom-in = Zoom in
menu-zoom-out = Zoom out
# The shortcut column for Zoom in and Zoom out: scroll the mouse wheel with Alt held.
menu-zoom-in-gesture = Alt+Wheel up
menu-zoom-out-gesture = Alt+Wheel down
menu-fit-the-whole-song = Fit the whole song
menu-follow-the-playhead = Follow the playhead
menu-keep-the-playhead-in-place = Keep the playhead in place
menu-show-the-waveform = Show the waveform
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
project-fallback-channel = Fallback channel
# No fallback channel.
project-none = None
project-plays-on-every-object-that = Plays on every object that no hit lands on. Each difficulty can choose its own in the Difficulty panel.
project-hitnormal-under-lone-additions = Hitnormal under lone additions
project-osu-always-plays-a-hitnormal = osu! always plays a hitnormal. When a whistle, finish or clap has no hitnormal channel under it, this one plays, in preview and export. The difficulty's set is the one its greenlines give the object, so a lone drum clap on a soft map plays over soft-hitnormal. The base layer borrows the first difficulty's greenlines.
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
project-onnx-runtime-onnxruntime-dll-is = ONNX Runtime (onnxruntime.dll) is missing next to hitsounds-rs. Reinstall it to separate.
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
settings-no-osu-install-was-found = No osu! install was found in the usual place
settings-use-the-osu-install = Use the osu! install
settings-forget-this-folder-and-use = Forget this folder and use the Songs folder of your osu! install, if there is one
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
settings-onnx-runtime-onnxruntime-dll-is = ONNX Runtime (onnxruntime.dll) is missing next to hitsounds-rs, so separation is unavailable.
# make-drums-model.ps1 is a file name; keep it.
settings-make-drums-model-ps1-made = make-drums-model.ps1 made a model:
settings-use-this-model = Use this model
settings-hitsounds-rs-loads-the-file = hitsounds-rs loads the file once to check it is the drums model
settings-1-write-the-script-explorer = 1. Write the script. Explorer opens on it.
settings-make-the-model-script = Make the model script…
settings-2-right-click-make-drums = 2. Right-click make-drums-model.ps1 and choose Run with PowerShell.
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
settings-adding-a-volume-point-takes = Adding a volume point takes Ctrl+click, so a stray click can't change the curve. Turn this on to add points with a plain click; Ctrl+Z undoes one added by mistake.
settings-add-volume-points-with-a = Add volume points with a plain click
settings-interface-scale = Interface scale
settings-makes-text-and-controls-larger = Makes text and controls larger or smaller, on top of the Windows display scale. The Larger and Smaller interface keys (Ctrl+= and Ctrl+- unless you changed them) step through the sizes.
settings-the-window-would-not-fit = The window would not fit on this display at this size
# Heading for the reduce-motion (animation) settings.
settings-motion = Motion
settings-reduce-motion = Reduce motion
settings-follow-the-windows-setting = Follow the Windows setting
settings-following-the-windows-animation-setting = Following the Windows animation setting.
settings-keyboard-shortcuts = Keyboard shortcuts
settings-search-shortcuts = Search shortcuts
settings-clear-the-search = Clear the search
settings-click-change-and-press-the = Click Change and press the new key, with Ctrl, Shift or Alt if you like. A key that another action uses moves to the new one. Esc, Ctrl+C, Ctrl+X and Ctrl+V can't be changed.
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
help-sheet-delete-the-selection = Delete the selection
help-sheet-select-all = Select all
help-sheet-clear-the-selection = Clear the selection
help-sheet-copy-cut-the-selection = Copy / cut the selection
help-sheet-paste-at-the-playhead = Paste at the playhead
help-sheet-tools = Tools
help-sheet-select-box-select-only = Select: box select only
help-sheet-draw-place-and-move = Draw: place and move
help-sheet-paint-drag-to-fill-every = Paint: drag to fill every snap step
help-sheet-delete-click-or-drag-over = Delete: click or drag over hits
help-sheet-listening = Listening
help-sheet-play-pause = Play / pause
help-sheet-go-to-the-start = Go to the start
help-sheet-previous-next-bookmark = Previous / next bookmark
help-sheet-bookmark-keys-on-another-keyboard = Bookmark keys on another keyboard layout
help-sheet-rebind-in-app-settings-shortcuts = Rebind in App settings › Shortcuts
help-sheet-song-or-drum-stem = Song or drum stem
# Jump the playhead to a time.
help-sheet-seek = Seek
help-sheet-click-the-ruler-or-waveform = Click the ruler or waveform
help-sheet-step-by-snap-four-steps = Step by snap / four steps
help-sheet-wheel-shift-wheel = Wheel / Shift+wheel
# Mouse gestures with a held key, shown as keycaps.
help-sheet-ctrl-click = Ctrl+click
help-sheet-alt-wheel = Alt+wheel
help-sheet-ctrl-wheel = Ctrl+wheel
help-sheet-zoom-at-the-pointer = Zoom at the pointer
help-sheet-change-the-snap-divisor = Change the snap divisor
help-sheet-channels = Channels
help-sheet-mute-solo = Mute / solo
help-sheet-click-right-click-the-light = Click / right-click the light
help-sheet-volume = Volume
help-sheet-drag-the-knob = Drag the knob
help-sheet-rename = Rename
help-sheet-double-click-the-name = Double-click the name
help-sheet-change-priority = Change priority
help-sheet-drag-the-row-handle = Drag the row handle
help-sheet-channel-menu = Channel menu
help-sheet-right-click-the-name = Right-click the name
help-sheet-scroll-channels = Scroll channels
help-sheet-wheel-over-the-rack = Wheel over the rack
help-sheet-hit-volume = Hit volume
help-sheet-add-a-point = Add a point
help-sheet-move-a-point = Move a point
help-sheet-drag-it = Drag it
help-sheet-switch-ramp-and-step = Switch ramp and step
help-sheet-click-a-point = Click a point
help-sheet-delete-a-point = Delete a point
help-sheet-difficulties = Difficulties
help-sheet-next-previous-issue = Next / previous issue
help-sheet-add-a-hit-on-an = Add a hit on an object
help-sheet-right-click-the-objects-lane = Right-click the Objects lane
help-sheet-mute-or-replace-a-channel = Mute or replace a channel
help-sheet-right-click-its-name = Right-click its name
help-sheet-panels-and-files = Panels and files
help-sheet-channel-settings = Channel settings
help-sheet-difficulty-review = Difficulty review
help-sheet-browser = Browser
help-sheet-mixer = Mixer
help-sheet-piano-roll = Piano roll
help-sheet-show-or-hide-the-waveform = Show or hide the waveform
help-sheet-export = Export
help-sheet-command-palette = Command palette
help-sheet-new-open-project = New / open project
help-sheet-save-close-project = Save / close project
help-sheet-undo-redo = Undo / redo
help-sheet-app-settings = App settings
help-sheet-interface-scale-larger-smaller = Interface scale larger / smaller
help-sheet-interface-scale-100 = Interface scale 100%
help-sheet-this-sheet = This sheet
help-sheet-no-key = No key
help-sheet-change-any-key-in-app = Change any key in App settings, under Keyboard shortcuts.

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
keys-reserved-clipboard = Ctrl+C, Ctrl+X and Ctrl+V stay copy, cut and paste.
keys-reserved-escape = Esc always cancels and closes.
keys-reserved-tab = Tab moves between controls.
# Ctrl+Shift+Alt+H opens a hidden Easter egg; keep it coy.
keys-reserved-encore = That one is taken.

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
palette-choose-skin = Choose skin folder
palette-add-library = Add sample library folder
palette-back-to-editor = Back to the editor
palette-save = Save project
palette-go-to-start = Go to start
palette-next-issue = Next issue
palette-previous-issue = Previous issue
palette-edit-base-layer = Edit the base layer
palette-add-channel = Add channel
palette-add-starter-kit = Add starter drum kit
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
mapsets-no-songs-body = hitsounds-rs lists the mapsets in it so you can pick one by name. No osu! install was found in the usual place, so choose the folder once; it's kept in App settings.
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
# Whistle, finish or clap with no hitnormal under it.
export-lone-additions = Lone additions
export-lone-additions-help = The hitnormal osu! plays under a whistle, finish or clap with no hitnormal channel.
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
export-summary-lone-additions = lone additions changed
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
# Title of the Windows dialog shown after the window has closed.
update-exit-title = hitsounds-rs update
update-exit-waiting = hitsounds-rs { $version } will install when every hitsounds-rs window is closed.
update-exit-failed = hitsounds-rs { $version } could not be installed: { $error }
update-exit-retry = hitsounds-rs will try again the next time it closes.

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
