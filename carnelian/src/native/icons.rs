//! The icons of what buttons and tools are for.

use gtk::prelude::*;
use studio_core::studio::{Element, Kind, Role};

/// Labels that are signs rather than words: their icon says the same.
const SIGNS: [&str; 3] = ["+", "-", "..."];

/// The label of a button that takes a field's value away.
const CLEAR_VALUE: &str = "Clear value";

/// The icon of a role; nothing for what shows its text.
pub fn icon_of(role: Role) -> Option<&'static str> {
   let icon = match role {
      Role::None => return None,
      Role::Add => "list-add-symbolic",
      Role::Duplicate => "edit-copy-symbolic",
      Role::Rename => "document-edit-symbolic",
      Role::Remove => "list-remove-symbolic",
      Role::Up => "go-up-symbolic",
      Role::Down => "go-down-symbolic",
      Role::Clear => "edit-clear-symbolic",
      Role::Browse => "document-open-symbolic",
      Role::Play => "media-playback-start-symbolic",
      Role::Stop => "media-playback-stop-symbolic",
      Role::First => "media-skip-backward-symbolic",
      Role::Previous => "go-previous-symbolic",
      Role::Next => "go-next-symbolic",
      Role::Paint => "document-edit-symbolic",
      Role::Rectangle => "studio-rectangle-symbolic",
      Role::Fill => "studio-fill-symbolic",
      Role::Empty => "studio-empty-symbolic",
      Role::Erase => "studio-eraser-symbolic",
      Role::Pick => "color-select-symbolic",
      Role::Area => "studio-area-symbolic",
      Role::Event => "emoji-flags-symbolic",
      Role::Object => "avatar-default-symbolic",
      Role::Override => "studio-layers-symbolic",
   };
   Some(icon)
}

/// The icon a button of a form shows instead of its text. Buttons that change something say what in words.
pub fn icon_in_form(element: &Element) -> Option<&'static str> {
   let is_sign = SIGNS.contains(&element.label.as_str());
   let is_playback = matches!(
      element.role,
      Role::Play | Role::Stop | Role::First | Role::Previous | Role::Next
   );
   let shows_icon = element.kind == Kind::Toggle || is_sign || is_playback || element.label == CLEAR_VALUE;
   icon_of(element.role).filter(|_| shows_icon)
}

/// Puts an icon on a button, and its text into the tip and what a screen reader says.
pub fn show_icon(
   button: &(impl IsA<gtk::Button> + IsA<gtk::Widget> + IsA<gtk::Accessible>),
   icon: &str,
   label: &str,
   tip: &str,
) {
   button.set_icon_name(icon);
   let has_words = !SIGNS.contains(&label);
   let text = match (has_words, tip.is_empty()) {
      (true, true) => label.to_string(),
      (true, false) => format!("{label}\n{tip}"),
      (false, _) => tip.to_string(),
   };
   button.set_tooltip_text(Some(&text).filter(|text| !text.is_empty()).map(String::as_str));
   button.update_property(&[gtk::accessible::Property::Label(label)]);
}
