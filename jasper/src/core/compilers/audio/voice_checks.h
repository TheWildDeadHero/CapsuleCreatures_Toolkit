/// @file
/// Checks of a voice: its kind, its numbers and what it names.
#pragma once

#include <cstdint>
#include <initializer_list>
#include <map>
#include <optional>
#include <set>
#include <string>
#include <vector>

#include "json/value.h"

namespace jasper::audio
{

/// The keys an audio manifest has.
struct AudioKeys
{
   using Names = std::set<std::string>;

   std::map<std::string, Names> kinds;      ///< By kind.
   std::optional<Names> compressed = {};    ///< The compressed samples, or nothing when nobody looked.

   /// Whether there is a key of a kind.
   bool has(const std::string& kind, const std::string& key) const;

   /// The keys of a manifest, without a word about wrong entries.
   static AudioKeys of(const json::Object& manifest);
};

/// Checks a voice, or single numbers of another entry.
class VoiceChecks
{
public:
   /// @param where     what messages call the entry
   /// @param keys      the manifest's keys; must outlive this
   /// @param problems  gets what is wrong; must outlive this
   VoiceChecks(std::string where, const AudioKeys& keys, std::vector<std::string>& problems);

   void check(const json::Value& value);

   /// A number of an entry; what is wrong with it goes to the list.
   /// @param missing  the default, or nothing when it must be there
   /// @return it, or the smallest
   int64_t check_number(const json::Object& entry, const std::string& name, int64_t lowest, int64_t highest,
                        std::optional<int64_t> missing = 0);

private:
   void check_tone(const json::Object& voice, const std::string& kind);
   void check_numbers(const json::Object& voice, std::initializer_list<const char*> names, int64_t highest);
   void check_reference(const json::Object& voice, const std::string& name);
   void check_compressed(const json::Object& voice);

   template <typename... Pieces>
   void tell(const Pieces&... pieces);

   std::string where_;
   const AudioKeys& keys_;
   std::vector<std::string>& problems_;
};

} // namespace jasper::audio
