/// @file
/// How a MIDI file becomes a song.
#pragma once

#include <cstdint>
#include <optional>
#include <string>

#include "json/value.h"

namespace jasper::audio::midi
{

/// Ticks of a quarter note.
inline constexpr int kClocksPerBeat = 24;

/// How much finer the finer ticks are.
inline constexpr int kFineFactor = 2;

/// Every problem of an option is a ManifestError.
struct MidiOptions
{
   static constexpr int kFullVolume = 127;

   int64_t volume = kFullVolume;
   std::string instruments = "instruments:dummy";   ///< The instrument set's key.
   int64_t priority = 0;
   std::optional<int64_t> reverb = {};              ///< The echo the song sets, or nothing to leave it.
   int factor = 1;                                  ///< 1, or kFineFactor for ticks half as long.
   bool exact_gate = false;                         ///< Whether notes keep their exact length.
   bool compress = true;                            ///< Whether what repeats is left out.
   std::optional<std::string> name = {};            ///< The song's name, or nothing for the caller's.

   /// Reads options written as a command line has them.
   static MidiOptions parse(const std::string& text);

   /// The options of a manifest's song: its "options" text, then its own fields.
   static MidiOptions of(const json::Object& entry);

   /// The options as a command line has them.
   std::string text() const;
};

} // namespace jasper::audio::midi
