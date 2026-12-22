//! The drum stem: separating it, and noticing that its song changed (D-72, D-73).

use super::{FileStamp, Session};
use crate::separation::{self, SeparatedStem};
use hs_core::{Edit, StemOrigin};
use std::path::Path;

impl Session {
    /// Re-hashes the song when the stem is a separated one and the song file changed.
    pub(super) fn hash_song(&mut self) {
        if self.project.audio.stem_origin.is_none() {
            return;
        }
        let stamp = self.song().and_then(FileStamp::of);
        if self.song_hash.as_ref().map(|(s, _)| s) == stamp.as_ref() {
            return;
        }
        self.song_hash = stamp.and_then(|stamp| {
            let hash = separation::sha256_file(&stamp.path).ok()?;
            Some((stamp, hash))
        });
    }

    pub(super) fn stem_song_hashes(&self, song: Option<&Path>) -> Option<(&str, &str)> {
        let StemOrigin::Separated { song_sha256, .. } = self.project.audio.stem_origin.as_ref()?;
        let (stamp, hash) = self.song_hash.as_ref()?;
        (stamp.path == song?).then_some((song_sha256.as_str(), hash.as_str()))
    }

    /// The song changed since its stem was separated (D-73).
    pub(super) fn stem_song_changed(&self) -> bool {
        self.stem_song_hashes(self.song())
            .is_some_and(|(stem_hash, song_hash)| stem_hash != song_hash)
    }

    /// The stem was separated from this song but is not its length: it came from an
    /// older decode that dropped frames, so it drifts against the song (D-111).
    pub(super) fn stem_length_differs(&self) -> bool {
        self.stem_song_hashes(self.song())
            .is_some_and(|(stem_hash, song_hash)| stem_hash == song_hash)
            && self.playback.stem_length_differs()
    }

    /// What a drum separation needs (D-70). `model` is the user's ONNX export (D-71),
    /// `runtime` the bundled `onnxruntime.dll`. Run the request on its own thread
    /// ([`separation::Separation`]) and pass its result to [`Self::apply_separation`].
    pub fn separation_request(
        &self,
        model: &Path,
        runtime: &Path,
    ) -> Result<separation::Request, String> {
        let song = self
            .song()
            .ok_or("The reference difficulty has no readable song (AudioFilename) to separate.")?;
        if !model.is_file() {
            return Err(format!(
                "The drums model {} is missing. Choose it again in Settings.",
                model.display()
            ));
        }
        if !runtime.is_file() {
            return Err(format!(
                "ONNX Runtime is missing ({}). Reinstall hitsounds-rs to separate stems.",
                runtime.display()
            ));
        }
        let known = std::iter::once(&self.project)
            .chain(std::iter::once(&self.saved))
            .chain(self.history.states())
            .filter_map(|p| Some((p.audio.stem.clone()?, p.audio.stem_origin.clone()?)))
            .filter(|(p, _)| {
                self.trust
                    .allows(&hs_core::paths::join_stored(self.root(), p))
            })
            .collect();
        Ok(separation::Request {
            root: self.root().to_path_buf(),
            song: song.to_path_buf(),
            model: model.to_path_buf(),
            runtime: runtime.to_path_buf(),
            known,
        })
    }

    /// Makes a finished separation the project's stem, as one undo step (D-72).
    pub fn apply_separation(&mut self, stem: &SeparatedStem) -> Result<(), String> {
        if stem.root != self.root() {
            return Err("The separated stem belongs to another project.".into());
        }
        if self.song() != Some(stem.song.as_path()) {
            return Err("The song changed while separating. Separate it again.".into());
        }
        self.edit(&Edit::SetStem {
            path: Some(stem.path.clone()),
            origin: Some(stem.origin.clone()),
        })
    }
}
