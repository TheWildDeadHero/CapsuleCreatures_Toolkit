/// @file
/// See sample_converter.h.
#include "compilers/audio/sample_converter.h"

#include <algorithm>
#include <cmath>
#include <limits>

#include "compilers/assets/asset_input.h"
#include "compilers/audio/song_format.h"
#include "compilers/manifests.h"
#include "files.h"
#include "json/json_text.h"
#include "numbers.h"

namespace jasper::audio
{

namespace
{

constexpr uint32_t kCompressedFlag = 1;
constexpr uint32_t kLoopFlag = 1U << 30;
constexpr double kCentsPerOctave = 1200;
constexpr double kPitchScale = 1024;
constexpr size_t kPlainAlign = 4;

std::optional<double> real(const json::Value& value)
{
   if (const double* decimal = value.decimal())
   {
      return *decimal;
   }

   std::optional<int64_t> whole = rules::whole(value);
   return whole ? std::optional(static_cast<double>(*whole)) : std::nullopt;
}

} // namespace

SampleOptions SampleOptions::of(const json::Object& entry)
{
   SampleOptions options;
   const std::string* format = entry.text("format");
   int64_t lookahead = rules::cut(entry.get("lookahead")).value_or(0);

   options.is_compressed = format != nullptr && *format == rules::kCompressed;
   options.pad = entry.get("pad", true).is_truthy();
   options.loop_start = rules::cut(entry.get("loop_start"));
   options.length = rules::cut(entry.get("length"));
   options.key = rules::cut(entry.get("key"));
   options.tune = real(entry.get("tune_cents"));

   if (lookahead != 0)
   {
      options.lookahead = static_cast<int>(std::clamp<int64_t>(lookahead, dpcm::kLookaheadMin, dpcm::kLookaheadMax));
   }

   return options;
}

Bytes ConvertedSample::header() const
{
   uint32_t flags = (format == rules::kCompressed ? kCompressedFlag : 0) | (loop ? kLoopFlag : 0);
   Bytes made;

   for (uint32_t field : {flags, pitch, static_cast<uint32_t>(loop_start), static_cast<uint32_t>(length)})
   {
      bytes::add(made, field);
   }

   return made;
}

json::Object ConvertedSample::entry(const std::string& key, const std::string& path) const
{
   return {{"key", key}, {"format", format}, {"pitch", int64_t{pitch}}, {"loop", loop}, {"loop_start", loop_start},
           {"length", length}, {"data", path}};
}

ConvertedSample convert_entry(const json::Object& entry, const std::filesystem::path& folder)
{
   if (!entry.contains("wav"))
   {
      throw ManifestError("an author-form sample needs 'wav'");
   }

   std::filesystem::path path = folder / json::words(entry.get("wav"));
   Bytes data;

   try
   {
      data = read_file(path);
   }
   catch (const FileError& e)
   {
      throw ManifestError(asset_input::reason_of(path, e));
   }

   return convert(WavFile::read(data), SampleOptions::of(entry));
}

ConvertedSample convert(const WavFile& file, const SampleOptions& options)
{
   int64_t start = options.loop_start ? std::min<int64_t>(*options.loop_start, file.loop_end) : file.loop_start;
   int end = static_cast<int>(std::clamp<int64_t>(options.length.value_or(file.loop_end),
                                                  std::numeric_limits<int>::min(), file.loop_end));
   int key = options.key ? static_cast<int>(std::clamp<int64_t>(*options.key, 0, song_format::kMaxKey)) : file.key;
   uint32_t pitch = file.stored_pitch != 0 ? file.stored_pitch
                                           : pitch_of(file.rate, key, options.tune.value_or(file.tune));
   std::vector<int> levels;

   for (int i = 0; i < end; i++)
   {
      levels.push_back(dpcm::quantize(file.values[static_cast<size_t>(i)]));
   }

   Bytes data;

   if (options.is_compressed)
   {
      data = dpcm::encode(levels, options.lookahead, options.pad);
   }
   else
   {
      data.assign(levels.begin(), levels.end());
      data.resize((data.size() + kPlainAlign - 1) / kPlainAlign * kPlainAlign);
   }

   return {options.is_compressed ? rules::kCompressed : rules::kPlain, pitch, file.loop || options.loop_start, start,
           file.stored_length != 0 ? file.stored_length : end, std::move(data), end};
}

uint32_t pitch_of(int64_t rate, int key, double cents)
{
   double frequency = static_cast<double>(rate);

   if (key != rules::kDefaultKey || cents != 0)
   {
      frequency *= std::pow(kHalves, static_cast<double>(rules::kDefaultKey - key) / song_format::kOctave +
                               cents / kCentsPerOctave);
   }

   // Only the lowest 32 bits are kept.
   constexpr double kRange = static_cast<double>(uint64_t{1} << 32);
   double kept = std::fmod(std::trunc(frequency * kPitchScale), kRange);
   return std::isfinite(kept) ? static_cast<uint32_t>(static_cast<int64_t>(kept)) : 0;
}

} // namespace jasper::audio
