//! The texts an asset manifest holds itself: single ones, and the credits, whose pages are pairs of a heading and
//! names.

use crate::assets::manifest;
use crate::compilers::text_encoder::CodePage;
use crate::error::Outcome;
use crate::json::{Json, plain, repr, repr_text};
use crate::python_text::{is_space, stripped};
use crate::refuse;

use super::code_pages::{cells, unmapped};

/// Beginning of the credits' keys.
pub const CREDITS_PREFIX: &str = "CREDITS";

/// Characters across the screen.
pub const SCREEN_COLUMNS: usize = 30;

/// Rows of names on a page of the credits.
pub const CREDITS_NAMES_ROWS: usize = 4;

/// Digits of a page's number, at least.
const CREDITS_DIGITS: usize = 2;

/// Begins a message that keeps a text from being saved.
pub const ERROR_MARK: &str = "error:";

/// What is wrong with a text shown in the fixed-width font: characters the page lacks, lines and rows that do not
/// fit. The messages that begin with [`ERROR_MARK`] keep it from being compiled.
pub fn check_text(text: &str, columns: i64, rows: Option<usize>, page: &CodePage) -> Vec<String> {
   let mut found = Vec::new();
   let mut bad = unmapped(page, text);
   bad.sort_unstable();

   if !bad.is_empty() {
      let bad: Vec<String> = bad.iter().map(|character| repr_text(character)).collect();
      found.push(format!(
         "{ERROR_MARK} not in the code page {}: {}",
         repr_text(&page.id),
         bad.join(" ")
      ));
   }

   let lines: Vec<&str> = text.split('\n').collect();

   for (number, line) in lines.iter().enumerate() {
      let width = cells(page, line).len();

      if width as i64 > columns {
         found.push(format!(
            "line {} is {width} characters; {columns} fit",
            number + 1
         ));
      }
   }

   if let Some(rows) = rows.filter(|&rows| lines.len() > rows) {
      found.push(format!("{} lines; {rows} fit", lines.len()));
   }

   found
}

/// Sets a text, adding it when it is new.
pub fn set_text(data: &mut Json, key: &str, text: &str) -> Outcome<()> {
   let Some(asset) = manifest::find(data, key) else {
      let asset = Json::object([
         ("key", key.into()),
         ("kind", "text".into()),
         ("text", text.into()),
      ]);
      return manifest::add(data, asset, None);
   };

   if asset.text("kind") != Some("text") {
      refuse!(
         "{} is a {}, not a text",
         repr_text(key),
         plain(asset.get("kind").unwrap_or(&Json::Null))
      );
   }

   manifest::get_mut(data, key)?.set("text", text);
   Ok(())
}

/// A page of the credits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CreditsPage {
   /// Its heading.
   pub heading: String,
   /// Its names, one per line.
   pub names: String,
}

/// Which text of the credits a key is: the page's number, and whether it is the heading.
fn credits_place(key: Option<&str>, prefix: &str) -> Option<(u64, bool)> {
   let key = key?.strip_suffix('\n').or(key)?;
   let head = format!("text:{prefix} ");
   let rest = key
      .get(..head.len())
      .filter(|start| start.to_lowercase() == head.to_lowercase())
      .and(key.get(head.len()..))?;
   let (part, number) = rest.split_once(' ')?;
   let is_number = !number.is_empty() && number.chars().all(|c| c.is_numeric());
   let is_heading = part.eq_ignore_ascii_case("HEAD");

   if !is_number || !(is_heading || part.eq_ignore_ascii_case("NAMES")) {
      return None;
   }

   Some((number.parse().ok()?, is_heading))
}

/// Whether a key is one of the credits' texts.
pub fn is_credits_key(key: &str, prefix: &str) -> bool {
   credits_place(Some(key), prefix).is_some()
}

/// The credits' pages, in their order.
pub fn credits_pages(data: &Json, prefix: &str) -> Vec<CreditsPage> {
   let mut pages = std::collections::BTreeMap::<u64, CreditsPage>::new();

   for asset in manifest::of_kind(data, "text") {
      if let Some((number, is_heading)) = credits_place(asset.text("key"), prefix) {
         let page = pages.entry(number).or_default();
         let text = asset.text("text").unwrap_or_default().to_string();

         if is_heading {
            page.heading = text;
         } else {
            page.names = text;
         }
      }
   }

   pages.into_values().collect()
}

/// Replaces the credits' pages. They go where the first one was, or to the end.
pub fn set_credits_pages(data: &mut Json, pages: &[CreditsPage], prefix: &str) -> Outcome<()> {
   let is_credits =
      |asset: &Json| asset.text("kind") == Some("text") && credits_place(asset.text("key"), prefix).is_some();
   let assets = data.list_or_new("assets");
   let first = assets.iter().position(is_credits);
   assets.retain(|asset| !is_credits(asset));
   let place = first.unwrap_or(assets.len());
   let digits = CREDITS_DIGITS.max(pages.len().to_string().len());
   let texts = pages.iter().enumerate().flat_map(|(i, page)| {
      [("HEAD", &page.heading), ("NAMES", &page.names)].map(|(part, text)| {
         Json::object([
            ("key", format!("text:{prefix} {part} {:0digits$}", i + 1).into()),
            ("kind", "text".into()),
            ("text", text.as_str().into()),
         ])
      })
   });
   assets.splice(place..place, texts);

   for at in place..place + pages.len() * 2 {
      let key = data.entries("assets")[at].get("key").cloned();
      manifest::check_new_key(data, key.as_ref(), Some(at))?;
   }

   Ok(())
}

/// Reads credits written as text: pages parted by empty lines, each with its heading first.
pub fn parse_credits(source: &str) -> Vec<CreditsPage> {
   let source = source.replace("\r\n", "\n");
   let mut pages = Vec::new();
   let mut block: Vec<&str> = Vec::new();

   for line in source.split('\n').chain([""]) {
      if !stripped(line).is_empty() {
         block.push(line.trim_end_matches(is_space));
      } else if let Some((heading, names)) = block.split_first() {
         pages.push(CreditsPage {
            heading: stripped(heading).to_string(),
            names: names.join("\n"),
         });
         block.clear();
      }
   }

   pages
}

/// Writes credits as the text [`parse_credits`] reads.
pub fn format_credits(pages: &[CreditsPage]) -> String {
   let page = |page: &CreditsPage| {
      let gap = if page.names.is_empty() { "" } else { "\n" };
      format!("{}{gap}{}", page.heading, page.names)
   };
   let mut text = pages.iter().map(page).collect::<Vec<_>>().join("\n\n");

   if !pages.is_empty() {
      text.push('\n');
   }

   text
}

/// The name of an asset's key for a message.
pub fn key_of(asset: &Json) -> String {
   asset
      .get("key")
      .map_or("None".to_string(), |key| match key.as_text() {
         Some(key) => key.to_string(),
         None => repr(key),
      })
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn credits_go_through_text() {
      let pages = parse_credits("Art \n  Ana\nBo\r\n\n\nMusic\n");
      assert_eq!(pages.len(), 2);
      assert_eq!(
         (pages[0].heading.as_str(), pages[0].names.as_str()),
         ("Art", "  Ana\nBo")
      );
      assert_eq!(format_credits(&pages), "Art\n  Ana\nBo\n\nMusic\n");
   }

   #[test]
   fn credits_keep_their_place() {
      let text =
         |key: &str| Json::object([("key", key.into()), ("kind", "text".into()), ("text", "x".into())]);
      let assets = ["text:A", "text:credits names 07", "text:B"].map(text);
      let mut data = Json::object([("assets", Json::Array(assets.to_vec()))]);
      let pages = vec![CreditsPage::default(); 2];
      set_credits_pages(&mut data, &pages, CREDITS_PREFIX).expect("set");
      let keys: Vec<String> = data.entries("assets").iter().map(key_of).collect();
      assert_eq!(keys[1], "text:CREDITS HEAD 01");
      assert_eq!(keys[4], "text:CREDITS NAMES 02");
      assert_eq!(keys[5], "text:B");
      assert_eq!(credits_pages(&data, CREDITS_PREFIX).len(), 2);
   }
}
