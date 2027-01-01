/// @file
/// Samples and waves: importing WAV files, reading levels, changing fields. Refusals are DocumentErrors.
#pragma once

#include <filesystem>
#include <optional>
#include <string>
#include <vector>

#include "compilers/audio/sample_converter.h"
#include "documents/document.h"
#include "json/value.h"

namespace jasper::audio
{

/// How a WAV file is imported. What is left out is taken from the file.
struct WavOptions
{
   std::string format = rules::kPlain;
   int lookahead = 1;                       ///< Levels compressing looks at to choose a step.
   bool pad = true;                         ///< Whether the last compressed block is filled with silence.
   std::optional<int> loop_start = {};
   std::optional<int> length = {};
   std::optional<int> key = {};             ///< The key it was recorded at.
   std::optional<double> tune_cents = {};   ///< Hundredths of a key it is tuned by.

   /// The manifest's entry of a file with these options.
   json::Object entry(const std::string& file) const;
};

namespace samples
{

/// Makes a sample of a WAV file.
ConvertedSample convert_wav(const std::filesystem::path& path, const WavOptions& options);

/// Imports a WAV file as a sample.
/// @param replace  whether it may take the place of a sample with that name
/// @return the sample's entry
json::Object import_wav(Document& document, const std::filesystem::path& path, const std::string& name,
                        const WavOptions& options, bool replace = false);

/// The bytes of a sample.
Bytes bytes_of(const Document& document, const std::string& key);

/// The levels of a sample, -128 to 127.
/// @param limit  most levels, or nothing for all
std::vector<int> levels(const Document& document, const std::string& key, std::optional<int> limit = std::nullopt);

/// The levels of a sample that is not in a manifest yet; throws ManifestError when its bytes are damaged.
std::vector<int> levels(const ConvertedSample& sample);

/// Sets a field of a sample.
void set_field(Document& document, const std::string& key, const std::string& name, const json::Value& value);

/// The levels of a wave, 0 to 15.
std::vector<int> wave_levels(const std::string& text);

/// Adds a wave of 32 levels from 0 to 15.
/// @return its key
std::string add_wave(Document& document, const std::string& name, const std::vector<int>& levels);

} // namespace samples

} // namespace jasper::audio
