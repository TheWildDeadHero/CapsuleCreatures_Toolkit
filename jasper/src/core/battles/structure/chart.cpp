/// @file
/// See chart.h.
#include "battles/structure/chart.h"

#include <algorithm>
#include <climits>
#include <regex>

#include "battles/battle_kinds.h"
#include "battles/follower.h"
#include "battles/structure/guarded.h"
#include "battles/structure/named_list.h"
#include "collections.h"
#include "compilers/battles/battle_messages.h"
#include "compilers/battles/chart_compiler.h"
#include "compilers/battles/checks.h"
#include "text.h"

namespace jasper::battle_edits
{

using ruleset_limits::kQ8One;

std::optional<double> TierRow::factor() const
{
   return q8 ? std::optional(static_cast<double>(*q8) / static_cast<double>(kQ8One)) : std::nullopt;
}

namespace chart
{

namespace
{

using battle_kinds::kSpecies;
using battle_kinds::kTypes;
namespace compilers = battles::chart_compiler;

constexpr const char* kQ8 = "q8";
constexpr const char* kDecisive = "decisive";
constexpr const char* kMessage = "message";
constexpr const char* kShade = "shade";
constexpr const char* kMatchups = "matchups";
constexpr const char* kZero = "zero";
constexpr const char* kDefaultCombine = "multiply";
constexpr const char* kNoScaleMessage =
   "only a decisive tier has a message (a scaling result says the above / below messages)";

const json::Object& read(const BattleProject& project)
{
   static const json::Object kNothing;
   const json::Object* chart = project.data_of(kKey).child(kKey);
   return chart != nullptr ? *chart : kNothing;
}

json::Object& live(const BattleProject& project)
{
   return project.live(kKey).child_or_new(kKey);
}

json::Object& edit_tier(const BattleProject& project, const std::string& name)
{
   return *edit_named(live(project), kTiers, name);
}

const json::Object& matchups(const BattleProject& project)
{
   static const json::Object kNothing;
   const json::Object* rows = read(project).child(kMatchups);
   return rows != nullptr ? *rows : kNothing;
}

std::string kind_of(const json::Object& tier)
{
   return tier.text_or(kDecisive, kScale);
}

/// A cell of the grid that holds a value.
struct Cell
{
   std::string attacker;
   std::string defender;
};

std::vector<Cell> cells(const BattleProject& project)
{
   std::vector<Cell> found;

   for (const std::string& attacker : matchups(project).keys())
   {
      if (const json::Object* row = matchups(project).child(attacker))
      {
         for (const std::string& defender : row->keys())
         {
            found.push_back({attacker, defender});
         }
      }
   }

   return found;
}

/// Writes a name in the cells of a tier. @param name  nothing only counts them
int rename_cells(const BattleProject& project, const std::string& old, const NewName& name)
{
   std::vector<Cell> found = kept(cells(project), [&](const Cell& cell)
   {
      return tier_of(project, matchups(project).child(cell.attacker)->get(cell.defender)) == old;
   });

   if (name)
   {
      for (const Cell& cell : found)
      {
         live(project).edit_child(kMatchups)->edit_child(cell.attacker)->set(cell.defender, *name);
      }
   }

   return count_of(found);
}

/// Takes the cells away that only say the usual tier.
void drop_default_cells(const BattleProject& project)
{
   std::optional<std::string> usual = default_tier(project);

   if (read(project).child(kMatchups) == nullptr)
   {
      return;
   }

   json::Object& rows = *live(project).edit_child(kMatchups);

   for (const std::string& attacker : rows.keys())
   {
      json::Object* row = rows.edit_child(attacker);

      for (const std::string& defender : row != nullptr ? row->keys() : std::vector<std::string>())
      {
         if (usual && row->get(defender).is(*usual))
         {
            row->remove(defender);
         }
      }

      if (row != nullptr && row->empty())
      {
         rows.remove(attacker);
      }
   }
}

void check_counts(const BattleProject& project)
{
   ChartOptions given = options(project);

   if (given.types_per_species < 1 || given.types_per_species > kMaxTypes)
   {
      deny("types_per_species is 1 to ", kMaxTypes);
   }

   int64_t room = kMaxTypes - given.types_per_species;

   if (given.added_types < 0 || given.added_types > room)
   {
      deny("added_types is 0 to ", room, " (types_per_species + added_types <= ", kMaxTypes, ")");
   }

   std::vector<std::string> over;

   for (const json::Object* one : project.data_of(kSpecies).objects(kSpecies))
   {
      const json::Array* types = one->array(kTypes);

      if (types != nullptr && static_cast<int64_t>(types->size()) > given.types_per_species)
      {
         over.push_back(battles::shown(one->get(kName)));
      }
   }

   if (!over.empty())
   {
      over.resize(std::min(over.size(), kShownUsers));
      deny("these species have more than ", given.types_per_species, " types: ", join(over, ", "));
   }
}

std::string check_name(const BattleProject& project, const std::string& name,
                       const std::optional<std::string>& current)
{
   if (!is_filled(name))
   {
      deny("a tier name can't be empty");
   }

   std::string given = trimmed(name);

   if (given != current && contains(tier_names(project), given))
   {
      deny("there is already a tier ", json::repr(given));
   }

   return given;
}

int64_t check_q8(int64_t value)
{
   if (value < 0 || value > battles::kU16Max)
   {
      deny("a tier's q8 is its Q8 factor from 0 to ", battles::kU16Max, " (", kQ8One, " = x1; got ", value, ")");
   }

   return value;
}

std::optional<std::string> check_message(const BattleProject& project, const std::optional<std::string>& key)
{
   if (key && !contains(message_keys(project), *key))
   {
      deny("no engine message ", json::repr(*key),
           " (an optional message needs its text in the battle's messages first)");
   }

   return key;
}

} // namespace

// -- Reading ----------------------------------------------------------------------------------------------------------

const std::vector<std::string>& decisive_kinds()
{
   static const std::vector<std::string> kKinds = without(compilers::tier_kinds(), {kScale});
   return kKinds;
}

std::vector<std::string> message_keys(const BattleProject& project)
{
   json::Value given = project.data_of(kMessages).get(kMessages, json::Object());
   return kept(battles::battle_messages::declared_messages(given), [](const std::string& key)
   {
      return key != battles::battle_messages::kAbsent;
   });
}

std::vector<std::string> tier_names(const BattleProject& project)
{
   return names(read(project), kTiers);
}

const json::Object& tier(const BattleProject& project, const std::string& name)
{
   const json::Object* found = named(read(project), kTiers, name);

   if (found == nullptr)
   {
      deny("no tier ", json::repr(name), " (tiers: ", or_none(tier_names(project)), ")");
   }

   return *found;
}

std::optional<std::string> default_tier(const BattleProject& project)
{
   if (std::optional<std::string> stated = text_in(read(project), kDefault))
   {
      return stated;
   }

   for (const json::Object* one : read(project).objects(kTiers))
   {
      if (kind_of(*one) == kScale && one->get(kQ8) == json::Value(kQ8One))
      {
         return text_in(*one, kName);
      }
   }

   return std::nullopt;
}

ChartOptions options(const BattleProject& project)
{
   static const json::Object kNothing;
   const json::Object& chart = read(project);
   const json::Object& messages = chart.child(kMessages) != nullptr ? *chart.child(kMessages) : kNothing;
   return {chart.text_or(kCombine, kDefaultCombine), default_tier(project), chart.contains(kDefault),
           chart.integer(kTypesPerSpecies, 1), chart.integer(kAddedTypes, 0), text_in(messages, kAbove),
           text_in(messages, kBelow)};
}

std::optional<std::string> tier_of(const BattleProject& project, const json::Value& value)
{
   if (value.text() != nullptr)
   {
      return contains(tier_names(project), *value.text()) ? std::optional(*value.text()) : std::nullopt;
   }

   if (value.integer() == nullptr && value.decimal() == nullptr)
   {
      return std::nullopt;
   }

   double factor = value.integer() != nullptr ? static_cast<double>(*value.integer()) : *value.decimal();
   std::vector<const json::Object*> found = kept(read(project).objects(kTiers), [&](const json::Object* one)
   {
      const int64_t* q8 = one->get(kQ8).integer();
      return factor == 0 ? kind_of(*one) == kZero
                         : kind_of(*one) == kScale && q8 != nullptr &&
                              static_cast<double>(*q8) == factor * static_cast<double>(kQ8One);
   });
   return found.size() == 1 ? text_in(*found[0], kName) : std::nullopt;
}

json::Value matchup(const BattleProject& project, const std::string& attacker, const std::string& defender)
{
   const json::Object* row = matchups(project).child(attacker);

   if (row != nullptr && row->contains(defender))
   {
      std::optional<std::string> tier = tier_of(project, row->get(defender));
      return tier ? json::Value(*tier) : row->get(defender);
   }

   std::optional<std::string> usual = default_tier(project);
   return usual ? json::Value(*usual) : json::Value();
}

std::vector<TierRow> tiers(const BattleProject& project)
{
   std::optional<std::string> usual = default_tier(project);
   std::vector<std::optional<std::string>> used = mapped(cells(project), [&](const Cell& cell)
   {
      return tier_of(project, matchups(project).child(cell.attacker)->get(cell.defender));
   });
   std::vector<TierRow> found;

   for (const json::Object* one : read(project).objects(kTiers))
   {
      std::optional<std::string> name = text_in(*one, kName);
      const int64_t* q8 = kind_of(*one) == kScale ? one->get(kQ8).integer() : nullptr;
      const std::string* shade = note(*one, kShade);
      TierRow row = {.index = count_of(found), .name = name, .kind = kind_of(*one), .q8 = {}, .exponent = {},
                     .message = text_in(*one, kMessage), .uses = static_cast<int>(std::ranges::count(used, name)),
                     .is_default = name == usual, .shade = {}};

      if (q8 != nullptr)
      {
         row.q8 = *q8;
         row.exponent = *q8 <= INT_MAX ? compilers::exponent_of(static_cast<int>(*q8)) : std::nullopt;
      }

      if (shade != nullptr)
      {
         row.shade = *shade;
      }

      found.push_back(std::move(row));
   }

   return found;
}

std::vector<std::string> type_names(const BattleProject& project)
{
   return names(project.data_of(kTypes), kTypes);
}

// -- Changes ----------------------------------------------------------------------------------------------------------

void add_tier(const BattleProject& project, const NewTier& wanted)
{
   std::string name = check_name(project, wanted.name, std::nullopt);

   if (static_cast<int>(live(project).array_or_new(kTiers).size()) >= compilers::kMaxTiers)
   {
      deny("at most ", compilers::kMaxTiers, " tiers");
   }

   json::Object one = {{kName, name}};

   if (wanted.decisive)
   {
      if (!contains(decisive_kinds(), *wanted.decisive) || wanted.q8)
      {
         deny("a decisive tier is ", join(decisive_kinds(), " or "), ", without q8");
      }

      one.set(kDecisive, *wanted.decisive);
      put(one, kMessage, check_message(project, wanted.message));
   }
   else if (wanted.message)
   {
      deny(kNoScaleMessage);
   }
   else
   {
      one.set(kQ8, check_q8(wanted.q8.value_or(kQ8One)));
   }

   insert_entry(live(project).array_or_new(kTiers), one, wanted.at);
}

void remove_tier(const BattleProject& project, const std::string& name, const std::optional<std::string>& replacement)
{
   tier(project, name);
   int uses = rename_cells(project, name, std::nullopt);
   bool is_default = read(project).get(kDefault).is(name);

   if (!replacement && (uses > 0 || is_default))
   {
      deny("tier ", json::repr(name), " is used by ", uses, " cell(s)", is_default ? " and the default" : "",
           ": give the tier they take instead");
   }

   if (replacement)
   {
      if (*replacement == name)
      {
         deny("a tier can't replace itself");
      }

      tier(project, *replacement);
      rename_cells(project, name, *replacement);

      if (is_default)
      {
         live(project).set(kDefault, *replacement);
      }
   }

   std::optional<std::string> before = ruleset_problem(project);
   json::Array& list = live(project).array_or_new(kTiers);
   list.remove_at(static_cast<size_t>(place_of_named(list, name)));
   drop_default_cells(project);
   check_ruleset_kept(project, "tier " + json::repr(name), before);
}

int rename_tier(const BattleProject& project, const std::string& old, const std::string& name)
{
   tier(project, old);
   std::string now = check_name(project, name, old);

   if (now == old)
   {
      return 0;
   }

   int count = rename_cells(project, old, now);
   Follower(old, now).follow(&live(project), kDefault, "");
   edit_tier(project, old).set(kName, now);
   return count;
}

void move_tier(const BattleProject& project, const std::string& name, int by)
{
   tier(project, name);
   json::Array& list = live(project).array_or_new(kTiers);
   move_entry(list, place_of_named(list, name), by);
}

void set_shade(const BattleProject& project, const std::string& name, const std::optional<std::string>& shade)
{
   static const std::regex kShadeForm("#[0-9a-fA-F]{6}");
   tier(project, name);

   if (shade && !std::regex_match(*shade, kShadeForm))
   {
      deny("a shade is #rrggbb (got ", json::repr(*shade), ")");
   }

   set_note(edit_tier(project, name), kShade, shade);
}

void set_q8(const BattleProject& project, const std::string& name, int64_t q8)
{
   bool is_scale = kind_of(tier(project, name)) == kScale;
   rename_cells(project, name, name);

   if (!is_scale)
   {
      deny(name, " is decisive: make it a scaling tier first (decisive null)");
   }

   edit_tier(project, name).set(kQ8, check_q8(q8));
}

void set_decisive(const BattleProject& project, const std::string& name, const std::optional<std::string>& kind)
{
   tier(project, name);
   rename_cells(project, name, name);

   if (kind && !contains(decisive_kinds(), *kind))
   {
      deny("decisive is ", join(decisive_kinds(), " or "), ", or null for a scaling tier");
   }

   json::Object& one = edit_tier(project, name);

   if (kind)
   {
      one.remove(kQ8);
      one.set(kDecisive, *kind);
   }
   else
   {
      one.remove(kDecisive);
      one.remove(kMessage);
      one.set(kQ8, json::Value(one.get(kQ8, kQ8One)));
   }
}

void set_tier_message(const BattleProject& project, const std::string& name, const std::optional<std::string>& message)
{
   bool is_scale = kind_of(tier(project, name)) == kScale;
   rename_cells(project, name, name);

   if (is_scale && message)
   {
      deny(kNoScaleMessage);
   }

   std::optional<std::string> key = check_message(project, message);
   put(edit_tier(project, name), kMessage, key);
}

void set_option(const BattleProject& project, const std::string& key, const json::Value& value)
{
   if (key == kAbove || key == kBelow)
   {
      std::optional<std::string> wanted = value.text() != nullptr ? std::optional(*value.text()) : std::nullopt;
      std::optional<std::string> checked = check_message(project, wanted);
      json::Object& chart = live(project);
      json::Object messages = chart.child(kMessages) != nullptr ? *chart.child(kMessages) : json::Object();
      put(messages, key, checked);
      put(chart, kMessages, messages.empty() ? json::Value() : json::Value(std::move(messages)));
      return;
   }

   if (key == kCombine && !value.is_null() &&
       (value.text() == nullptr || !contains(compilers::combine_modes(), *value.text())))
   {
      deny("combine is one of ", join(compilers::combine_modes(), ", "));
   }

   if (key == kDefault && value.text() != nullptr)
   {
      tier(project, *value.text());
   }

   put(live(project), key, value);

   if (key == kTypesPerSpecies || key == kAddedTypes)
   {
      check_counts(project);
   }

   if (key == kDefault)
   {
      drop_default_cells(project);
   }
}

void set_matchup(const BattleProject& project, const std::string& attacker, const std::string& defender,
                 const json::Value& value)
{
   for (const std::string& type : {attacker, defender})
   {
      if (!contains(type_names(project), type))
      {
         deny("no type ", json::repr(type));
      }
   }

   std::optional<std::string> found = tier_of(project, value);

   if (!found)
   {
      deny("a tier (", join(tier_names(project), ", "), ") or the multiplier of exactly one tier, got ",
           json::repr(value));
   }

   bool is_usual = found == default_tier(project);
   json::Object& rows = live(project).child_or_new(kMatchups);
   json::Object& row = rows.child_or_new(attacker);
   put(row, defender, is_usual ? std::nullopt : found);

   if (row.empty())
   {
      rows.remove(attacker);
   }
}

std::string step_tier(const BattleProject& project, const std::string& attacker, const std::string& defender, int by)
{
   std::vector<std::string> all = tier_names(project);

   if (all.empty())
   {
      deny("the chart has no tiers");
   }

   json::Value now = matchup(project, attacker, defender);
   int count = count_of(all);
   int place = now.text() != nullptr ? index_of(all, *now.text()) : -1;
   return place < 0 ? all[0] : at(all, (((place + by) % count) + count) % count);
}

bool follow_type(const BattleProject& project, const std::string& old, const NewName& name)
{
   const json::Object& rows = matchups(project);
   bool is_found = rows.contains(old);

   for (const std::string& attacker : rows.keys())
   {
      const json::Object* row = rows.child(attacker);
      is_found = is_found || (row != nullptr && row->contains(old));
   }

   if (!is_found || !name)
   {
      return is_found;
   }

   // The renamed rows and cells come last, as in the portable version.
   auto rename = [&](json::Object& holder)
   {
      if (holder.contains(old))
      {
         json::Value cell = holder.get(old);
         holder.remove(old);
         holder.set(*name, std::move(cell));
      }
   };
   json::Object& live_rows = *live(project).edit_child(kMatchups);
   rename(live_rows);

   for (const std::string& attacker : live_rows.keys())
   {
      if (json::Object* row = live_rows.edit_child(attacker))
      {
         rename(*row);
      }
   }

   return true;
}

void drop_type(const BattleProject& project, const std::string& name)
{
   if (read(project).child(kMatchups) == nullptr)
   {
      return;
   }

   json::Object& rows = *live(project).edit_child(kMatchups);
   rows.remove(name);

   for (const std::string& attacker : rows.keys())
   {
      if (json::Object* row = rows.edit_child(attacker))
      {
         row->remove(name);

         if (row->empty())
         {
            rows.remove(attacker);
         }
      }
   }
}

} // namespace chart
} // namespace jasper::battle_edits
