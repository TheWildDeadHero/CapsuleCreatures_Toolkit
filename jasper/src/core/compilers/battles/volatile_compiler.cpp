/// @file
/// See volatile_compiler.h.
#include "compilers/battles/volatile_compiler.h"

#include <algorithm>

#include "collections.h"
#include "compilers/battles/battle_messages.h"
#include "compilers/battles/condition_compiler.h"

namespace jasper::battles
{

namespace
{

/// Names of flags, each with its bit.
using Flags = std::vector<std::pair<std::string, int>>;

constexpr const char* kTurn = "turn";
constexpr const char* kUntilSwitch = "until_switch";
constexpr const char* kMessage = "message";
constexpr int kLowestChain = 2;

const Keys kVolatileKeys = {"name", "duration", "counts", "counter", "word", "clears_on", "passes", "skip", "chain",
                            "texts", "hud", "tags", "bound_to"};
const Keys kChainKeys = {"den", "cap", "kept_by"};
const Keys kSideKeys = {"name", "turns", "layers", "texts", "tags"};
const Keys kFieldKeys = {"name", "turns", "texts", "tags"};

std::optional<Turns> rolled_of(const json::Value& duration, const std::string& place)
{
   std::string where = place + ".duration";
   const json::Array* range = duration.array();

   if (range == nullptr)
   {
      if (position(VolatileCompiler::durations(), duration) < 0)
      {
         refuse(where, ": [min, max], \"turn\" or \"until_switch\"");
      }

      return std::nullopt;
   }

   int low = integer(!range->empty() ? (*range)[0] : json::Value(), 0, kU8Max, where);
   int high = integer(range->size() > 1 ? (*range)[1] : json::Value(), low, kU8Max, where);

   if (range->size() != kPair)
   {
      refuse(where, ": [min, max]");
   }

   return Turns{low, high};
}

int cleared_by(const json::Object& entry, const std::string& place)
{
   std::vector<std::string> all = mapped(VolatileCompiler::clears_on(), [](const auto& one) { return one.first; });
   std::vector<std::string> names = name_list(entry.get("clears_on", json::Array::of(all)), place + ".clears_on");

   if (!without(names, all).empty())
   {
      refuse(place, ".clears_on: ", join(all, ", "));
   }

   int flags = 0;

   for (const auto& [name, flag] : VolatileCompiler::clears_on())
   {
      flags |= contains(names, name) ? flag : 0;
   }

   return flags;
}

std::optional<Odds> skip_of(const json::Value& value, const std::string& place)
{
   if (value == json::Value(true))
   {
      return Odds{1, 1};
   }

   return value.is_truthy() ? std::optional(odds(value, place + ".skip", kU8Max)) : std::nullopt;
}

std::vector<std::string> tags_of(const json::Object& entry, const std::string& place)
{
   return name_list(entry.get("tags", json::Array()), place + ".tags");
}

} // namespace

const std::vector<std::pair<std::string, int>>& VolatileCompiler::clears_on()
{
   static const Flags kFlags = {{"switch_out", 2}, {"faint", 4}};
   return kFlags;
}

const std::vector<std::string>& VolatileCompiler::durations()
{
   static const std::vector<std::string> kDurations = {kTurn, kUntilSwitch};
   return kDurations;
}

const std::vector<std::string>& VolatileCompiler::counts()
{
   static const std::vector<std::string> kCounts = {"before_move", "end_of_turn"};
   return kCounts;
}

const std::vector<std::string>& VolatileCompiler::bound_to()
{
   static const std::vector<std::string> kBoundTo = {"source"};
   return kBoundTo;
}

VolatileCompiler::VolatileCompiler(std::string where, const BattleTexts& texts,
                                   const std::vector<std::string>& move_flags,
                                   const std::vector<std::string>& messages) :
   where_(std::move(where)), texts_(texts), move_flags_(move_flags), messages_(messages)
{
}

std::vector<VolatileInfo> VolatileCompiler::compile(const json::Value& value)
{
   if (value.array() == nullptr || value.array()->size() > kMaxVolatiles)
   {
      refuse(where_, ": volatiles must be a list of at most ", kMaxVolatiles, " records");
   }

   std::vector<VolatileInfo> found;

   for (const json::Value& given : *value.array())
   {
      std::string place = message(where_, ": volatiles[", found.size(), "]");
      const json::Object& entry = check_keys(given, kVolatileKeys, place);
      const std::string* name = entry.text("name");

      if (name == nullptr || std::ranges::find(found, *name, &VolatileInfo::source_name) != found.end())
      {
         refuse(place, ": needs a name of its own");
      }

      found.push_back(one(entry, *name, place));
   }

   return found;
}

std::vector<SideConditionInfo> VolatileCompiler::compile_sides(const json::Value& value) const
{
   std::vector<SideConditionInfo> found;

   for (const json::Value& given : list(value, "side_conditions", kMaxSideConditions))
   {
      std::string place = message(where_, ": side_conditions[", found.size(), "]");
      const json::Object& entry = check_keys(given, kSideKeys, place);
      SideConditionInfo made;
      made.name = texts_.text(entry.get("name"), place + ".name");
      made.source_name = text_in(entry, "name");
      made.turns = integer(entry.get("turns", 0), 0, kU8Max, place + ".turns");
      made.layers = integer(entry.get("layers", 1), 1, kU8Max, place + ".layers");
      made.texts = texts_of(entry, place);
      made.tags = tags_of(entry, place);
      found.push_back(std::move(made));
   }

   check_names(found, "side_conditions");
   return found;
}

std::vector<FieldConditionInfo> VolatileCompiler::compile_fields(const json::Value& value) const
{
   std::vector<FieldConditionInfo> found;

   for (const json::Value& given : list(value, "field_conditions", kMaxFieldConditions))
   {
      std::string place = message(where_, ": field_conditions[", found.size(), "]");
      const json::Object& entry = check_keys(given, kFieldKeys, place);
      FieldConditionInfo made;
      made.name = texts_.text(entry.get("name"), place + ".name");
      made.source_name = text_in(entry, "name");
      made.turns = integer(entry.get("turns", 0), 0, kU8Max, place + ".turns");
      made.texts = texts_of(entry, place);
      made.tags = tags_of(entry, place);
      found.push_back(std::move(made));
   }

   check_names(found, "field_conditions");
   return found;
}

VolatileInfo VolatileCompiler::one(const json::Object& entry, const std::string& name, const std::string& place)
{
   json::Value duration = entry.get("duration", kUntilSwitch);
   VolatileInfo made;
   made.rolled = rolled_of(duration, place);
   int counted = position(counts(), entry.get("counts", counts().front()));

   if (counted < 0 || (entry.contains("counts") && !made.rolled))
   {
      refuse(place, ".counts: ", join(counts(), " or "), ", for a [min, max] duration");
   }

   made.counts_before_move = counted == 0;
   made.chain = chain_of(entry.get("chain"), place);

   if (made.chain && made.rolled)
   {
      refuse(place, ": a chain and a [min, max] duration would share its counter");
   }

   if (made.chain && !duration.is(kUntilSwitch))
   {
      refuse(place, ": a chain's volatile stays on (duration until_switch): its handlers count and reset the chain "
                    "while it is on");
   }

   made.counter = entry.get("counter").is_truthy() || made.rolled || made.chain ? counters_++ : kNone8;
   made.word = entry.get("word").is_truthy() ? words_++ : kNone8;

   if (counters_ > kMaxCounters || words_ > kMaxWords)
   {
      refuse(place, ": at most ", kMaxCounters, " volatile counters and ", kMaxWords, " words in all");
   }

   made.source = source_of(entry.get("bound_to"), place);
   made.flags = (duration.is(kTurn) ? kLastsATurn : 0) | (made.source != kNone8 ? kBound : 0) |
                cleared_by(entry, place) | (entry.get("passes").is_truthy() ? kPasses : 0) |
                (entry.get("hud").is_truthy() ? kShown : 0);
   made.skip = skip_of(entry.get("skip", false), place);
   made.texts = texts_of(entry, place);

   if (made.skip && !made.texts.contains(condition_compiler::kSkip))
   {
      refuse(place, ".texts: a lost turn needs a skip text");
   }

   made.name = texts_.text(name, place + ".name");
   made.source_name = name;
   made.tags = tags_of(entry, place);
   return made;
}

std::optional<ChainInfo> VolatileCompiler::chain_of(const json::Value& value, const std::string& place) const
{
   if (value.is_null())
   {
      return std::nullopt;
   }

   std::string where = place + ".chain";
   const json::Object& given = check_keys(value, kChainKeys, where);
   int den = integer(given.get("den"), kLowestChain, kU8Max, where + ".den");
   int cap = integer(given.get("cap"), 1, kMaxChainCap, where + ".cap");
   int64_t power = 1;

   for (int i = 0; i < cap && power <= INT32_MAX; i++)
   {
      power *= den;
   }

   if (power > INT32_MAX)
   {
      refuse(where, ": den^cap must stay below 2^31");
   }

   const json::Value& kept_by = given.get("kept_by");

   if (!kept_by.is_null() && position(move_flags_, kept_by) < 0)
   {
      refuse(where, ".kept_by: a move flag (move_flags: ", listed(move_flags_), ")");
   }

   return ChainInfo{den, cap, kept_by.is_null() ? std::nullopt : std::optional(*kept_by.text())};
}

int VolatileCompiler::source_of(const json::Value& value, const std::string& place)
{
   if (value.is_null())
   {
      return kNone8;
   }

   if (position(bound_to(), value) < 0)
   {
      refuse(place, ".bound_to: ", join(mapped(bound_to(), [](const std::string& one) { return quote(one); }), " or "));
   }

   if (sources_ >= kMaxBound)
   {
      refuse(place, ": at most ", kMaxBound, " bound volatiles (bound_to) in all");
   }

   return sources_++;
}

OrderedMap<ConditionText> VolatileCompiler::texts_of(const json::Object& entry, const std::string& place) const
{
   json::Value given = entry.get("texts", json::Object());

   if (given.object() == nullptr)
   {
      refuse(place, ".texts must map names to texts or {\"message\": name}");
   }

   OrderedMap<ConditionText> found;

   for (const auto& [slot, value] : *given.object())
   {
      std::string where = place + ".texts." + slot;

      if (const json::Object* reference = value.object())
      {
         const std::string* name = reference->text(kMessage);

         if (reference->size() != 1 || name == nullptr || name->empty() || !contains(messages_, *name))
         {
            refuse(where, ": {\"message\": NAME} names an engine message the manifest gives (messages: ",
                   join(battle_messages::present(messages_), ", "), ")");
         }

         found.add(slot, {.message = *name});
      }
      else
      {
         found.add(slot, {.codes = texts_.term_text(value, where, {"user", "target"})});
      }
   }

   return found;
}

json::Array VolatileCompiler::list(const json::Value& value, const std::string& key, int most) const
{
   if (value.array() == nullptr || count_of(*value.array()) > most)
   {
      refuse(where_, ": ", key, " must be a list of at most ", most, " records");
   }

   return *value.array();
}

template <typename Info>
void VolatileCompiler::check_names(const std::vector<Info>& found, const std::string& key) const
{
   if (distinct(mapped(found, &Info::source_name)).size() != found.size())
   {
      refuse(where_, ": ", key, ": two records share a name");
   }
}

} // namespace jasper::battles
