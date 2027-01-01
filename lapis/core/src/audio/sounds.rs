//! The song table (the numbers games play sounds by), the players that play them, and the mixer.

use super::manifest::{AudioManifest, Kind, NEW_MIXER, full_key};
use crate::compilers::audio::checks::{CLIP_TRACKS, whole_of};
use crate::error::Outcome;
use crate::json::{Json, plain, repr_text};
use crate::refuse;

/// What the keys of sounds begin with.
const SOUND: &str = "sound";

/// The mixer's setting for where the sound goes.
const OUTPUT: &str = "output";

/// A player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Player {
   /// Its name.
   pub name: String,
   /// The songs it can play have at most this many tracks.
   pub tracks: String,
   /// Whether it keeps a song that is more important than a new one.
   pub has_start_check: bool,
}

/// A number of the song table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sound {
   /// The number.
   pub number: usize,
   /// The song; nothing plays the empty one.
   pub song: Option<String>,
   /// The name of its player.
   pub player: String,
   /// Which player that is, if there is one.
   pub player_index: Option<usize>,
   /// The name a game can call it by.
   pub name: Option<String>,
   /// The song's priority.
   pub priority: i64,
   /// Whether its player keeps a song that is more important.
   pub has_start_check: bool,
}

/// Changes of a sound: what is not given stays.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SoundChanges {
   /// Another song, or none.
   pub song: Option<Option<String>>,
   /// Another player.
   pub player: Option<String>,
   /// Another name, or none.
   pub name: Option<Option<String>>,
}

/// Changes of a player: what is not given stays.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayerChanges {
   /// Another name; the sounds follow.
   pub name: Option<String>,
   /// Another number of tracks.
   pub tracks: Option<i64>,
   /// Whether it keeps a song that is more important.
   pub has_start_check: Option<bool>,
}

fn sound_entry(song: Option<&str>, player: &str, name: Option<&str>) -> Json {
   let mut sound = Json::object([
      ("song", song.map_or(Json::Null, Json::from)),
      ("player", player.into()),
   ]);

   if let Some(name) = name.filter(|name| !name.is_empty()) {
      sound.set("name", full_key(name, SOUND));
   }

   sound
}

/// Adds a sound to a manifest's table.
pub(super) fn push_sound(manifest: &mut Json, song: Option<&str>, player: &str, name: Option<&str>) {
   manifest
      .list_or_new("song_table")
      .push(sound_entry(song, player, name));
}

impl AudioManifest {
   /// The players, in the order they run.
   pub fn players(&self) -> Vec<Player> {
      let data = self.document.data();
      let shown = |player: &Json, field| player.get(field).map_or("None".to_string(), plain);
      let players = data
         .entries("players")
         .iter()
         .filter(|player| player.as_object().is_some());
      players
         .map(|player| Player {
            name: shown(player, "name"),
            tracks: shown(player, "tracks"),
            has_start_check: player.get("start_check").is_some_and(Json::is_true),
         })
         .collect()
   }

   /// The song table.
   pub fn sounds(&self) -> Vec<Sound> {
      let players = self.players();
      let data = self.document.data();
      let songs = data.entries(Kind::Song.section());
      let priority = |song: Option<&str>| {
         let song = songs
            .iter()
            .rev()
            .find(|entry| song.is_some() && entry.text("key") == song)?;
         whole_of(song.get("priority"))
      };
      let sound = |(number, entry): (usize, &Json)| {
         let player = entry.get("player").map_or("None".to_string(), plain);
         let index = players.iter().position(|own| own.name == player);
         Sound {
            number,
            song: entry.given("song").map(plain),
            player_index: index,
            has_start_check: index.is_some_and(|index| players[index].has_start_check),
            player,
            name: entry.given("name").map(plain),
            priority: priority(entry.text("song")).unwrap_or_default(),
         }
      };
      data.entries("song_table").iter().enumerate().map(sound).collect()
   }

   /// A sound by its number.
   pub fn sound(&self, number: i64) -> Outcome<Sound> {
      let mut sounds = self.sounds();

      match usize::try_from(number)
         .ok()
         .filter(|number| *number < sounds.len())
      {
         Some(number) => Ok(sounds.swap_remove(number)),
         None => refuse!("sound {number}: the table has {} entries", sounds.len()),
      }
   }

   /// The number of a sound: given itself, by its name, or by its song.
   pub fn find_sound(&self, text: &str) -> Outcome<usize> {
      if !text.is_empty() && text.chars().all(|digit| digit.is_ascii_digit()) {
         let sounds = self.sounds().len();
         let digits = text.trim_start_matches('0');
         let number = if digits.is_empty() {
            Some(0)
         } else {
            digits.parse().ok()
         };

         return match number.filter(|number| *number < sounds) {
            Some(number) => Ok(number),
            None => refuse!(
               "sound {}: the table has {sounds} entries",
               if digits.is_empty() { "0" } else { digits }
            ),
         };
      }

      let sounds = self.sounds();
      let by_name = sounds.iter().find(|sound| sound.name.as_deref() == Some(text));
      let by_song = || sounds.iter().find(|sound| sound.song.as_deref() == Some(text));

      match by_name.or_else(by_song) {
         Some(sound) => Ok(sound.number),
         None => refuse!("no sound {} in the song table", repr_text(text)),
      }
   }

   /// Changes a sound.
   pub fn set_sound(&self, number: i64, changes: SoundChanges) -> Outcome<()> {
      let place = self.sound(number)?.number;
      self.edit(&format!("Sound {number}"), |manifest| {
         let sound = &mut manifest.list_or_new("song_table")[place];

         if let Some(song) = changes.song {
            sound.set("song", song.map_or(Json::Null, Json::from));
         }

         if let Some(player) = changes.player {
            sound.set("player", player);
         }

         match changes.name {
            Some(Some(name)) => sound.set("name", full_key(&name, SOUND)),
            Some(None) => {
               sound.remove("name");
            }
            None => {}
         }

         Ok(())
      })
   }

   /// Adds a sound at the table's end. Gives its number.
   pub fn add_sound(&self, song: Option<&str>, player: &str, name: Option<&str>) -> Outcome<usize> {
      let number = self.document.data().entries("song_table").len();
      self.edit(&format!("Add sound {number}"), |manifest| {
         push_sound(manifest, song, player, name);
         Ok(())
      })?;
      Ok(number)
   }

   /// Removes the last sound: the numbers of the others must stay.
   pub fn remove_sound(&self, number: i64) -> Outcome<()> {
      let count = self.document.data().entries("song_table").len() as i64;

      if number != count - 1 {
         refuse!(
            "only the last sound can be removed (the numbers of the others would change); set an entry's song to none to \
             empty it"
         );
      }

      self.edit(&format!("Remove sound {number}"), |manifest| {
         manifest.list_or_new("song_table").pop();
         Ok(())
      })
   }

   /// Changes a player.
   pub fn set_player(&self, index: i64, changes: PlayerChanges) -> Outcome<()> {
      let players = self.players();
      let place = usize::try_from(index).ok();
      let Some((place, old)) = place.and_then(|place| Some((place, players.get(place)?))) else {
         refuse!("player {index}: there are {}", players.len());
      };
      let new_name = changes.name.filter(|name| *name != old.name);

      if let Some(name) = &new_name {
         self.refuse_player_name(name)?;
      }

      self.edit(&format!("Player {}", old.name), |manifest| {
         let player = &mut manifest.list_or_new("players")[place];

         if let Some(name) = &new_name {
            player.set("name", name.as_str());
         }

         if let Some(tracks) = changes.tracks {
            player.set("tracks", tracks);
         }

         if let Some(check) = changes.has_start_check {
            player.set("start_check", check);
         }

         if let Some(name) = &new_name {
            let sounds = manifest.list_mut("song_table").into_iter().flatten();
            sounds
               .filter(|sound| sound.text("player") == Some(&old.name))
               .for_each(|sound| sound.set("player", name.as_str()));
         }

         Ok(())
      })
   }

   fn refuse_player_name(&self, name: &str) -> Outcome<()> {
      if self.players().iter().any(|player| player.name == name) {
         refuse!("a player is called {} already", repr_text(name));
      }

      Ok(())
   }

   /// Adds a player behind the others. Gives its number.
   pub fn add_player(&self, name: &str, tracks: i64, has_start_check: bool) -> Outcome<usize> {
      self.refuse_player_name(name)?;
      let index = self.players().len();
      self.edit(&format!("Add player {name}"), |manifest| {
         manifest.list_or_new("players").push(Json::object([
            ("name", name.into()),
            ("tracks", tracks.into()),
            ("start_check", has_start_check.into()),
         ]));
         Ok(())
      })?;
      Ok(index)
   }

   /// The tracks of every player, with those of clips.
   pub fn track_total(&self) -> i64 {
      let data = self.document.data();
      let tracks = data
         .entries("players")
         .iter()
         .filter_map(|player| whole_of(player.get("tracks")));
      tracks.sum::<i64>() + CLIP_TRACKS
   }

   /// The mixer's settings as text, with the usual ones where none are given.
   pub fn mixer(&self) -> Vec<(&'static str, String)> {
      let data = self.document.data();
      let given = |name: &str| data.get("mixer").and_then(|mixer| mixer.get(name)).map(plain);
      let numbers = NEW_MIXER
         .iter()
         .map(|(name, usual)| (*name, given(name).unwrap_or(usual.to_string())));
      let output = given(OUTPUT).unwrap_or(super::manifest::NEW_OUTPUT.to_string());
      numbers.chain([(OUTPUT, output)]).collect()
   }

   /// Changes a setting of the mixer.
   pub fn set_mixer(&self, name: &str, value: Json) -> Outcome<()> {
      let names: Vec<&str> = NEW_MIXER.iter().map(|(name, _)| *name).chain([OUTPUT]).collect();

      if !names.contains(&name) {
         refuse!("{name}: the mixer's settings are {}", names.join(", "));
      }

      self.edit(&format!("Mixer {name}"), |manifest| {
         manifest.object_or_new("mixer").set(name, value);
         Ok(())
      })
   }
}
