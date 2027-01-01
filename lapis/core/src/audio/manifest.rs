//! An audio manifest being edited: its entries by key, what names them, and changes that the build's checks accept.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::Path;

use crate::compilers::audio::checks::{self, AUDIO_SCHEMA, FolderFiles};
use crate::compilers::audio::voices::{KnownKeys, check_voice};
use crate::compilers::audio::{AudioSet, DataFiles};
use crate::documents::{Document, DocumentRef, data_paths};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, plain, repr_text};
use crate::refuse;

/// Users of an entry a message names at most.
const SHOWN_USERS: usize = 4;

/// The settings of a new manifest's mixer: those of the reference hardware's games.
pub const NEW_MIXER: [(&str, i64); 4] = [
   ("rate", checks::DEFAULT_RATE),
   ("channels", checks::DEFAULT_CHANNELS),
   ("master_volume", checks::DEFAULT_MASTER_VOLUME),
   ("dac_bits", checks::DEFAULT_DAC_BITS),
];

/// Where a new manifest's sound goes: both sides.
pub const NEW_OUTPUT: &str = "stereo";

/// The players of a new manifest: name, tracks, and whether it keeps a sound that is more important.
const NEW_PLAYERS: [(&str, i64, bool); 2] = [("music", 10, false), ("sfx", 3, true)];

/// What an entry with a key is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
   /// A recording.
   Sample,
   /// 32 levels the wave channel repeats.
   Wave,
   /// Which voice each key plays.
   Keymap,
   /// A list of voices.
   Bank,
   /// The voices of a song.
   Instruments,
   /// A song.
   Song,
   /// A recording games play over their songs.
   Clip,
}

impl Kind {
   /// Every kind, in the order of their sections.
   pub const ALL: [Self; 7] = [
      Self::Sample,
      Self::Wave,
      Self::Keymap,
      Self::Bank,
      Self::Instruments,
      Self::Song,
      Self::Clip,
   ];

   /// What its keys begin with, before the colon.
   pub fn prefix(self) -> &'static str {
      match self {
         Self::Sample => "sample",
         Self::Wave => "wave",
         Self::Keymap => "keymap",
         Self::Bank => "bank",
         Self::Instruments => "instruments",
         Self::Song => "song",
         Self::Clip => "clip",
      }
   }

   /// The manifest's list of its entries.
   pub fn section(self) -> &'static str {
      match self {
         Self::Sample => "samples",
         Self::Wave => "waves",
         Self::Keymap => "keymaps",
         Self::Bank => "voice_banks",
         Self::Instruments => "instrument_sets",
         Self::Song => "songs",
         Self::Clip => "clips",
      }
   }

   /// The kind of the entry a key names.
   pub fn of_key(key: &str) -> Outcome<Self> {
      let prefix = key.split(':').next().unwrap_or_default();

      match Self::ALL.into_iter().find(|kind| kind.prefix() == prefix) {
         Some(kind) => Ok(kind),
         None => refuse!(
            "{}: an audio key starts with one of {}:",
            repr_text(key),
            Self::ALL.map(Self::prefix).join(", ")
         ),
      }
   }

   /// A name, or a whole key, as a whole key.
   pub fn key(self, name: &str) -> String {
      full_key(name, self.prefix())
   }
}

/// A name with what its key begins with, unless it has it.
pub fn full_key(name: &str, prefix: &str) -> String {
   if name
      .strip_prefix(prefix)
      .is_some_and(|rest| rest.starts_with(':'))
   {
      name.to_string()
   } else {
      format!("{prefix}:{name}")
   }
}

/// The name in a key.
pub fn name_of(key: &str) -> &str {
   key.split_once(':').map_or(key, |(_, name)| name)
}

/// A new manifest: the usual mixer and players, and nothing else.
pub fn new_manifest() -> Json {
   let mut mixer = Json::object([]);
   NEW_MIXER.iter().for_each(|(name, value)| mixer.set(name, *value));
   mixer.set("output", NEW_OUTPUT);
   let player = |(name, tracks, checks): (&str, i64, bool)| {
      Json::object([
         ("name", name.into()),
         ("tracks", tracks.into()),
         ("start_check", checks.into()),
      ])
   };
   let nothing = || Json::Array(Vec::new());
   let mut manifest = Json::object([
      ("schema", AUDIO_SCHEMA.into()),
      ("mixer", mixer),
      ("players", Json::array(NEW_PLAYERS.map(player))),
      ("song_table", nothing()),
   ]);
   Kind::ALL
      .iter()
      .for_each(|kind| manifest.set(kind.section(), nothing()));
   manifest
}

/// The data files of a manifest being edited: the imported ones that no save wrote yet, and those beside it.
pub struct EditedFiles<'a>(pub &'a Document);

impl DataFiles for EditedFiles<'_> {
   fn read(&self, file: &str) -> Outcome<Vec<u8>> {
      match self.0.imported_files().get(file) {
         Some(bytes) => Ok(bytes.to_vec()),
         None => FolderFiles(self.0.folder()).read(file),
      }
   }
}

/// An audio manifest being edited.
pub struct AudioManifest {
   /// The document.
   pub document: DocumentRef,
   /// The problems found last, and the revision they were found in.
   problems: RefCell<Option<(u64, Vec<String>)>>,
}

impl AudioManifest {
   /// Edits a document.
   pub fn new(document: DocumentRef) -> Self {
      Self {
         document,
         problems: RefCell::default(),
      }
   }

   /// Opens a file. One a tool wrote keeps its layout when it is saved.
   pub fn open(path: &Path) -> Outcome<Self> {
      Ok(Self::new(Document::open_named_keeping_layout(
         path,
         AUDIO_SCHEMA,
      )?))
   }

   /// A new manifest for a file.
   pub fn create(path: &Path) -> Outcome<Self> {
      Ok(Self::new(Document::new(new_manifest(), path, AUDIO_SCHEMA)?))
   }

   /// The manifest's problems and its data, as the build reads them; imported files count.
   pub fn check(&self) -> (Vec<String>, AudioSet) {
      checks::check(&self.document.data(), &EditedFiles(&self.document))
   }

   /// The manifest's problems: without any the build takes it. They are found once per change.
   pub fn problems(&self) -> Vec<String> {
      let revision = self.document.revision();

      if let Some((known, problems)) = &*self.problems.borrow()
         && *known == revision
      {
         return problems.clone();
      }

      let (problems, _) = self.check();
      self.problems.replace(Some((revision, problems.clone())));
      problems
   }

   /// Finds the problems again: the data files may have changed.
   pub fn forget_problems(&self) {
      self.problems.replace(None);
   }

   /// Changes the manifest as one step. A change that adds problems is refused, and the message tells them.
   pub fn edit<T>(&self, label: &str, change: impl FnOnce(&mut Json) -> Outcome<T>) -> Outcome<T> {
      self.edit_from(self.problems(), label, change)
   }

   /// Takes a data file in, which waits for the next save, and changes the manifest as one step.
   pub(super) fn import(
      &self,
      label: &str,
      file: &str,
      bytes: Vec<u8>,
      change: impl FnOnce(&mut Json),
   ) -> Outcome<()> {
      let problems = self.problems();
      let files = self.document.imported_files();
      let old = files.get(file);
      files.add(file, bytes);
      let result = self.edit_from(problems, label, |manifest| {
         change(manifest);
         Ok(())
      });

      match result {
         Ok(()) => self.document.mark_unsaved(),
         Err(_) => files.put(file, old),
      }

      result
   }

   fn edit_from<T>(
      &self,
      before: Vec<String>,
      label: &str,
      change: impl FnOnce(&mut Json) -> Outcome<T>,
   ) -> Outcome<T> {
      let before: HashSet<String> = before.into_iter().collect();
      let mut after = Vec::new();
      let result = self.document.step(label, || {
         let result = self.document.edit(label, change)?;
         after = self.check().0;
         let added: Vec<&str> = after
            .iter()
            .filter(|problem| !before.contains(*problem))
            .map(String::as_str)
            .collect();

         if !added.is_empty() {
            refuse!("{label}: {}", added.join("; "));
         }

         Ok(result)
      })?;
      self.problems.replace(Some((self.document.revision(), after)));
      Ok(result)
   }

   /// The keys of a kind, in the manifest's order.
   pub fn keys(&self, kind: Kind) -> Vec<String> {
      let data = self.document.data();
      let entries = data.entries(kind.section()).iter();
      entries
         .filter_map(|entry| entry.text("key"))
         .map(str::to_string)
         .collect()
   }

   /// Whether there is an entry with a key.
   pub fn has(&self, kind: Kind, key: &str) -> bool {
      let data = self.document.data();
      let mut entries = data.entries(kind.section()).iter();
      entries.any(|entry| entry.text("key") == Some(key))
   }

   /// Every key, for the checks of a voice.
   pub fn known_keys(&self) -> KnownKeys {
      let keys = |kind| self.keys(kind).into_iter().collect();
      KnownKeys {
         samples: keys(Kind::Sample),
         compressed: None,
         waves: keys(Kind::Wave),
         keymaps: keys(Kind::Keymap),
         banks: keys(Kind::Bank),
         instruments: keys(Kind::Instruments),
         songs: keys(Kind::Song),
      }
   }

   /// What is wrong with a voice.
   pub fn voice_problems(&self, voice: &Json, place: &str) -> Vec<String> {
      let mut problems = Vec::new();
      check_voice(Some(voice), place, &self.known_keys(), &mut problems);
      problems
   }

   /// Where an entry is: its kind and its place in the kind's list.
   pub fn place(&self, key: &str) -> Outcome<(Kind, usize)> {
      let kind = Kind::of_key(key)?;
      let data = self.document.data();
      let mut entries = data.entries(kind.section()).iter();

      match entries.position(|entry| entry.text("key") == Some(key)) {
         Some(index) => Ok((kind, index)),
         None => refuse!("no {key} in the manifest"),
      }
   }

   /// An entry.
   pub fn entry(&self, key: &str) -> Outcome<Json> {
      let (kind, index) = self.place(key)?;
      Ok(self.document.data().entries(kind.section())[index].clone())
   }

   /// Changes an entry as one step.
   pub fn edit_entry(&self, label: &str, key: &str, change: impl FnOnce(&mut Json)) -> Outcome<()> {
      let (kind, index) = self.place(key)?;
      self.edit(label, |manifest| {
         change(&mut manifest.list_or_new(kind.section())[index]);
         Ok(())
      })
   }

   /// Refuses a key that a new entry cannot have.
   pub fn check_new_key(&self, key: &str, kind: Kind) -> Outcome<()> {
      let prefix = kind.prefix();
      let name = key
         .strip_prefix(prefix)
         .and_then(|rest| rest.strip_prefix(':'))
         .unwrap_or_default();

      if name.is_empty() {
         refuse!("{}: the key must look like {prefix}:NAME", repr_text(key));
      }

      if self.has(kind, key) {
         refuse!("{key} already exists");
      }

      Ok(())
   }

   /// Adds an entry whose key was checked.
   pub(super) fn add(&self, kind: Kind, key: &str, entry: Json) -> Outcome<()> {
      self.edit(&format!("Add {key}"), |manifest| {
         manifest.list_or_new(kind.section()).push(entry);
         Ok(())
      })
   }

   /// Removes an entry; not while something names it.
   pub fn remove(&self, key: &str) -> Outcome<()> {
      let (kind, index) = self.place(key)?;
      let users = self.users(key);

      if !users.is_empty() {
         let shown = users[..users.len().min(SHOWN_USERS)].join(", ");
         let more = if users.len() > SHOWN_USERS { " ..." } else { "" };
         refuse!("{key} is used by {shown}{more}");
      }

      self.edit(&format!("Remove {key}"), |manifest| {
         manifest.list_or_new(kind.section()).remove(index);
         Ok(())
      })
   }

   /// What names a key: voices, instrument sets, songs, clips and the song table.
   pub fn users(&self, key: &str) -> Vec<String> {
      let data = self.document.data();
      let shown = |entry: &Json| entry.get("key").map_or("None".to_string(), plain);
      let names = |voice: &Json| {
         ["sample", "wave", "instruments", "keymap"]
            .iter()
            .any(|field| voice.text(field) == Some(key))
      };
      let voices_of = |owner: &Json| -> Vec<String> {
         let voices = owner.entries("voices").iter().enumerate();
         voices
            .filter(|(_, voice)| names(voice))
            .map(|(index, _)| format!("{} voice {index}", shown(owner)))
            .collect()
      };
      let mut users = Vec::new();

      for bank in data.entries(Kind::Bank.section()) {
         users.extend(voices_of(bank));
      }

      for set in data.entries(Kind::Instruments.section()) {
         if set.text("bank") == Some(key) {
            users.push(shown(set));
         }

         users.extend(voices_of(set));
      }

      let songs = data.entries(Kind::Song.section()).iter();
      users.extend(
         songs
            .filter(|song| song.text("instruments") == Some(key))
            .map(shown),
      );

      for clip in data.entries(Kind::Clip.section()) {
         if clip.get("voice").is_some_and(names) {
            users.push(shown(clip));
         }

         if clip.text("reverse_of") == Some(key) {
            users.push(shown(clip));
         }
      }

      let sounds = data.entries("song_table").iter().enumerate();
      users.extend(
         sounds
            .filter(|(_, sound)| sound.text("song") == Some(key))
            .map(|(number, _)| format!("sound {number}")),
      );
      users
   }

   /// The bytes of a data file: the imported ones, or the file's beside the manifest.
   pub fn file_bytes(&self, file: &str) -> Outcome<Vec<u8>> {
      EditedFiles(&self.document)
         .read(file)
         .map_err(|problem| StudioError::new(format!("{file}: {problem}")))
   }

   /// A name for a new data file that nothing has yet.
   pub fn unused_file(&self, folder: &str, stem: &str, suffix: &str) -> String {
      let used = data_paths(&self.document.data());
      let names = std::iter::once(format!("{folder}/{stem}{suffix}"))
         .chain((1_u32..).map(|number| format!("{folder}/{stem}_{number}{suffix}")));
      let is_free = |name: &String| {
         !used.contains(name)
            && self.document.imported_files().get(name).is_none()
            && !self.document.folder().join(name).exists()
      };
      names.into_iter().find(is_free).expect("some number is free")
   }
}
