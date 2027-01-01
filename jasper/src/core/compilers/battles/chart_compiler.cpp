/// @file
/// See chart_compiler.h.
#include "compilers/battles/chart_compiler.h"

#include <algorithm>

#include "collections.h"
#include "compilers/battles/battle_messages.h"
#include "compilers/rulesets/formula_math.h"
#include "compilers/rulesets/ruleset_limits.h"

namespace jasper::battles
{

bool TierInfo::is_scale() const
{
   return kind == chart_compiler::kScale;
}

int TierInfo::kind_id() const
{
   return index_of(chart_compiler::tier_kinds(), kind);
}

int ChartInfo::combine_id() const
{
   return index_of(chart_compiler::combine_modes(), combine);
}

ChartScale ChartInfo::scale() const
{
   std::vector<TierInfo> scaling = kept(tiers, &TierInfo::is_scale);
   ChartScale made = {.combine = combine, .factors = {kQ8One}, .exps = {0}, .types = types_per_species + added_types};

   if (!scaling.empty())
   {
      made.factors = mapped(scaling, [](const TierInfo& tier) { return int64_t{tier.q8}; });
      made.exps = mapped(scaling, [](const TierInfo& tier) { return int64_t{tier.exp}; });
   }

   return made;
}

TypeEffect ChartInfo::effect(int move_type, const std::vector<int>& defender) const
{
   auto is_type = [&](int type) { return type >= 0 && type < type_count; };
   TypeEffect joined;

   for (int type : defender)
   {
      if (!is_type(move_type) || !is_type(type))
      {
         continue;
      }

      int index = at(matchups, move_type * type_count + type);
      const TierInfo& tier = at(tiers, index);

      if (!tier.is_scale())
      {
         return {.decisive = tier.kind, .tier = index};
      }

      joined.exp += tier.exp;
      joined.q8 = std::min(kU16Max, (joined.q8 * tier.q8) >> ruleset_limits::kQ8Shift);
      joined.factors.push_back(tier.q8);
   }

   if (combine == chart_compiler::kExponent)
   {
      joined.q8 = formula_math::pow2(kQ8One, joined.exp);
   }

   return joined;
}

namespace chart_compiler
{

namespace
{

constexpr const char* kDefaultCombine = "multiply";
constexpr int kHighestExponent = ruleset_limits::kPow2MaxUp;
constexpr int kLowestExponent = -ruleset_limits::kQ8Shift;
constexpr const char* kKnockOut = "ko";

const Keys kTypeKeys = {"name", "color"};
const Keys kChartKeys = {"tiers", "combine", "messages", "types_per_species", "added_types", "default", "matchups"};
const Keys kTierKeys = {"name", "q8", "decisive", "message"};
const Keys kMessageKeys = {"above", "below"};

int message_number(const json::Value& value, const std::vector<std::string>& messages, const std::string& where)
{
   if (value.is_null())
   {
      return kNone8;
   }

   int number = value.is(battle_messages::kAbsent) ? -1 : position(messages, value);

   if (number < 0)
   {
      refuse(where, ": an engine message key the manifest gives (", join(battle_messages::present(messages), ", "),
             ") or null");
   }

   return number;
}

TierInfo tier(const json::Object& entry, const std::vector<TierInfo>& others, const std::string& combine,
              const std::vector<std::string>& messages, const std::string& place)
{
   const std::string* name = entry.text("name");

   if (name == nullptr || name->empty() || std::ranges::find(others, *name, &TierInfo::name) != others.end())
   {
      refuse(place, ".name: a name no other tier uses");
   }

   const std::string marked = " (" + *name + ")";

   if (const json::Value& decisive = entry.get("decisive"); !decisive.is_null())
   {
      if ((!decisive.is(kZero) && !decisive.is(kKnockOut)) || entry.contains("q8"))
      {
         refuse(place, marked, ": decisive is \"zero\" or \"ko\", without q8");
      }

      return {*name, *decisive.text(), 0, 0, message_number(entry.get("message"), messages, place + ".message")};
   }

   if (entry.contains("message"))
   {
      refuse(place, marked, ": only a decisive tier has a message (a scaling result says chart.messages.above / "
                            "below)");
   }

   int q8 = integer(entry.get("q8"), 0, kU16Max,
                    message(place, ".q8 (", *name, ": a scaling tier's Q8 factor, 256 = x1)"));
   std::optional<int> exponent = combine == kExponent ? exponent_of(q8) : 0;

   if (!exponent)
   {
      refuse(place, ".q8", marked, ": combine \"exponent\" needs a power of two times 256 (2^", kLowestExponent,
             " to 2^", kHighestExponent, "), got ", q8);
   }

   return {*name, kScale, q8, *exponent, kNone8};
}

std::vector<TierInfo> compile_tiers(const json::Value& value, const std::string& combine,
                                    const std::vector<std::string>& messages, const std::string& where)
{
   const json::Array* entries = value.array();

   if (entries == nullptr || entries->empty() || entries->size() > kMaxTiers)
   {
      refuse(where, ": chart.tiers lists 1 to ", kMaxTiers, " tiers");
   }

   std::vector<TierInfo> tiers;

   for (const json::Value& entry : *entries)
   {
      std::string place = message(where, ": chart.tiers[", tiers.size(), "]");
      tiers.push_back(tier(check_keys(entry, kTierKeys, place), tiers, combine, messages, place));
   }

   return tiers;
}

int tier_of(const json::Value& value, const std::vector<TierInfo>& tiers, const std::string& where)
{
   int named = position(mapped(tiers, &TierInfo::name), value);

   if (named >= 0)
   {
      return named;
   }

   if (value.integer() != nullptr || value.decimal() != nullptr)
   {
      double factor = value.integer() != nullptr ? static_cast<double>(*value.integer()) : *value.decimal();
      auto fits = [&](const TierInfo& tier)
      {
         return factor == 0 ? tier.kind == kZero : tier.is_scale() && tier.q8 == factor * static_cast<double>(kQ8One);
      };

      if (std::ranges::count_if(tiers, fits) == 1)
      {
         return place_of_first(tiers, fits);
      }
   }

   refuse(where, ": a tier (", names_joined(tiers, &TierInfo::name), ") or the multiplier of exactly one tier, got ",
          quote(value));
}

} // namespace

const std::vector<std::string>& tier_kinds()
{
   static const std::vector<std::string> kKinds = {kScale, kZero, kKnockOut};
   return kKinds;
}

const std::vector<std::string>& combine_modes()
{
   static const std::vector<std::string> kModes = {kExponent, kDefaultCombine, "sequential"};
   return kModes;
}

std::vector<TypeInfo> compile_types(const json::Array& entries, const std::string& where, const BattleTexts& texts)
{
   std::vector<TypeInfo> types;

   for (const json::Value& value : entries)
   {
      std::string place = message("types[", types.size(), "]");
      std::string full_place = where + ": " + place;
      const json::Object& entry = check_keys(value, kTypeKeys, full_place);
      Codes name = texts.text(entry.get("name"), place + ".name");
      types.push_back({std::move(name), integer(entry.get("color", 0), 0, kU8Max, place + ".color")});
   }

   return types;
}

ChartInfo compile(const json::Value& value, const NameIndex& types, const std::string& where,
                  const std::vector<std::string>& messages)
{
   const json::Object* given = value.object();

   if (given == nullptr || !given->contains("tiers"))
   {
      refuse(where, ": chart is {tiers, combine, messages, types_per_species, added_types, default, matchups}: "
                    "declare chart.tiers and move the attacker rows under chart.matchups");
   }

   std::string place = where + ": chart";
   check_keys(value, kChartKeys, place);
   json::Value combine = given->get("combine", kDefaultCombine);

   if (position(combine_modes(), combine) < 0)
   {
      refuse(place, ".combine is one of ", join(combine_modes(), ", "));
   }

   std::vector<TierInfo> tiers = compile_tiers(given->get("tiers"), *combine.text(), messages, where);
   json::Value said = given->get("messages", json::Object());
   check_keys(said, kMessageKeys, place + ".messages");
   int above = message_number(said.object()->get("above"), messages, place + ".messages.above");
   int below = message_number(said.object()->get("below"), messages, place + ".messages.below");
   int per_species = integer(given->get("types_per_species", 1), 1, ruleset_limits::kMaxTypesPer,
                             place + ".types_per_species");
   int added = integer(given->get("added_types", 0), 0, ruleset_limits::kMaxTypesPer - per_species,
                       message(place, ".added_types (types_per_species + added_types <= ",
                               ruleset_limits::kMaxTypesPer, ")"));
   int usual = given->contains("default") ? tier_of(given->get("default"), tiers, place + ".default")
                                          : place_of_first(tiers, [](const TierInfo& tier)
   {
      return tier.is_scale() && tier.q8 == kQ8One;
   });

   if (usual < 0)
   {
      refuse(place, ".default: name the tier of matchups not given (no tier has q8 256)");
   }

   int count = count_of(types.names());
   std::vector<int> matchups(static_cast<size_t>(count) * static_cast<size_t>(count), usual);
   const json::Value& rows = given->get("matchups");
   const json::Object none;
   const json::Object& stated = rows.is_truthy() ? object_in(rows) : none;

   for (const auto& [attacker, row] : stated)
   {
      int from = types.of(attacker, place + ".matchups");
      std::string row_place = place + ".matchups." + attacker;

      if (row.object() == nullptr)
      {
         refuse(row_place, " must map defending types to tiers");
      }

      for (const auto& [defender, tier] : *row.object())
      {
         int to = types.of(defender, row_place);
         matchups[static_cast<size_t>(from * count + to)] = tier_of(tier, tiers, row_place + "." + defender);
      }
   }

   return {.tiers = std::move(tiers), .combine = *combine.text(), .above = above, .below = below,
           .types_per_species = per_species, .added_types = added, .type_count = count,
           .matchups = std::move(matchups)};
}

std::optional<int> exponent_of(int q8)
{
   for (int exponent = kLowestExponent; exponent <= kHighestExponent; exponent++)
   {
      if (formula_math::pow2(kQ8One, exponent) == q8)
      {
         return exponent;
      }
   }

   return std::nullopt;
}

} // namespace chart_compiler

} // namespace jasper::battles
