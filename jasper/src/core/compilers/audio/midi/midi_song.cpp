/// @file
/// See midi_song.h.
#include "compilers/audio/midi/midi_song.h"

#include <limits>
#include <span>

#include "collections.h"
#include "compilers/audio/audio_rules.h"
#include "compilers/audio/midi/midi_patterns.h"
#include "compilers/audio/midi/midi_reader.h"
#include "compilers/audio/midi/midi_timing.h"
#include "compilers/audio/midi/midi_track_writer.h"
#include "compilers/audio/song_format.h"
#include "compilers/manifests.h"

namespace jasper::audio::midi
{

namespace
{

constexpr size_t kLargestSong = 0x10000;
constexpr int kByteMax = std::numeric_limits<uint8_t>::max();

void check(const MidiOptions& options)
{
   if (options.priority < 0 || options.priority > kByteMax || options.volume < 0 || options.volume > kByteMax)
   {
      throw ManifestError("priority and volume must be 0-255");
   }

   if (options.reverb && (*options.reverb < 0 || *options.reverb > rules::kMaxReverb))
   {
      manifests::refuse("reverb must be 0-", rules::kMaxReverb);
   }
}

AssembledSong join(const std::vector<TrackCode>& codes)
{
   AssembledSong song;

   for (const TrackCode& code : codes)
   {
      size_t start = song.data.size();
      song.tracks.push_back(static_cast<int>(start));
      bytes::add_all(song.data, code.code);

      for (const TrackCode::Target& target : code.targets)
      {
         auto label = code.labels.find(target.label);

         if (label == code.labels.end())
         {
            manifests::refuse("track ", song.tracks.size(), ": undefined label ", shown(target.label));
         }

         bytes::put(std::span(song.data).subspan(start + target.at, song_format::kTargetBytes), start + label->second);
      }
   }

   if (song.data.size() > kLargestSong)
   {
      manifests::refuse(song.data.size(), " bytes of song data (at most ", kLargestSong, ")");
   }

   return song;
}

} // namespace

MidiSong convert(const Bytes& data, const MidiOptions& options, const std::string& name)
{
   check(options);
   MidiReader reader(data, options.factor);
   MidiEvents sequence = reader.sequence();
   MidiTrackWriter writer(options);
   std::vector<TrackCode> codes;
   std::vector<MidiSong::Source> sources;

   for (int number = 0; number < count_of(reader.tracks()); number++)
   {
      for (int channel = 0; channel < kChannels; channel++)
      {
         MidiTrack track = reader.read_track(at(reader.tracks(), number), channel);

         if (!track.has_notes)
         {
            continue;
         }

         TimedTrack timed = prepare(track.events, sequence, reader.division(), options, codes.empty());

         if (codes.empty())
         {
            // The first track alone sets the speed.
            std::erase_if(sequence, [](const MidiEvent& one) { return one.kind == MidiKind::Tempo; });
         }

         if (options.compress)
         {
            find_patterns(timed.events);
         }

         codes.push_back(writer.write(timed));
         sources.push_back({number, channel});
      }
   }

   if (count_of(codes) > kMaxTracks)
   {
      manifests::refuse(codes.size(), " tracks (at most ", kMaxTracks, ")");
   }

   return {options.name.value_or("").empty() ? name : *options.name, options, join(codes), std::move(sources)};
}

json::Object MidiSong::entry(const std::string& path, const std::optional<std::string>& key) const
{
   json::Array tracks;

   for (int track : song.tracks)
   {
      tracks.add(track);
   }

   return {{"key", key.value_or("song:" + name)}, {"instruments", options.instruments},
           {"priority", options.priority}, {"reverb", options.reverb ? json::Value(*options.reverb) : json::Value()},
           {"data", path}, {"tracks", std::move(tracks)}};
}

} // namespace jasper::audio::midi
