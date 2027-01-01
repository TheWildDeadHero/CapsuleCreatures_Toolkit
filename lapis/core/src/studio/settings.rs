//! What the Studio remembers between two runs: recent files, last folders, programs. One file for both applications,
//! in the user's configuration folder.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use crate::json::{self, Json};

/// The settings' folder in the configuration folder, and their file.
const PLACE: [&str; 2] = ["capsulecreatures-studio", "settings.json"];

/// The key of the files opened last.
const RECENT: &str = "recent";

/// Most files remembered.
const MOST_RECENT: usize = 8;

/// The settings. Changes are written at once; where that fails they last until the application closes.
#[derive(Debug, Default)]
pub struct Settings {
   /// Their file; none: they are kept in memory only, as for tests.
   file: Option<PathBuf>,
   values: RefCell<Json>,
}

impl Settings {
   /// The user's settings.
   pub fn load() -> Self {
      let given = |name: &str| {
         std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
      };
      let folder = given("XDG_CONFIG_HOME").or_else(|| Some(given("HOME")?.join(".config")));
      folder.map_or_else(Self::default, |folder| {
         Self::from_file(folder.join(PLACE.iter().collect::<PathBuf>()))
      })
   }

   /// The settings in a file, which may not be there yet.
   pub fn from_file(file: PathBuf) -> Self {
      Self {
         values: RefCell::new(Self::read(&file)),
         file: Some(file),
      }
   }

   /// A damaged file counts as an empty one.
   fn read(file: &Path) -> Json {
      json::load(file)
         .ok()
         .filter(|values| values.as_object().is_some())
         .unwrap_or_else(|| Json::object([]))
   }

   /// A remembered text.
   pub fn text(&self, key: &str) -> Option<String> {
      self.values.borrow().text(key).map(str::to_string)
   }

   /// Remembers a text; an empty one is forgotten.
   pub fn set_text(&self, key: &str, text: &str) {
      if self.text(key).unwrap_or_default() != text {
         self.set(key, Some(text).filter(|text| !text.is_empty()).map(Json::from));
      }
   }

   fn set(&self, key: &str, value: Option<Json>) {
      // Another window may have written meanwhile: only this value changes.
      let mut values = match &self.file {
         Some(file) if file.is_file() => Self::read(file),
         _ => self.values.borrow().clone(),
      };

      if values.as_object().is_none() {
         values = Json::object([]);
      }

      match value {
         Some(value) => values.set(key, value),
         None => {
            values.remove(key);
         }
      }

      if let Some(file) = &self.file {
         let folder = file.parent().unwrap_or(Path::new(""));
         let _ = std::fs::create_dir_all(folder);
         let _ = json::save(file, &values);
      }

      self.values.replace(values);
   }

   /// The files opened last that still exist, newest first.
   pub fn recent_files(&self) -> Vec<PathBuf> {
      let values = self.values.borrow();
      values
         .entries(RECENT)
         .iter()
         .filter_map(Json::as_text)
         .map(PathBuf::from)
         .filter(|path| path.is_file())
         .take(MOST_RECENT)
         .collect()
   }

   /// Puts a file at the top of the files opened last.
   pub fn remember_file(&self, file: &Path) {
      let mut files = vec![file.to_path_buf()];
      files.extend(self.recent_files().into_iter().filter(|known| known != file));
      let texts = files
         .iter()
         .take(MOST_RECENT)
         .map(|path| path.to_string_lossy().into_owned());
      self.set(RECENT, Some(Json::array(texts)));
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn settings_last() {
      let folder = std::env::temp_dir().join(format!("studio-settings-{}", std::process::id()));
      let _ = std::fs::remove_dir_all(&folder);
      let file = folder.join("deep/settings.json");
      let settings = Settings::from_file(file.clone());
      assert_eq!(settings.text("viewer"), None);
      settings.set_text("viewer", "/bin/true");
      settings.remember_file(&file);
      settings.remember_file(&folder.join("gone.json"));
      settings.remember_file(&file);

      let again = Settings::from_file(file.clone());
      assert_eq!(again.text("viewer").as_deref(), Some("/bin/true"));
      assert_eq!(again.recent_files(), std::slice::from_ref(&file));

      again.set_text("viewer", "");
      assert_eq!(Settings::from_file(file.clone()).text("viewer"), None);

      // A damaged file is an empty one.
      std::fs::write(&file, "{").unwrap();
      assert!(Settings::from_file(file).recent_files().is_empty());
      std::fs::remove_dir_all(folder).unwrap();
   }

   #[test]
   fn settings_without_a_file_stay_in_memory() {
      let settings = Settings::default();
      settings.set_text("a", "b");
      assert_eq!(settings.text("a").as_deref(), Some("b"));
   }
}
