//! Where the user can go: the pages and their tabs or panels in one list.

/// Between a page's id and its part's in a place's id.
const MARK: char = '\u{1F}';

/// A part of a page that shows alone, such as a tab.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Part {
   /// What [`super::super::Page::show_part`] calls it.
   pub id: String,
   /// What the user reads.
   pub title: String,
   /// The title of the group it is in (empty: none).
   pub group: String,
   /// What hovering shows.
   pub tip: String,
}

/// An entry of the navigation list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Place {
   /// What to give [`super::super::StudioWindow::go_to`].
   pub id: String,
   /// The page it belongs to.
   pub page: String,
   /// What the user reads.
   pub title: String,
   /// The title of the group it is in (empty: none).
   pub group: String,
   /// What hovering shows.
   pub tip: String,
   /// Whether it is a part of the page before it in the list.
   pub is_part: bool,
   /// Whether the page has changes that are not saved.
   pub is_dirty: bool,
}

/// The id of a page's part, or of a page without parts.
pub fn place_id(page: &str, part: Option<&str>) -> String {
   match part {
      Some(part) => format!("{page}{MARK}{part}"),
      None => page.to_string(),
   }
}

/// The page and the part an id names.
pub fn place_of(id: &str) -> (&str, Option<&str>) {
   match id.split_once(MARK) {
      Some((page, part)) => (page, Some(part)),
      None => (id, None),
   }
}
