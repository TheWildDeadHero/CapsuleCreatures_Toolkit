/// @file
/// See delayed_hits.h.
#include "compilers/battles/delayed_hits.h"

#include <algorithm>

#include "collections.h"
#include "compilers/battles/checks.h"

namespace jasper::battles::delayed_hits
{

namespace
{

const Keys kHitKeys = {"name", "at_use", "typed", "crit", "accuracy", "miss_message"};

DelayedHit hit(const json::Object& entry, const std::vector<DelayedHit>& others, const std::string& place,
               const std::vector<std::string>& messages)
{
   const std::string* name = entry.text("name");

   if (name == nullptr || name->empty() || std::ranges::find(others, *name, &DelayedHit::name) != others.end())
   {
      refuse(place, ": needs a name of its own");
   }

   json::Value taken = entry.get("at_use", json::Array::of(at_use()));
   std::vector<std::string> parts = taken.array() != nullptr ? taken.array()->texts() : std::vector<std::string>();

   if (taken.array() == nullptr || parts.size() != taken.array()->size() || !without(parts, at_use()).empty() ||
       distinct(parts).size() != parts.size())
   {
      refuse(place, ".at_use: a list of ", join(at_use(), ", "), " (each once)");
   }

   DelayedHit made = {.name = *name, .at_use = 0, .flags = 0, .accuracy = 0, .missed = 0, .miss_message = {}};

   for (const std::string& part : parts)
   {
      made.at_use |= 1 << index_of(at_use(), part);
   }

   for (int bit = 0; bit < count_of(hit_flags()); bit++)
   {
      made.flags |= flag(entry, at(hit_flags(), bit), true, place) ? 1 << bit : 0;
   }

   made.accuracy = integer(entry.get("accuracy", 0), 0, kPercent, place + ".accuracy");
   json::Value miss = entry.get("miss_message", kDefaultMissMessage);

   if (miss.text() == nullptr)
   {
      refuse(place, ".miss_message: an engine message key");
   }

   made.missed = position(messages, miss);

   if (made.missed < 0)
   {
      refuse(place, ".miss_message: ", quote(miss), " is not one of the battle's messages");
   }

   made.miss_message = *miss.text();
   return made;
}

} // namespace

const std::vector<std::string>& at_use()
{
   static const std::vector<std::string> kParts = {"stats", "stages", "level", "types", "target_defense"};
   return kParts;
}

const std::vector<std::string>& hit_flags()
{
   static const std::vector<std::string> kFlags = {"typed", "crit"};
   return kFlags;
}

std::vector<DelayedHit> compile(const json::Value& value, const std::string& where,
                                const std::vector<std::string>& messages)
{
   if (value.is_null())
   {
      return {};
   }

   if (value.array() == nullptr || value.array()->size() > kNone8)
   {
      refuse(where, ": delayed_hits must be a list of at most ", kNone8, " records");
   }

   std::vector<DelayedHit> hits;

   for (const json::Value& entry : *value.array())
   {
      std::string place = message(where, ": delayed_hits[", hits.size(), "]");
      hits.push_back(hit(check_keys(entry, kHitKeys, place), hits, place, messages));
   }

   return hits;
}

std::vector<std::string> write(const std::vector<DelayedHit>& hits)
{
   constexpr int kDigits = 2;
   std::vector<std::string> lines = {"const DelayedHitData kDelayedHits[] = {"};

   for (const DelayedHit& hit : hits)
   {
      lines.push_back(message("    {", hex_text(static_cast<uint32_t>(hit.at_use), kDigits), ", ",
                              hex_text(static_cast<uint32_t>(hit.flags), kDigits), ", ", hit.accuracy, ", ",
                              hit.missed, "},   // ", hit.name));
   }

   if (hits.empty())
   {
      lines.emplace_back("    {0, 0, 0, 0xFF},");
   }

   lines.emplace_back("};");
   return lines;
}

} // namespace jasper::battles::delayed_hits
