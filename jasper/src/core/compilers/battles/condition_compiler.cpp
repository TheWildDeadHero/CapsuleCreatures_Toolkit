/// @file
/// See condition_compiler.h.
#include "compilers/battles/condition_compiler.h"

#include "collections.h"

namespace jasper::battles::condition_compiler
{

namespace
{

constexpr const char* kResidual = "residual";
constexpr const char* kHurts = "hurts";
constexpr const char* kCure = "cure";

const std::vector<std::string> kNeededStatusTexts = {"inflicted", "cured", "already"};
const std::vector<std::string> kNeededWeatherTexts = {"started", "continues", "ended"};

const Keys kEscalatingKeys = {"cap"};
const Keys kStatusKeys = {"name", "texts", "residual", "skip", "cure", "turns", "immune_types", "escalating",
                          "thawed_by_move", "thawed_by_hit", "cured_on_switch", "color", "handlers", "tags"};
const Keys kWeatherKeys = {"name", "texts", "residual", "immune_types", "turns", "handlers", "tags"};

json::Object words_of(const json::Object& entry, const std::vector<std::string>& moments,
                      const std::vector<std::string>& needed, const std::string& place)
{
   json::Value given = entry.get("texts", json::Object());
   json::Object words = check_keys(given, Keys(moments.begin(), moments.end()), place + ".texts");

   for (const std::string& key : needed)
   {
      if (!words.contains(key))
      {
         refuse(place, ".texts: needs ", key);
      }
   }

   return words;
}

OptionalTexts encoded(const json::Object& words, const std::vector<std::string>& order, const std::string& place,
                      const BattleTexts& texts, const std::vector<std::string>& placeholders)
{
   OptionalTexts found;

   for (const std::string& key : order)
   {
      found.add(key, words.contains(key)
                        ? std::optional(texts.term_text(words.get(key), place + ".texts." + key, placeholders))
                        : std::nullopt);
   }

   return found;
}

Odds odds_of(const json::Object& entry, const char* key, const std::string& place)
{
   return entry.get(key).is_truthy() ? odds(entry.get(key), place + "." + key, kU8Max) : Odds{};
}

Turns turns_of(const json::Object& entry, const std::string& place)
{
   json::Value given = entry.get("turns", json::Array{0, 0});

   if (given.array() == nullptr || given.array()->size() < kPair)
   {
      refuse(place, ".turns: [min, max]");
   }

   int low = integer((*given.array())[0], 0, kU8Max, place + ".turns");
   int high = integer((*given.array())[1], low, kU8Max, place + ".turns");

   if ((low == 0) != (high == 0))
   {
      refuse(place, ".turns: [0, 0] (no length) or both at least 1");
   }

   if (high != 0 && (entry.get(kSkip).is_truthy() || entry.get(kCure).is_truthy()))
   {
      refuse(place, ": a status with turns skips every turn until it ends; it takes no skip or cure odds");
   }

   return {low, high};
}

int escalation_of(const json::Value& value, const std::string& place)
{
   if (value.object() == nullptr)
   {
      return value.is_truthy() ? static_cast<int>(kU8Max) : 0;
   }

   json::Object given = check_keys(value, kEscalatingKeys, place + ".escalating");
   return integer(given.get("cap", kU8Max), 1, kU8Max, place + ".escalating.cap");
}

std::vector<std::string> types_of(const json::Object& entry, const NameIndex& types, const std::string& place)
{
   std::string where = place + ".immune_types";
   std::vector<std::string> names = name_list(entry.get("immune_types", json::Array()), where);

   for (const std::string& name : names)
   {
      types.of(name, where);
   }

   return names;
}

std::vector<std::string> tags_of(const json::Object& entry, const std::string& place)
{
   return name_list(entry.get("tags", json::Array()), place + ".tags");
}

std::optional<std::string> text_or_nothing(const json::Value& value)
{
   return value.text() != nullptr ? std::optional(*value.text()) : std::nullopt;
}

StatusInfo status(const json::Object& entry, const NameIndex& types, const std::string& place,
                  const BattleTexts& texts, const std::vector<std::string>& move_flags)
{
   json::Object words = words_of(entry, status_texts(), kNeededStatusTexts, place);
   Odds skip = odds_of(entry, kSkip, place);
   Odds cure = odds_of(entry, kCure, place);
   Turns turns = turns_of(entry, place);
   const json::Value& flag = entry.get("thawed_by_move");

   if (!flag.is_null() && position(move_flags, flag) < 0)
   {
      refuse(place, ".thawed_by_move: name the move flag that cures it (move_flags: ", listed(move_flags), ")");
   }

   int cap = escalation_of(entry.get("escalating", false), place);
   std::vector<std::string> immune = types_of(entry, types, place);
   int residual = q8(entry.get(kResidual, 0), place + "." + kResidual, 0, kU8Max);
   const json::Value& hit = entry.get("thawed_by_hit");

   if (!hit.is_null())
   {
      types.of(hit, place + ".thawed_by_hit");
   }

   StatusInfo made;
   made.texts = encoded(words, status_texts(), place, texts, {"user", "status"});

   if (residual != 0 && !made.texts.at(kResidual))
   {
      refuse(place, ".texts: residual damage needs a residual text");
   }

   if ((skip != Odds{} || turns.high != 0) && !made.texts.at(kSkip))
   {
      refuse(place, ".texts: lost turns need a skip text");
   }

   made.name = texts.text(entry.get("name"), place + ".name");
   made.source_name = text_in(entry, "name");
   made.color = integer(entry.get("color", 0), 0, kU8Max, place + ".color");
   made.tags = tags_of(entry, place);
   made.logic = {.immune = immune, .turns = turns, .skip = skip, .cure = cure, .thaw_flag = text_or_nothing(flag),
                 .thaw_type = text_or_nothing(hit), .residual = residual, .escalation_cap = residual != 0 ? cap : 0,
                 .cured_on_switch = entry.get("cured_on_switch").is_truthy()};
   return made;
}

WeatherInfo weather(const json::Object& entry, const NameIndex& types, const std::string& place,
                    const BattleTexts& texts)
{
   json::Object words = words_of(entry, weather_texts(), kNeededWeatherTexts, place);
   WeatherInfo made;
   made.residual = q8(entry.get(kResidual, 0), place + "." + kResidual, 0, kU8Max);

   if (made.residual != 0 && !words.contains(kHurts))
   {
      refuse(place, ".texts: residual damage needs a hurts text");
   }

   made.immune = types_of(entry, types, place);
   made.name = texts.text(entry.get("name"), place + ".name");
   made.source_name = text_in(entry, "name");
   made.texts = encoded(words, weather_texts(), place, texts, {"user"});
   made.turns = integer(entry.get("turns", 0), 0, kU8Max, place + ".turns");
   made.tags = tags_of(entry, place);
   return made;
}

} // namespace

const std::vector<std::string>& status_texts()
{
   static const std::vector<std::string> kTexts = {"inflicted", kResidual, kSkip, "cured", "already"};
   return kTexts;
}

const std::vector<std::string>& weather_texts()
{
   static const std::vector<std::string> kTexts = {"started", "continues", "ended", kHurts};
   return kTexts;
}

std::vector<std::string> compile_move_flags(const json::Object& battle, const std::string& where)
{
   std::vector<std::string> flags = name_list(battle.get("move_flags", json::Array()), where + ": move_flags");

   if (flags.size() > kMaxMoveFlags)
   {
      refuse(where, ": at most ", kMaxMoveFlags, " move_flags (MoveData::flags is 16 bits)");
   }

   return flags;
}

std::vector<StatusInfo> compile_statuses(const json::Array& entries, const NameIndex& types, const std::string& where,
                                         const BattleTexts& texts, const std::vector<std::string>& move_flags)
{
   std::vector<StatusInfo> found;

   for (const json::Value& value : entries)
   {
      std::string place = message(where, ": statuses[", found.size(), "]");
      found.push_back(status(check_keys(value, kStatusKeys, place), types, place, texts, move_flags));
   }

   return found;
}

std::vector<WeatherInfo> compile_weathers(const json::Array& entries, const NameIndex& types,
                                          const std::string& where, const BattleTexts& texts)
{
   std::vector<WeatherInfo> found;

   for (const json::Value& value : entries)
   {
      std::string place = message(where, ": weathers[", found.size(), "]");
      found.push_back(weather(check_keys(value, kWeatherKeys, place), types, place, texts));
   }

   return found;
}

} // namespace jasper::battles::condition_compiler
