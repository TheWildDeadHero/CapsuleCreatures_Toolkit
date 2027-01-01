//! Upgrading a game made with an older release: each data file from its own version to the newest one, a step at a
//! time. The files that change are copied to a folder of the game first.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::PROJECT_FILE;
use crate::error::{Outcome, StudioError, system_message};
use crate::json::{self, Json};
use crate::refuse;

/// The folder in the game that gets the files as they were.
pub const BACKUP_FOLDER: &str = "upgrade-backups";

/// Folders without data files of the game, besides hidden ones.
const SKIPPED_FOLDERS: [&str; 5] = [BACKUP_FOLDER, "build", ".venv", "node_modules", "__pycache__"];

/// Lines of an upgrade that a question shows.
const SHOWN_LINES: usize = 12;

/// What an older version of a kind of file becomes.
pub struct Step {
   /// The kind, such as "capsule.map".
   pub kind: &'static str,
   /// The version it changes; it makes the next one.
   pub from: u32,
   /// The release that brought the next version.
   pub release: &'static str,
   /// What changes, in one sentence.
   pub summary: &'static str,
   /// The change. It may add files beside the document, and lines for the user.
   pub upgrade: fn(&mut Json, &mut Additions) -> Outcome<()>,
}

/// What a step adds besides its document.
#[derive(Default)]
pub struct Additions {
   /// New files: the path from the game's folder and the content.
   pub files: Vec<(PathBuf, Json)>,
   /// Lines for the user.
   pub notes: Vec<String>,
}

/// Every step there is. A release that raises a file's version brings one; none has done so yet.
const STEPS: &[Step] = &[];

/// A file that changes.
struct FileUpgrade {
   /// Its path from the game's folder.
   path: PathBuf,
   data: Json,
   steps: Vec<&'static Step>,
   additions: Additions,
}

/// What an upgrade of a game does.
pub struct Plan {
   game: PathBuf,
   files: Vec<FileUpgrade>,
   /// Files that cannot be read or upgraded, and why.
   pub refused: Vec<String>,
}

/// The kind and version of a data file.
fn schema_of(data: &Json) -> Option<(&str, u32)> {
   let (kind, version) = data.text("schema")?.split_once('/')?;
   let name = kind.strip_prefix("capsule.")?;
   let is_name = !name.is_empty()
      && name
         .chars()
         .all(|c| c.is_ascii_lowercase() || c == '_' || c == '-');
   let is_number = !version.is_empty() && version.bytes().all(|byte| byte.is_ascii_digit());
   let version = version.parse().ok()?;
   (is_name && is_number).then_some((kind, version))
}

/// The game folder of a path: the folder itself, its reference/ folder or its project manifest.
fn game_folder(path: &Path) -> PathBuf {
   let folder = if path.is_file() { path.parent() } else { None }.unwrap_or(path);
   let project = Path::new(PROJECT_FILE);
   let is_reference = folder.file_name() == project.parent().and_then(Path::file_name)
      && folder.join(project.file_name().unwrap_or_default()).is_file();
   let above = folder.parent().filter(|_| is_reference);
   above.unwrap_or(folder).to_path_buf()
}

/// The JSON files of a game, by path.
fn data_files(game: &Path) -> Vec<PathBuf> {
   fn collect(game: &Path, below: &Path, files: &mut Vec<PathBuf>) {
      for entry in fs::read_dir(game.join(below)).into_iter().flatten().flatten() {
         let name = entry.file_name();
         let shown = name.to_string_lossy();
         let path = below.join(&name);

         if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            if !shown.starts_with('.') && !SKIPPED_FOLDERS.contains(&shown.as_ref()) {
               collect(game, &path, files);
            }
         } else if shown.ends_with(".json") {
            files.push(path);
         }
      }
   }

   let mut files = Vec::new();
   collect(game, Path::new(""), &mut files);
   files.sort();
   files
}

/// Upgrades a document with the steps there are for it.
fn upgrade(path: &Path, mut data: Json, steps: &'static [Step]) -> Outcome<Option<FileUpgrade>> {
   let mut taken: Vec<&'static Step> = Vec::new();
   let mut additions = Additions::default();

   while let Some((kind, version)) = schema_of(&data)
      && let Some(step) = steps
         .iter()
         .find(|step| step.kind == kind && step.from == version)
   {
      (step.upgrade)(&mut data, &mut additions)?;
      taken.push(step);

      if schema_of(&data) != Some((step.kind, step.from + 1)) {
         refuse!(
            "{}: the step from {}/{} did not produce {}/{}",
            path.display(),
            step.kind,
            step.from,
            step.kind,
            step.from + 1
         );
      }
   }

   Ok((!taken.is_empty()).then(|| FileUpgrade {
      path: path.to_path_buf(),
      data,
      steps: taken,
      additions,
   }))
}

/// What upgrading a game changes. Nothing is written.
pub fn plan(path: &Path) -> Plan {
   plan_with(path, STEPS)
}

fn plan_with(path: &Path, steps: &'static [Step]) -> Plan {
   let game = game_folder(path);
   let mut plan = Plan {
      files: Vec::new(),
      refused: Vec::new(),
      game: game.clone(),
   };

   for file in data_files(&game) {
      let text = match fs::read_to_string(game.join(&file)) {
         Ok(text) => text,
         Err(problem) => {
            let why = system_message(&problem, &game.join(&file));
            plan
               .refused
               .push(format!("{}: cannot read ({why})", file.display()));
            continue;
         }
      };

      // Without steps nothing can change: a large game's files need no reading then. A file that is no JSON may be
      // another program's.
      let data = match steps {
         [] => continue,
         _ => json::parse(&text),
      };

      match data.map(|data| upgrade(&file, data, steps)) {
         Ok(Ok(Some(upgrade))) => plan.files.push(upgrade),
         Ok(Err(problem)) => plan.refused.push(format!("{}: {problem}", file.display())),
         _ => {}
      }
   }

   plan
}

/// Lines for a question; those that are too many are counted.
pub fn shown(lines: &[String]) -> String {
   let mut shown: Vec<String> = lines.iter().take(SHOWN_LINES).cloned().collect();

   if lines.len() > SHOWN_LINES {
      shown.push(format!("... and {} more", lines.len() - SHOWN_LINES));
   }

   shown.join("\n")
}

impl Plan {
   /// How many files change.
   pub fn count(&self) -> usize {
      self.files.len()
   }

   /// A line for each step of each file, each new file and each note.
   fn lines(&self) -> Vec<String> {
      let mut lines = Vec::new();

      for file in &self.files {
         lines.extend(file.steps.iter().map(|step| {
            format!(
               "{}: {}/{} -> {} ({}): {}",
               file.path.display(),
               step.kind,
               step.from,
               step.from + 1,
               step.release,
               step.summary
            )
         }));
         let new = file.additions.files.iter();
         lines.extend(new.map(|(path, _)| format!("{}: new file", path.display())));
      }

      let notes = self.files.iter().flat_map(|file| &file.additions.notes);
      lines.extend(notes.map(|note| format!("note: {note}")));
      lines
   }

   /// The question for the user.
   pub fn describe(&self) -> String {
      let count = self.count();
      let (are, them) = if count == 1 { ("is", "it") } else { ("are", "them") };
      format!(
         "This game was made with an older release: {count} of its files {are} in an older format.\n\nUpgrade {them} \
          now? The originals are copied to {BACKUP_FOLDER}/ in the game folder first.\n\n{}",
         shown(&self.lines())
      )
   }

   /// Copies the files as they are, then writes the upgraded ones. Gives the folder with the copies.
   pub fn apply(&self) -> Outcome<PathBuf> {
      let failed = |problem: &std::io::Error, path: &Path| StudioError::new(system_message(problem, path));
      let new = self.files.iter().flat_map(|file| &file.additions.files);

      for (path, _) in new.clone() {
         if self.game.join(path).exists() {
            refuse!(
               "the upgrade adds {}, which exists already; nothing written",
               path.display()
            );
         }
      }

      let backup = self.game.join(BACKUP_FOLDER).join(time_stamp(SystemTime::now()));

      for file in &self.files {
         let copy = backup.join(&file.path);
         super::new_game::make_folder(copy.parent().unwrap_or(&backup))?;
         fs::copy(self.game.join(&file.path), &copy).map_err(|problem| failed(&problem, &copy))?;
      }

      let changed = self.files.iter().map(|file| (&file.path, &file.data));
      let written = new.map(|(path, data)| (path, data)).chain(changed);

      for (path, data) in written {
         json::save(&self.game.join(path), data)?;
      }

      Ok(backup)
   }
}

const DAY_SECONDS: u64 = 24 * 60 * 60;

/// A time as a folder's name: "20260131T235959Z".
pub(crate) fn time_stamp(time: SystemTime) -> String {
   let seconds = time
      .duration_since(UNIX_EPOCH)
      .map_or(0, |passed| passed.as_secs());
   let (mut days, rest) = (seconds / DAY_SECONDS, seconds % DAY_SECONDS);
   let is_leap =
      |year: u64| year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
   let mut year = 1970;

   while days >= 365 + u64::from(is_leap(year)) {
      days -= 365 + u64::from(is_leap(year));
      year += 1;
   }

   let february = 28 + u64::from(is_leap(year));
   let mut month = 1;

   for length in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
      if days < length {
         break;
      }

      days -= length;
      month += 1;
   }

   format!(
      "{year:04}{month:02}{:02}T{:02}{:02}{:02}Z",
      days + 1,
      rest / 3600,
      rest / 60 % 60,
      rest % 60
   )
}

#[cfg(test)]
mod tests {
   use super::*;
   use std::time::Duration;

   const TEST_STEPS: &[Step] = &[Step {
      kind: "capsule.test",
      from: 1,
      release: "2026.01.01.0001",
      summary: "names are texts",
      upgrade: |data, additions| {
         data.set("schema", "capsule.test/2");
         data.set("name", "x");
         additions.notes.push("a.json: look at the name".to_string());
         Ok(())
      },
   }];

   #[test]
   fn stamps_times() {
      let at = |seconds| time_stamp(UNIX_EPOCH + Duration::from_secs(seconds));
      assert_eq!(at(0), "19700101T000000Z");
      assert_eq!(at(951_827_696), "20000229T123456Z");
      assert_eq!(at(1_798_761_599), "20261231T235959Z");
   }

   #[test]
   fn upgrades_and_keeps_the_originals() {
      let game = std::env::temp_dir().join(format!("studio-upgrade-{}", std::process::id()));
      let _ = fs::remove_dir_all(&game);
      fs::create_dir_all(game.join("data")).unwrap();
      fs::create_dir_all(game.join("reference")).unwrap();
      fs::write(game.join("reference/project.json"), "{}").unwrap();
      fs::write(game.join("data/a.json"), "{\"schema\": \"capsule.test/1\"}").unwrap();
      fs::write(game.join("data/b.json"), "{\"schema\": \"capsule.test/2\"}").unwrap();
      fs::write(game.join("data/c.json"), "not JSON").unwrap();
      let found = plan_with(&game.join("reference/project.json"), TEST_STEPS);
      assert!(found.refused.is_empty());
      assert_eq!(found.count(), 1);
      assert!(found.describe().ends_with(
         "data/a.json: capsule.test/1 -> 2 (2026.01.01.0001): names are texts\nnote: a.json: look at the name"
      ));
      let backup = found.apply().unwrap();
      assert!(
         fs::read_to_string(backup.join("data/a.json"))
            .unwrap()
            .contains("test/1")
      );
      assert_eq!(
         json::load(&game.join("data/a.json")).unwrap().text("name"),
         Some("x")
      );
      assert_eq!(plan_with(&game, TEST_STEPS).count(), 0);
      fs::remove_dir_all(game).unwrap();
   }
}
