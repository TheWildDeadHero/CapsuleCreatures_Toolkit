/// @file
/// Previews and sounds as they are heard, for comparisons with the Python editor's and the engine's audio_render.
#include <zlib.h>

#include "audio/audio_entries.h"
#include "audio/playback/listening.h"
#include "audio/samples.h"
#include "audio/voice_fields.h"
#include "audio_values.h"
#include "calls.h"
#include "files.h"

namespace jasper::probe
{

using namespace audio;

namespace
{

int64_t sum_of(std::span<const uint8_t> bytes)
{
   return static_cast<int64_t>(crc32(0, bytes.data(), static_cast<uInt>(bytes.size())));
}

int number(const json::Object& request, const char* name)
{
   return static_cast<int>(request.integer(name, 0));
}

bool is_on(const json::Object& request, const char* name)
{
   return request.get(name).is_truthy();
}

std::set<int> muted_of(const json::Object& request)
{
   const json::Array* given = request.array("muted");
   std::vector<int> numbers = given != nullptr ? numbers_in(*given) : std::vector<int>();
   return {numbers.begin(), numbers.end()};
}

MaybeName name_of(const json::Object& request, const char* name)
{
   const std::string* text = request.text(name);
   return text != nullptr ? MaybeName(*text) : std::nullopt;
}

std::unique_ptr<Document> open_game(const json::Object& request)
{
   return Document::open_keeping_layout(std::filesystem::path(*request.text("folder")) / "audio.json", rules::kSchema);
}

Document document_of(const json::Object& request)
{
   return Document(*request.child("manifest"), *request.text("path"), rules::kSchema);
}

json::Array playing(const SoundPair& pair)
{
   json::Array frames;

   for (const ForBoth<bool>& on : pair.playing())
   {
      frames.add(json::Array{on.first, on.second});
   }

   return frames;
}

json::Array owners(const SoundPair& pair)
{
   json::Array frames;

   for (size_t frame = 0; frame < pair.playing().size(); frame++)
   {
      json::Array row;

      for (size_t i = 0; i < pair.channels().size(); i++)
      {
         const std::optional<TrackOwner>& owner = pair.owner(static_cast<int>(frame), static_cast<int>(i));
         row.add(owner ? json::Value(json::Array{owner->sound, owner->track}) : json::Value());
      }

      frames.add(row);
   }

   return frames;
}

/// What each part did in a frame, as numbers in a row.
json::Array shown_frame(const SoundFrame& frame)
{
   json::Array row;
   auto add = [&row](std::initializer_list<int64_t> numbers)
   {
      for (int64_t one : numbers)
      {
         row.add(one);
      }
   };

   for (const PlayerState& player : frame.players)
   {
      add({player.sound, player.status, player.clock, player.priority});
   }

   for (const TrackState& track : frame.tracks)
   {
      add({track.key, track.velocity, track.volume, track.program, track.offset, track.is_running ? 1 : 0});
   }

   for (const ChannelState& channel : frame.channels)
   {
      if (channel.is_on())
      {
         add({channel.index, channel.status, channel.track, channel.key, channel.velocity, channel.priority,
              channel.level});
      }
   }

   return row;
}

/// A sound: its ends, a checksum of each frame's samples, and what each part did in each frame.
json::Array shown(const SoundRender& render, const json::Value& summary)
{
   Bytes wav = render.to_wav();
   size_t size = static_cast<size_t>(render.samples_per_frame) * SoundRender::kSides * sizeof(int16_t);
   std::span<const uint8_t> samples = std::span(wav).last(size * render.frames.size());
   json::Array sums;
   json::Array states;

   for (size_t i = 0; i < render.frames.size(); i++)
   {
      sums.add(sum_of(samples.subspan(i * size, size)));
      states.add(shown_frame(render.frames[i]));
   }

   return json::Array{render.rate, render.end.frame.value_or(0), render.end.status_frame.value_or(0), sums, states,
                      summary};
}

json::Array shown(const SoundRender& render)
{
   return shown(render, render.summary());
}

/// The values of a clip, in the order of the fields and with the offset last.
ClipOptions clip_of(const json::Array& values)
{
   std::vector<int> numbers = numbers_in(values);
   ClipOptions options;

   for (size_t i = 0; i < ClipField::all().size(); i++)
   {
      options.*ClipField::all()[i].member = numbers.at(i);
   }

   options.offset = static_cast<uint32_t>(numbers.at(ClipField::all().size()));
   return options;
}

} // namespace

json::Value listen_to_sound(const json::Object& request)
{
   Document document = document_of(request);
   RenderOptions options = {.seconds = number(request, "seconds"), .is_mono = is_on(request, "mono"),
                            .is_fine = is_on(request, "fine")};
   int wanted = number(request, "number");
   std::string operation = *request.text("op");

   if (operation == "saved")
   {
      return shown(listening::saved(document.path(), wanted, options));
   }

   if (operation == "sound")
   {
      return shown(listening::play(PreviewManifest::of(document, {PreviewSound::of_sound(document, wanted)}),
                                   options));
   }

   if (operation == "clip")
   {
      ClipOptions clip = clip_of(*request.array("clip"));
      return shown(listening::clip(PreviewManifest::of_clip(document, wanted), "a clip", clip, options), {});
   }

   if (operation == "note")
   {
      PreviewNote note = PreviewNote::of(document, *request.child("voice"), wanted, number(request, "held"));
      return shown(listening::play(PreviewManifest::of_note(document, note), options));
   }

   PreviewSound song = PreviewSound::of_song(document, *request.text("song"), name_of(request, "player"),
                                             muted_of(request));
   return shown(listening::play(PreviewManifest::of(document, {song}), options));
}

json::Value listen_to_pair(const json::Object& request)
{
   Document document = document_of(request);
   ForBoth<int> numbers = {number(request, "first"), number(request, "second")};
   SoundPair pair = listening::pair(SoundPair::preview_of(document, numbers.first, numbers.second), numbers,
                                    number(request, "delay"), number(request, "frames"));
   return json::Array{array_of(pair.lines()), pair.is_refused(), pair.is_one_player(), playing(pair), owners(pair),
                      shown(pair.render(), {})};
}

json::Value play_pair(const json::Object& request)
{
   std::unique_ptr<Document> document = open_game(request);
   ForBoth<int> numbers = {number(request, "first"), number(request, "second")};
   SoundPair pair = listening::pair(SoundPair::preview_of(*document, numbers.first, numbers.second), numbers,
                                    number(request, "delay"), number(request, "frames"));
   return json::Object{{"channels", array_of(pair.channels())}, {"owners", owners(pair)}, {"playing", playing(pair)},
                       {"lines", array_of(pair.lines())}, {"refused", pair.is_refused()},
                       {"same", pair.is_one_player()}};
}

json::Value make_preview(const json::Object& request)
{
   std::unique_ptr<Document> document = open_game(request);

   if (const std::string* wav = request.text("wav"))
   {
      samples::import_wav(*document, *wav, "UNSAVED", {}, true);
      audio_entries::edit(*document, "Edit", [&](json::Object& data)
      {
         json::Object voice = voice_fields::create(*document, "sample");
         data.edit_array("voice_banks")->edit(0).edit_object()->edit_array("voices")->edit(0) = voice;
      });
   }

   std::vector<PreviewSound> sounds;
   std::vector<json::Object> sets;

   for (const json::Object* wanted : request.objects("sounds"))
   {
      if (const json::Object* voice = wanted->child("voice"))
      {
         PreviewNote note = PreviewNote::of(*document, *voice, number(*wanted, "key"), number(*wanted, "held"));
         sounds.push_back(note.sound);
         sets.push_back(note.instruments);
      }
      else if (wanted->contains("number"))
      {
         sounds.push_back(PreviewSound::of_sound(*document, number(*wanted, "number")));
      }
      else
      {
         sounds.push_back(PreviewSound::of_song(*document, *wanted->text("song"), name_of(*wanted, "player"),
                                                muted_of(*wanted)));
      }
   }

   PreviewManifest made = PreviewManifest::of(*document, sounds, sets);

   for (const char* section : {"samples", "songs"})
   {
      for (json::Value& value : made.data.edit_array(section)->edit_all())
      {
         json::Object& entry = *value.edit_object();
         std::string file = *entry.text("data");
         auto unsaved = made.files.find(file);
         entry.set("data", sum_of(unsaved != made.files.end() ? unsaved->second : read_file(file)));
      }
   }

   json::Array labels;

   for (const PreviewSound& sound : sounds)
   {
      labels.add(sound.label());
   }

   return json::Object{{"data", made.data}, {"labels", labels}};
}

} // namespace jasper::probe
