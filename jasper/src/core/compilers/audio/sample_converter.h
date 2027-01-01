/// @file
/// Makes samples from sound files.
#pragma once

#include <cstdint>
#include <filesystem>
#include <optional>
#include <string>

#include "bytes.h"
#include "compilers/audio/dpcm.h"
#include "compilers/audio/wav_file.h"
#include "json/value.h"

namespace jasper::audio
{

/// How a sound file becomes a sample. What is left out is taken from the file.
struct SampleOptions
{
   bool is_compressed = false;
   int lookahead = dpcm::kLookaheadDefault;   ///< Levels compressing looks at to choose a step.
   bool pad = true;                           ///< Whether the last compressed block is filled with silence.
   std::optional<int64_t> loop_start = {};
   std::optional<int64_t> length = {};
   std::optional<double> tune = {};           ///< Hundredths of a key it is tuned by.
   std::optional<int64_t> key = {};           ///< The key it was recorded at.

   /// The options of a manifest's entry.
   static SampleOptions of(const json::Object& entry);
};

/// A sample as the manifest and the ROM hold it.
struct ConvertedSample
{
   std::string format;
   uint32_t pitch;         ///< Samples per second at the base key, times 1024.
   bool loop;
   int64_t loop_start;
   int64_t length;         ///< In samples.
   Bytes data;
   int samples;            ///< How many samples the bytes hold.

   /// The ROM's header of it.
   Bytes header() const;

   /// The manifest's entry of it.
   /// @param key   its key
   /// @param path  the file with its bytes
   json::Object entry(const std::string& key, const std::string& path) const;
};

/// Makes the sample of a manifest's entry that names a "wav"; throws ManifestError.
ConvertedSample convert_entry(const json::Object& entry, const std::filesystem::path& folder);

ConvertedSample convert(const WavFile& file, const SampleOptions& options);

/// The pitch of a sample.
/// @param rate   samples per second
/// @param key    the key it was recorded at
/// @param cents  hundredths of a key it is tuned by
uint32_t pitch_of(int64_t rate, int key = rules::kDefaultKey, double cents = 0);

} // namespace jasper::audio
