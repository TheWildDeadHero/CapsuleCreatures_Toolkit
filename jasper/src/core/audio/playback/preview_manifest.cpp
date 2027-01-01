/// @file
/// See preview_manifest.h.
#include "audio/playback/preview_manifest.h"

#include <map>
#include <set>

#include "audio/audio_entries.h"
#include "audio/instruments.h"
#include "audio/song_view.h"
#include "audio/songs.h"
#include "collections.h"
#include "compilers/audio/audio_rules.h"
#include "documents/empty_documents.h"
#include "errors.h"
#include "files.h"
#include "hashes.h"
#include "text.h"

namespace jasper::audio
{

namespace
{

constexpr const char* kSongs = "songs";
constexpr const char* kSamples = "samples";
constexpr const char* kClips = "clips";
constexpr const char* kSampleVoice = "sample";

/// Makes the manifest of a preview.
class PreviewWriter
{
public:
   PreviewWriter(const Document& document, PreviewManifest& made) : document_(document), made_(made)
   {
   }

   void write(const std::vector<json::Object>& instruments, const std::vector<json::Object>& clips)
   {
      json::Array table;

      for (const PreviewSound& sound : made_.sounds)
      {
         table.add(json::Object{{"song", add_song(sound)}, {"player", sound.player}});
      }

      keep_samples(instruments, clips);

      json::Array sets;

      for (const json::Value& set : section("instrument_sets"))
      {
         sets.add(pruned(set));
      }

      for (const json::Object& set : instruments)
      {
         sets.add(pruned(set));
      }

      json::Array banks;

      for (const json::Value& bank : section("voice_banks"))
      {
         banks.add(pruned(bank));
      }

      json::Array clip_list;

      for (const json::Object& clip : clips)
      {
         clip_list.add(clip);
      }

      json::Object data = {{"schema", rules::kSchema}};

      json::Object usual = empty_documents::of(rules::kSchema);
      data.set("mixer", document_.data().get("mixer", usual.get("mixer")));
      data.set("players", section("players"));
      data.set("song_table", table);
      data.set(kSamples, samples());
      data.set("waves", section("waves"));
      data.set("keymaps", section("keymaps"));
      data.set("voice_banks", banks);
      data.set("instrument_sets", sets);
      data.set(kSongs, songs_);
      data.set(kClips, clip_list);
      made_.data = data;
   }

private:
   json::Array section(const char* name) const
   {
      const json::Array* entries = document_.data().array(name);
      return entries != nullptr ? *entries : json::Array();
   }

   /// The preview's key of a song; the same song with the same silent tracks is kept once.
   json::Value add_song(const PreviewSound& sound)
   {
      if (!sound.song)
      {
         return {};
      }

      auto [place, is_new] = by_song_.try_emplace({sound.muted, *sound.song},
                                                  message("song:preview_", count_of(by_song_)));

      if (!is_new)
      {
         return place->second;
      }

      json::Object made = {{"key", place->second}};

      if (sound.code)
      {
         made.set("instruments", sound.instruments.value_or(""));
         made.set("priority", sound.priority);
         made.set("reverb", json::Value());
      }
      else
      {
         const json::Object& source = audio_entries::entry(document_, *sound.song);
         made.set("instruments", source.get("instruments"));
         made.set("priority", source.get("priority", 0));
         made.set("reverb", source.get("reverb"));
      }

      AssembledSong song = mute(sound.code ? *sound.code : songs::code(document_, *sound.song), sound.muted);
      std::string file = message(kSongs, "/preview_", count_of(made_.files), ".seq");
      json::Array tracks;

      for (int at : song.tracks)
      {
         tracks.add(at);
      }

      made.set("data", file);
      made.set("tracks", tracks);
      made_.files[file] = song.data;
      songs_.add(made);
      return place->second;
   }

   void keep_samples(const std::vector<json::Object>& instruments, const std::vector<json::Object>& clips)
   {
      std::set<std::string> own;
      std::vector<std::string> left;

      for (const json::Object& set : instruments)
      {
         own.insert(set.text_or("key", ""));

         for (const json::Object* voice : set.objects("voices"))
         {
            keep(voice, left);
         }
      }

      for (const json::Object* song : songs_.objects())
      {
         std::string set = song->text_or("instruments", "");

         if (!own.contains(set))
         {
            left.push_back(set);
         }
      }

      for (const json::Object& clip : clips)
      {
         keep(clip.child("voice"), left);
      }

      std::vector<std::string> known = audio_entries::keys(document_, "instruments");
      std::set<std::string> seen;

      while (!left.empty())
      {
         std::string key = left.back();
         left.pop_back();

         if (!contains(known, key) || !seen.insert(key).second)
         {
            continue;
         }

         for (const WindowVoice& place : instruments::window(document_, key, instruments::kWindowRead))
         {
            keep(place.voice, left);
         }
      }
   }

   void keep(const json::Object* voice, std::vector<std::string>& sets)
   {
      std::string kind = voice != nullptr ? voice->text_or("kind", "") : "";

      if (kind == "split" || kind == "drums")
      {
         sets.push_back(voice->text_or("instruments", ""));
      }
      else if (kind == kSampleVoice)
      {
         kept_.insert(voice->text_or("sample", ""));
      }
   }

   /// A bank or set whose voices of samples that are left out are silent.
   json::Value pruned(const json::Value& entry) const
   {
      const json::Object* holder = entry.object();
      const json::Array* voices = holder != nullptr ? holder->array("voices") : nullptr;

      if (voices == nullptr)
      {
         return entry;
      }

      static const json::Object kSilent = {{"kind", "none"}};
      json::Array made;

      for (const json::Value& value : *voices)
      {
         const json::Object* voice = value.object();
         bool is_left_out = voice != nullptr && voice->text_or("kind", "") == kSampleVoice &&
                            !kept_.contains(voice->text_or("sample", ""));
         made.add(is_left_out ? json::Value(kSilent) : value);
      }

      json::Object copy = *holder;
      copy.set("voices", made);
      return copy;
   }

   json::Array samples()
   {
      json::Array made;
      json::Array all = section(kSamples);

      for (const json::Object* entry : all.objects())
      {
         std::string key = entry->text_or("key", "");

         if (key.empty() || !kept_.contains(key))
         {
            continue;
         }

         json::Object copy = *entry;

         if (const std::string* file = entry->text("data"))
         {
            copy.set("data", sample_path(*file));
         }

         made.add(copy);
      }

      return made;
   }

   /// A sample stays in its file; one that is not saved yet is kept in memory.
   std::string sample_path(const std::string& file)
   {
      auto pending = document_.pending_files().find(file);

      if (pending == document_.pending_files().end())
      {
         return real_path(made_.folder / file).generic_string();
      }

      std::string name = message(kSamples, "/", hex_text(hashes::of(file)), "_",
                                 std::filesystem::path(file).filename().string());
      made_.files[name] = pending->second;
      return name;
   }

   const Document& document_;
   PreviewManifest& made_;
   std::map<std::pair<std::set<int>, std::string>, std::string> by_song_;
   json::Array songs_;
   std::set<std::string> kept_;
};

} // namespace

PreviewManifest PreviewManifest::of(const Document& document, std::vector<PreviewSound> sounds,
                                    const std::vector<json::Object>& instruments)
{
   PreviewManifest made = {.sounds = std::move(sounds), .data = {}, .files = {},
                           .folder = document.path().parent_path()};
   PreviewWriter(document, made).write(instruments, {});
   return made;
}

PreviewManifest PreviewManifest::of_note(const Document& document, const PreviewNote& note)
{
   return of(document, std::vector{note.sound}, {note.instruments});
}

PreviewManifest PreviewManifest::of_clip(const Document& document, int number)
{
   std::vector<const json::Object*> all = document.data().objects(kClips);

   if (number < 0 || number >= count_of(all))
   {
      throw DocumentError(message("clip ", number, ": the manifest has ", count_of(all)));
   }

   // A clip that is another one backwards needs that one too.
   const json::Object& wanted = *at(all, number);
   const std::string* other = wanted.text("reverse_of");
   std::vector<json::Object> clips = {wanted};

   for (const json::Object* clip : all)
   {
      if (clip != &wanted && other != nullptr && clip->text_or("key", "") == *other)
      {
         clips.push_back(*clip);
      }
   }

   PreviewManifest made = {.sounds = {}, .data = {}, .files = {}, .folder = document.path().parent_path()};
   PreviewWriter(document, made).write({}, clips);
   return made;
}

AudioManifest PreviewManifest::checked() const
{
   return AudioManifest::check(data, folder, files);
}

} // namespace jasper::audio
