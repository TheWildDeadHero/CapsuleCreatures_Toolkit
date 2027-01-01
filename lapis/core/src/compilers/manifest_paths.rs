//! Paths as manifests write them: relative, with '/' between the parts, whatever system reads them.

use std::path::{Component, Path, PathBuf};

pub use super::manifests::is_absolute;

/// A full path without links, "." and ".."; the parts that do not exist are kept as they are.
pub fn resolved(path: &Path) -> PathBuf {
   if let Ok(found) = path.canonicalize() {
      return found;
   }

   let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());

   match (full.parent(), full.components().next_back()) {
      (Some(parent), Some(Component::ParentDir)) => {
         let mut above = resolved(parent);
         above.pop();
         above
      }
      (Some(parent), Some(Component::Normal(name))) => resolved(parent).join(name),
      _ => full,
   }
}

/// Whether a manifest may name a file with this path: relative and with '/' separators.
pub fn is_manifest_path(path: &str) -> bool {
   !path.is_empty() && !is_absolute(path) && !path.contains('\\')
}

/// The path from a folder to a file, with ".." where it climbs.
pub fn relative_to_folder(target: &Path, folder: &Path) -> String {
   let folder = resolved(folder);
   let mut from = folder.components().peekable();
   let mut to = target.components().peekable();

   while from.peek().is_some() && from.peek() == to.peek() {
      from.next();
      to.next();
   }

   let climbs = from.map(|_| "..".to_string());
   let goes = to.map(|part| part.as_os_str().to_string_lossy().into_owned());
   let parts: Vec<String> = climbs.chain(goes).collect();

   if parts.is_empty() {
      ".".to_string()
   } else {
      parts.join("/")
   }
}

/// A path's place inside a folder as manifests write it ("." for the folder itself); nothing when it is outside.
pub fn inside(path: &Path, folder: &Path) -> Option<String> {
   let path = resolved(path);
   let folder = resolved(folder);
   path
      .starts_with(&folder)
      .then(|| relative_to_folder(&path, &folder))
}

/// A path as lists and the command line show it: from the folder when it is inside it, else the full one.
pub fn shown_path(path: &Path, folder: &Path) -> String {
   inside(path, folder).unwrap_or_else(|| resolved(path).to_string_lossy().into_owned())
}

/// A file in a folder the user gave, written plainly: the current folder is left out.
pub fn joined(folder: &Path, name: impl AsRef<Path>) -> PathBuf {
   if folder == Path::new(".") {
      name.as_ref().to_path_buf()
   } else {
      folder.join(name)
   }
}

/// A path the user typed, written plainly: without "." parts, doubled separators and one at the end. "~" is the home
/// folder.
pub fn user_path(text: &str) -> PathBuf {
   let path = plain_path(text);
   let home = std::env::var_os("HOME").filter(|home| !home.is_empty());

   match (path.strip_prefix("~"), home) {
      (Ok(rest), Some(home)) => plain_path(&PathBuf::from(home).join(rest).to_string_lossy()),
      _ => path,
   }
}

/// A path the user typed, written plainly but with "~" as it is.
pub fn plain_path(text: &str) -> PathBuf {
   let parts = Path::new(text).components();
   let path: PathBuf = parts.filter(|part| *part != Component::CurDir).collect();

   if path.as_os_str().is_empty() {
      PathBuf::from(".")
   } else {
      path
   }
}
