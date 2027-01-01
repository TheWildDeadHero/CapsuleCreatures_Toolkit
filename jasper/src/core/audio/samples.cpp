/// @file
/// See samples.h.
#include "audio/samples.h"

#include <algorithm>
#include <cctype>
#include <limits>

#include "audio/audio_entries.h"
#include "collections.h"
#include "errors.h"
#include "files.h"
#include "text.h"

namespace jasper::audio
{

namespace
{

constexpr const char* kKind = "sample";
constexpr const char* kWave = "wave";
constexpr std::string_view kDigits = "0123456789ABCDEF";

/// Plain bytes as levels.
std::vector<int> signed_bytes(const Bytes& data, size_t count)
{
   std::vector<int> levels;

   for (size_t i = 0; i < std::min(count, data.size()); i++)
   {
      levels.push_back(static_cast<int8_t>(data[i]));
   }

   return levels;
}

} // namespace

json::Object WavOptions::entry(const std::string& file) const
{
   json::Object made = {{"wav", file}, {"format", format}, {"lookahead", lookahead}, {"pad", pad}};

   auto set = [&](const char* name, const auto& value)
   {
      if (value)
      {
         made.set(name, *value);
      }
   };
   set("loop_start", loop_start);
   set("length", length);
   set("key", key);
   set("tune_cents", tune_cents);
   return made;
}

namespace samples
{

ConvertedSample convert_wav(const std::filesystem::path& path, const WavOptions& options)
{
   if (options.format != rules::kPlain && options.format != rules::kCompressed)
   {
      throw DocumentError(message("format must be one of ", rules::kPlain, ", ", rules::kCompressed));
   }

   std::filesystem::path full = full_path(path);
   std::string name = full.filename().string();

   try
   {
      return convert_entry(options.entry(name), full.parent_path());
   }
   catch (const ManifestError& e)
   {
      throw DocumentError(message(name, ": ", e.what()));
   }
}

json::Object import_wav(Document& document, const std::filesystem::path& path, const std::string& name,
                        const WavOptions& options, bool replace)
{
   std::string key = audio_entries::full_key(name, kKind);
   bool is_old = replace && contains(audio_entries::keys(document, kKind), key);
   std::string relative = is_old ? audio_entries::entry(document, key).text_or("data", "") : "";

   if (!is_old)
   {
      audio_entries::new_key(document, key, kKind);
   }

   ConvertedSample sample = convert_wav(path, options);

   if (relative.empty())
   {
      relative = audio_entries::unique_file(document, "samples", audio_entries::file_stem(key), ".bin");
   }

   json::Object entry = sample.entry(key, relative);
   audio_entries::edit_with_file(document, message("Import ", path.filename().string(), " as ", key), relative,
                                 sample.data, [&](json::Object& data)
   {
      audio_entries::put(data.array_or_new("samples"), key, is_old, entry);
   });
   return entry;
}

Bytes bytes_of(const Document& document, const std::string& key)
{
   const std::string* file = audio_entries::entry(document, key).text("data");

   if (file == nullptr)
   {
      throw DocumentError(message(key, ": no 'data' file"));
   }

   return audio_entries::file_bytes(document, *file);
}

std::vector<int> levels(const Document& document, const std::string& key, std::optional<int> limit)
{
   const json::Object& entry = audio_entries::entry(document, key);
   Bytes data = bytes_of(document, key);
   int count = static_cast<int>(std::min<int64_t>(entry.integer("length", 0),
                                                  limit.value_or(std::numeric_limits<int>::max())));

   if (entry.text_or("format", "") == rules::kCompressed)
   {
      try
      {
         return dpcm::decode(data, count);
      }
      catch (const ManifestError& e)
      {
         throw DocumentError(message(key, ": ", e.what()));
      }
   }

   if (count_of(data) < count)
   {
      throw DocumentError(message(key, ": ", data.size(), " bytes for ", count, " samples"));
   }

   return signed_bytes(data, static_cast<size_t>(std::max(count, 0)));
}

std::vector<int> levels(const ConvertedSample& sample)
{
   return sample.format == rules::kCompressed ? dpcm::decode(sample.data, static_cast<int>(sample.length))
                                              : signed_bytes(sample.data, static_cast<size_t>(sample.length));
}

void set_field(Document& document, const std::string& key, const std::string& name, const json::Value& value)
{
   static const std::vector<std::string> kFields = {"pitch", "loop", "loop_start", "length", "format"};

   if (!contains(kFields, name))
   {
      throw DocumentError(message(name, ": a sample's fields are ", join(kFields, ", ")));
   }

   audio_entries::entry(document, key);
   audio_entries::edit(document, message(name, " of ", key), [&](json::Object&)
   {
      audio_entries::live_entry(document, key).set(name, value);
   });
}

std::vector<int> wave_levels(const std::string& text)
{
   return mapped(text, [](char digit)
   {
      size_t level = kDigits.find(static_cast<char>(std::toupper(static_cast<unsigned char>(digit))));
      return level == std::string_view::npos ? -1 : static_cast<int>(level);
   });
}

std::string add_wave(Document& document, const std::string& name, const std::vector<int>& levels)
{
   std::string key = audio_entries::new_key(document, name, kWave);
   int highest = count_of(kDigits) - 1;
   std::string text;

   if (levels.size() != rules::kWaveDigits ||
       std::ranges::any_of(levels, [&](int level) { return level < 0 || level > highest; }))
   {
      throw DocumentError(message("a wave has ", rules::kWaveDigits, " levels 0-", highest));
   }

   for (int level : levels)
   {
      text += kDigits[static_cast<size_t>(level)];
   }

   audio_entries::edit(document, "Add " + key, [&](json::Object& data)
   {
      data.array_or_new("waves").add(json::Object{{"key", key}, {"data", text}});
   });
   return key;
}

} // namespace samples

} // namespace jasper::audio
