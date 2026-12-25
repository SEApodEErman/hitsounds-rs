//! Typing a new name in place, over the row it names: a channel, a group, a pattern or a
//! template (D-177, D-191, D-206, D-216).

use eframe::egui::{Direction, Key, Layout, Rect, TextEdit, Ui, UiBuilder, text::CCursorRange};
use std::hash::Hash;

/// The name being typed for the thing `id` names.
pub struct InlineRename<T> {
    pub id: T,
    draft: String,
    /// The box still has to take the keyboard.
    opening: bool,
}

impl<T> InlineRename<T> {
    pub fn new(id: T, name: impl Into<String>) -> Self {
        Self {
            id,
            draft: name.into(),
            opening: true,
        }
    }
}

/// Draws the box over `rect` while `slot` renames `id`, and returns whether it did. The
/// old name starts selected, so typing replaces it (D-191). Enter or leaving the box
/// passes a new name to `rename`; Esc, an empty name or the same one keeps the old one.
/// While `ready` is off the app can't take the change, so the box waits with the draft.
pub fn rename_box<T: Hash + PartialEq>(
    ui: &mut Ui,
    slot: &mut Option<InlineRename<T>>,
    id: &T,
    rect: Rect,
    name: &str,
    ready: bool,
    rename: impl FnOnce(String),
) -> bool {
    let Some(typing) = slot.as_mut().filter(|typing| typing.id == *id) else {
        return false;
    };
    let field = ui.id().with(("inline-rename", id));
    let layout = Layout::centered_and_justified(Direction::TopDown);
    let mut output = TextEdit::singleline(&mut typing.draft)
        .id(field)
        .desired_width(rect.width())
        .show(&mut ui.new_child(UiBuilder::new().max_rect(rect).layout(layout)));
    if typing.opening {
        typing.opening = false;
        output.response.request_focus();
        let all = CCursorRange::select_all(&output.galley);
        output.state.cursor.set_char_range(Some(all));
        output.state.store(ui.ctx(), field);
        return true;
    }
    // egui takes the keyboard away on Esc, so the editor's own keys may have used the
    // press by now: it still shows as held this frame.
    let escape = ui.input(|i| i.key_pressed(Key::Escape) || i.key_down(Key::Escape));
    if escape {
        *slot = None;
    } else if !output.response.has_focus() {
        let new = typing.draft.trim();
        let changed = !new.is_empty() && new != name;
        if changed && ready {
            rename(new.to_owned());
        }
        if ready || !changed {
            *slot = None;
        }
    }
    true
}
