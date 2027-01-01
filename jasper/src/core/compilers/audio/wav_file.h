/// @file
/// A sound file with one channel: its samples and what it says about playing them.
#pragma once

#include <cstdint>
#include <vector>

#include "bytes.h"
#include "compilers/audio/audio_rules.h"

namespace jasper::audio
{

/// A sound file. Every problem of one is a ManifestError.
struct WavFile
{
   uint32_t rate = 0;                 ///< Samples per second.
   std::vector<double> values;        ///< The samples, from -1 to 1.
   uint32_t loop_start = 0;
   int loop_end = 0;                  ///< Where the sample (and its loop) ends.
   bool loop = false;
   int key = rules::kDefaultKey;      ///< The key it was recorded at.
   double tune = 0;                   ///< Hundredths of a key it is tuned by.
   uint32_t stored_pitch = 0;         ///< The exact pitch another tool stored, or 0.
   uint32_t stored_length = 0;        ///< The exact length another tool stored, or 0.

   /// Reads a file's bytes.
   static WavFile read(const Bytes& data);
};

} // namespace jasper::audio
