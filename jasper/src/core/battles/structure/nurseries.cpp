/// @file
/// See nurseries.h.
#include "battles/structure/nurseries.h"

#include <algorithm>

#include "battles/follower.h"
#include "battles/structure/combination.h"
#include "battles/structure/field_actions.h"
#include "battles/structure/guarded.h"
#include "battles/structure/named_list.h"
#include "battles/structure/record.h"
#include "battles/structure/script_mentions.h"
#include "battles/structure/species_fields.h"
#include "battles/structure/step_effects.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/combine_compiler.h"
#include "compilers/battles/nursery_compiler.h"
#include "text.h"

namespace jasper::battle_edits::nurseries
{

namespace
{

using battles::CombineCompiler;
using battles::NurseryCompiler;

constexpr const char* kEggs = NurseryCompiler::kEggs;
constexpr const char* kOne = NurseryCompiler::kNursery;
constexpr const char* kSeveral = NurseryCompiler::kNurseries;
constexpr const char* kValue = "value";
constexpr const char* kRole = "role";
constexpr const char* kCounter = "counter";
constexpr const char* kStep = "step_effect";
constexpr const char* kScript = "hatch_script";
constexpr const char* kCycles = "cycles_field";
constexpr const char* kLook = "sprite_field";
constexpr const char* kDefaultName = "nursery";
constexpr const char* kScriptWord = "nursery";
constexpr const char* kInWord = "in";

const std::vector<std::string> kValueKeys = {kGain, kFee};
const std::vector<std::string> kRequired = {kRole, kCounter, kCycles, kStep};

/// The sections a refusal creates when they are missing.
const std::vector<std::string> kCreatedSections = {"rules", "lead"};

/// Systems of one section, with what they are.
const std::vector<std::pair<std::string, std::string>> kSections = {
   {"rules", "battle setup"}, {"recruit", "recruitment"}, {"lead", "encounter lead"},
   {"transformation", "transformation"},
};

/// Systems of a list.
const std::vector<std::pair<std::string, std::string>> kSystemLists = {
   {"field_actions", "field action"}, {"items", "item"}, {"combine_methods", "combination method"},
   {"step_effects", "step effect"},
};

const std::string* noun_in(const std::vector<std::pair<std::string, std::string>>& systems, const std::string& key)
{
   auto found = std::ranges::find(systems, key, &std::pair<std::string, std::string>::first);
   return found != systems.end() ? &found->second : nullptr;
}

bool is_on(const json::Value& value)
{
   return value.flag() != nullptr && *value.flag();
}

std::string name_of(const json::Object& nursery)
{
   return battles::shown(nursery.get(kName, kDefaultName));
}

const json::Object& needed(const BattleProject& project, const std::optional<std::string>& name)
{
   const json::Object* found = find(project, name);

   if (found == nullptr)
   {
      deny("the structure states no nursery", name ? " " + json::repr(*name) : "");
   }

   return *found;
}

/// The nurseries as a list; one without a list becomes its first entry.
json::Array& live_list(const BattleProject& project)
{
   json::Object& data = project.live(kSeveral);

   if (data.array(kSeveral) == nullptr)
   {
      json::Array made;

      if (const json::Object* one = data.child(kOne))
      {
         json::Object named_one = *one;
         put_first(named_one, kName, one->get(kName, kDefaultName));
         made.add(std::move(named_one));
      }

      data.remove(kOne);
      data.set(kSeveral, std::move(made));
   }

   return *data.edit_array(kSeveral);
}

/// A nursery to change, by its place.
json::Object& edit_at(const BattleProject& project, int place)
{
   json::Object& data = project.live(kSeveral);
   return data.array(kSeveral) != nullptr ? *at(edit_objects(data, kSeveral), place) : *data.edit_child(kOne);
}

int place_in(const BattleProject& project, const std::optional<std::string>& name)
{
   return name ? index_of(names(project), *name) : 0;
}

std::string pick(const std::vector<std::string>& names, const std::vector<std::string>& hints,
                 const std::optional<std::string>& taken, const std::string& what)
{
   std::vector<std::string> free = kept(names, [&](const std::string& name) { return name != taken; });

   for (const std::string& hint : hints)
   {
      for (const std::string& name : free)
      {
         if (name.find(hint) != std::string::npos)
         {
            return name;
         }
      }
   }

   if (free.empty())
   {
      deny("eggs and the nursery need ", what);
   }

   return free[0];
}

void check_egg(const BattleProject& project, const std::string& key, const std::optional<std::string>& value)
{
   std::optional<std::vector<std::string>> choices;

   if (key == kRole || key == kCounter)
   {
      choices = role_choices(project);
   }
   else if (key == kCycles || key == kLook)
   {
      choices = species_fields::names(project);
   }
   else if (key == kStep)
   {
      choices = step_effects::list().names(project);
   }
   else if (key == kScript)
   {
      choices = field_actions::script_names(project);
   }

   if (choices && value)
   {
      asked::choice(value, *choices, "eggs " + key, "none");
   }
}

void check_name(const BattleProject& project, const std::string& name, const std::optional<std::string>& current)
{
   if (static_cast<int>(character_count(name)) > NurseryCompiler::kMaxName || !battles::is_identifier(name))
   {
      deny("a nursery's name: 1 to ", NurseryCompiler::kMaxName,
           " lower-case letters, digits and _ (a letter first)");
   }

   if (name != current && contains(names(project), name))
   {
      deny("there is already a nursery ", json::repr(name));
   }
}

void check_value(const BattleProject& project, const std::string& key, const json::Value& value)
{
   auto check_among = [&](const std::vector<std::string>& names, const std::string& none)
   {
      if (value.text() == nullptr || !contains(names, *value.text()))
      {
         deny("nursery ", key, ": one of ", names.empty() ? none : join(names, ", "));
      }
   };

   if (contains(kValueKeys, key))
   {
      if (value.flag() == nullptr && value.text() == nullptr)
      {
         deny("nursery ", key, ": true, false or an expression (got ", json::repr(value), ")");
      }
   }
   else if (key == kSlots || key == kScale)
   {
      if (value.integer() == nullptr || *value.integer() < 1)
      {
         deny("nursery ", key, ": a whole number 1 or more (got ", json::repr(value), ")");
      }
   }
   else if (key == kMethod)
   {
      check_among(method_choices(project), "none of kind nursery");
   }
   else if (key == kCheck)
   {
      check_among(step_effects::list().names(project), "no step effects");
   }
   else
   {
      deny("nursery: one of slots, method, check, odds_scale, gain, fee (got ", json::repr(key), ")");
   }
}

/// The object a refusal's flag is in. @param creates  whether a missing section is made
/// @return null for a missing section that isn't made
json::Object* flag_holder(const BattleProject& project, const std::string& system, const std::string& name,
                          bool creates)
{
   json::Object& data = project.live(system);

   if (const std::string* what = noun_in(kSections, system))
   {
      if (data.child(system) != nullptr || !creates)
      {
         return data.edit_child(system);
      }

      if (!contains(kCreatedSections, system))
      {
         deny("the structure states no ", system, " section (", *what, ")");
      }

      return &data.child_or_new(system);
   }

   const std::string* noun = noun_in(kSystemLists, system);

   if (noun == nullptr)
   {
      auto key_of = [](const std::pair<std::string, std::string>& one) { return one.first; };
      std::vector<std::string> systems = mapped(kSections, key_of);
      append(systems, mapped(kSystemLists, key_of));
      deny("no egg refusal on ", json::repr(system), " (systems: ", join(systems, ", "), ")");
   }

   json::Object* found = edit_named(data, system, name);

   if (found == nullptr)
   {
      deny("no ", *noun, " ", json::repr(name));
   }

   return found;
}

/// A nursery to change, and its place for people.
std::vector<std::pair<std::string, json::Object*>> places(const LiveData& data)
{
   std::vector<std::pair<std::string, json::Object*>> found;

   if (data.array(kSeveral) != nullptr)
   {
      for (json::Object* one : data.objects(kSeveral))
      {
         found.emplace_back(message(kSeveral, " ", battles::shown(one->get(kName))), one);
      }
   }
   else if (json::Object* one = data.child(kOne))
   {
      found.emplace_back(kOne, one);
   }

   return found;
}

void follow_eggs(const LiveData& data, const std::vector<std::string>& keys, Follower& follower)
{
   json::Object* eggs = data.child(kEggs);

   for (const std::string& key : keys)
   {
      follower.follow(eggs, key, message(kEggs, ".", key));
   }
}

void follow_each(const LiveData& data, const std::string& key, Follower& follower)
{
   for (const auto& [place, one] : places(data))
   {
      follower.follow(one, key, message(place, ".", key));
   }
}

std::vector<std::string> followed_eggs(const LiveData& data, const std::vector<std::string>& keys,
                                       const std::string& old, const NewName& name)
{
   Follower follower(old, name);
   follow_eggs(data, keys, follower);
   return follower.found;
}

json::Object made_nursery(const NurseryParts& parts)
{
   return {{kMethod, parts.method}, {kCheck, parts.check}};
}

void check_parts(const BattleProject& project, const NurseryParts& parts)
{
   check_value(project, kMethod, parts.method);
   check_value(project, kCheck, parts.check);
}

} // namespace

const std::vector<std::string>& statements()
{
   static const std::vector<std::string> kWords = {
      "deposit", "withdraw", "count", "levels", "fee", "ready", "odds", "take",
   };
   return kWords;
}

const std::vector<std::string>& egg_keys()
{
   static const std::vector<std::string> kKeys = {kRole, kCounter, kCycles, kStep, kScript, "name", "sprite", kLook};
   return kKeys;
}

// -- Reading ----------------------------------------------------------------------------------------------------------

const json::Object* eggs(const BattleProject& project)
{
   return project.data_of(kEggs).child(kEggs);
}

std::vector<const json::Object*> all(const BattleProject& project)
{
   const json::Object& data = project.data_of(kSeveral);

   if (data.array(kSeveral) != nullptr)
   {
      return data.objects(kSeveral);
   }

   const json::Object* one = data.child(kOne);
   return one != nullptr ? std::vector{one} : std::vector<const json::Object*>();
}

bool is_named(const BattleProject& project)
{
   return project.data_of(kSeveral).array(kSeveral) != nullptr;
}

std::vector<std::string> names(const BattleProject& project)
{
   return mapped(all(project), [](const json::Object* one) { return name_of(*one); });
}

const json::Object* find(const BattleProject& project, const std::optional<std::string>& name)
{
   std::vector<const json::Object*> nurseries = all(project);
   int place = place_in(project, name);
   return place >= 0 && place < count_of(nurseries) ? at(nurseries, place) : nullptr;
}

std::vector<std::string> role_choices(const BattleProject& project)
{
   std::vector<std::string> found;

   for (const RoleRow& row : record::rows(project))
   {
      if (row.is_custom && row.count == 1 && row.is_stored)
      {
         found.push_back(row.name);
      }
   }

   return found;
}

std::vector<std::string> method_choices(const BattleProject& project)
{
   std::vector<const json::Object*> found = kept(combination::list().all(project), [](const json::Object* one)
   {
      return one->get("kind").is(CombineCompiler::kNursery);
   });
   return mapped(found, [](const json::Object* one) { return *one->text(kName); });
}

std::vector<std::pair<std::string, int64_t>> egg_methods(const BattleProject& project)
{
   std::vector<std::pair<std::string, int64_t>> found;

   for (const json::Object* one : combination::list().all(project))
   {
      if (one->get("delivery").is(CombineCompiler::kEgg))
      {
         found.emplace_back(*one->text(kName), one->integer("cycle_steps", CombineCompiler::kDefaultCycleSteps));
      }
   }

   return found;
}

std::optional<OrderedMap<std::string>> egg_row(const BattleProject& project)
{
   const json::Object* now = eggs(project);

   if (now == nullptr)
   {
      return std::nullopt;
   }

   OrderedMap<std::string> row;

   for (const std::string& key : egg_keys())
   {
      std::string value = now->text_or(key, "");
      row.add(key, key == kName && value.empty() ? NurseryCompiler::kDefaultEggName : value);
   }

   return row;
}

std::optional<NurseryRow> row(const BattleProject& project, const std::optional<std::string>& name)
{
   const json::Object* one = find(project, name);

   if (one == nullptr)
   {
      return std::nullopt;
   }

   std::string method = one->text_or(kMethod, "");
   const json::Object* of = named(project.data_of(CombineCompiler::kKey), CombineCompiler::kKey, method);
   int64_t most = of != nullptr ? combination::count_of(*of).second : 0;
   auto has = [&](const char* key) { return is_on(one->get(key)) || one->child(key) != nullptr; };
   auto own = [&](const char* key)
   {
      const json::Object* given = one->child(key);
      return given != nullptr ? battles::shown(given->get(kValue, "")) : "";
   };
   return NurseryRow{name_of(*one), one->integer(kSlots, most), method, one->text_or(kCheck, ""),
                     one->integer(kScale, NurseryCompiler::kDefaultOddsScale), has(kGain), has(kFee), own(kGain),
                     own(kFee)};
}

std::vector<EggRefusal> refusals(const BattleProject& project)
{
   std::vector<EggRefusal> rows;

   for (const auto& [key, what] : kSections)
   {
      const json::Object* given = project.data_of(key).child(key);

      if (given != nullptr || contains(kCreatedSections, key))
      {
         rows.push_back({key, what, "", given != nullptr && is_on(given->get(kAllow))});
      }
   }

   for (const auto& [key, what] : kSystemLists)
   {
      for (const json::Object* one : project.data_of(key).objects(key))
      {
         if (has_name(*one))
         {
            rows.push_back({key, what, *one->text(kName), is_on(one->get(kAllow))});
         }
      }
   }

   return rows;
}

std::string transfer_eggs(const BattleProject& project)
{
   const std::string* rule = project.structure().data().text(NurseryCompiler::kTransferEggs);
   const std::vector<std::string>& rules = NurseryCompiler::transfer_rules();
   return rule != nullptr && contains(rules, *rule) ? *rule : rules[0];
}

EggParts egg_defaults(const BattleProject& project)
{
   std::vector<std::string> roles = role_choices(project);
   std::string role = pick(roles, {"egg"}, std::nullopt,
                           "a custom role of one element for the egg role (Structure > Record)");
   std::string counter = pick(roles, {"hatch", kCounter}, role, "a second custom role for the hatch counter");
   std::string cycles = pick(species_fields::names(project), {"hatch", "cycle"}, std::nullopt,
                             "a species field for the hatch cycles");
   std::string step = pick(step_effects::list().names(project), {"egg", "hatch"}, std::nullopt,
                           "a step effect for the egg cycles (Structure > Step effects)");
   return {role, counter, cycles, step};
}

NurseryParts nursery_defaults(const BattleProject& project)
{
   std::string method = pick(method_choices(project), {}, std::nullopt,
                             "a combination method of kind nursery (Structure > Combination)");
   return {method, pick(step_effects::list().names(project), {kCheck, kDefaultName}, std::nullopt,
                        "a step effect for the nursery's checks")};
}

// -- Changes ----------------------------------------------------------------------------------------------------------

void set_refusal(const BattleProject& project, const std::string& system, const std::string& name, bool is_allowed)
{
   guarded(project, [&]
   {
      if (json::Object* holder = flag_holder(project, system, name, is_allowed))
      {
         put(*holder, kAllow, is_allowed ? json::Value(true) : json::Value());
      }
   });
}

void set_transfer_eggs(const BattleProject& project, const std::string& rule)
{
   const std::vector<std::string>& rules = NurseryCompiler::transfer_rules();

   if (!contains(rules, rule))
   {
      deny("transfer_eggs: one of ", join(rules, ", "));
   }

   guarded(project, [&]
   {
      put(project.structure().edit_data(), NurseryCompiler::kTransferEggs,
          rule == rules[0] ? json::Value() : json::Value(rule));
   });
}

void enable_eggs(const BattleProject& project, const EggParts& parts)
{
   if (eggs(project) != nullptr)
   {
      deny("the structure states eggs already");
   }

   json::Object made = {{kRole, parts.role}, {kCounter, parts.counter}, {kCycles, parts.cycles}, {kStep, parts.step}};

   for (const auto& [key, value] : made)
   {
      check_egg(project, key, *value.text());
   }

   guarded(project, [&] { project.live(kEggs).set(kEggs, made); });
}

void disable_eggs(const BattleProject& project)
{
   if (eggs(project) == nullptr)
   {
      return;
   }

   if (std::vector<std::pair<std::string, int64_t>> methods = egg_methods(project); !methods.empty())
   {
      deny("combination method ", json::repr(methods[0].first), " delivers eggs: change its delivery first");
   }

   guarded(project, [&] { project.live(kEggs).remove(kEggs); });
}

void set_egg(const BattleProject& project, const std::string& key, const std::optional<std::string>& value)
{
   if (eggs(project) == nullptr)
   {
      deny("the structure states no eggs");
   }

   if (!contains(egg_keys(), key))
   {
      deny("eggs: one of ", join(egg_keys(), ", "), " (got ", json::repr(key), ")");
   }

   std::optional<std::string> given = value && is_filled(*value) ? std::optional(trimmed(*value)) : std::nullopt;

   if (!given && contains(kRequired, key))
   {
      deny("eggs ", key, ": the engine needs it");
   }

   if (key == kName && given && static_cast<int>(character_count(*given)) > NurseryCompiler::kMaxEggName)
   {
      deny("an egg's name is at most ", NurseryCompiler::kMaxEggName, " letters");
   }

   check_egg(project, key, given);
   guarded(project, [&]
   {
      bool is_usual = key == kName && given == NurseryCompiler::kDefaultEggName;
      put(*project.live(kEggs).edit_child(kEggs), key, is_usual ? std::nullopt : given);
   });
}

void enable(const BattleProject& project, const NurseryParts& parts)
{
   if (find(project) != nullptr)
   {
      deny("the structure states a nursery already");
   }

   check_parts(project, parts);
   guarded(project, [&] { project.live(kOne).set(kOne, made_nursery(parts)); });
}

void disable(const BattleProject& project)
{
   if (!all(project).empty())
   {
      guarded(project, [&]
      {
         project.live(kOne).remove(kOne);
         project.live(kSeveral).remove(kSeveral);
      });
   }
}

std::string new_name(const BattleProject& project)
{
   std::vector<std::string> taken = names(project);
   size_t number = taken.size() + 1;

   while (contains(taken, message(kDefaultName, "_", number)))
   {
      number++;
   }

   return message(kDefaultName, "_", number);
}

void add(const BattleProject& project, const std::string& name, const NurseryParts& parts)
{
   check_name(project, name, std::nullopt);
   int most = INT32_MAX;

   for (const std::string& platform : battles::PlatformLimits::platforms())
   {
      most = std::min(most, battles::PlatformLimits::of(platform).max_nurseries);
   }

   if (count_of(all(project)) >= most)
   {
      deny("at most ", most, " nurseries");
   }

   check_parts(project, parts);
   guarded(project, [&]
   {
      json::Object made = made_nursery(parts);
      put_first(made, kName, name);
      live_list(project).add(std::move(made));
   });
}

void remove(const BattleProject& project, const std::string& name)
{
   needed(project, name);

   if (std::vector<std::string> found = script_users(project, name); !found.empty())
   {
      deny("nursery ", json::repr(name), " is used by ", join(found, ", "));
   }

   if (all(project).size() == 1)
   {
      disable(project);
      return;
   }

   guarded(project, [&]
   {
      json::Array& list = live_list(project);
      list.remove_at(static_cast<size_t>(place_of_named(list, name)));
   });
}

std::vector<std::string> rename(BattleProject& project, const std::string& old, const std::string& name)
{
   needed(project, old);
   check_name(project, name, old);
   int place = index_of(names(project), old);
   guarded(project, [&] { edit_object_at(live_list(project), place)->set(kName, name); });
   return script_mentions::follow(project, {kScriptWord, statements(), kInWord}, old, name);
}

void move(const BattleProject& project, const std::string& name, int by)
{
   needed(project, name);
   int from = index_of(names(project), name);
   int to = from + by;

   if (to >= 0 && to < count_of(all(project)))
   {
      guarded(project, [&] { move_entry(live_list(project), from, by); });
   }
}

void set(const BattleProject& project, const std::string& key, const json::Value& value,
         const std::optional<std::string>& name)
{
   needed(project, name);
   check_value(project, key, value);
   bool is_expression = contains(kValueKeys, key);
   json::Value written = value;

   if (is_expression && value.text() != nullptr)
   {
      written = is_filled(*value.text()) ? json::Value(json::Object{{kValue, trimmed(*value.text())}})
                                         : json::Value(true);
   }

   bool is_usual = is_expression ? written == json::Value(false)
                                 : key == kScale && written == json::Value(NurseryCompiler::kDefaultOddsScale);
   int place = place_in(project, name);
   guarded(project, [&] { put(edit_at(project, place), key, is_usual ? json::Value() : written); });
}

std::vector<std::string> script_users(const BattleProject& project, const std::string& name)
{
   return script_mentions::find(project, std::regex(message("\\b", kScriptWord, "\\s+(", join(statements(), "|"),
                                                            ")\\b[^;]*\\s", kInWord, "\\s+",
                                                            script_mentions::pattern_of(name), "\\b")));
}

// -- Names of other data ----------------------------------------------------------------------------------------------

std::vector<WordHolder> expressions(const LiveData& data)
{
   std::vector<WordHolder> found;

   for (const auto& [place, one] : places(data))
   {
      for (const std::string& key : kValueKeys)
      {
         json::Object* given = one->edit_child(key);

         if (given != nullptr && given->text(kValue) != nullptr)
         {
            found.push_back({given, kValue, message(place, ".", key), {NurseryCompiler::kStay}});
         }
      }
   }

   return found;
}

std::vector<std::string> follow_role(const LiveData& data, const std::string& old, const NewName& name)
{
   return followed_eggs(data, {kRole, kCounter}, old, name);
}

std::vector<std::string> follow_species_field(const LiveData& data, const std::string& old, const NewName& name)
{
   return followed_eggs(data, {kCycles, kLook}, old, name);
}

std::vector<std::string> follow_step_effect(const LiveData& data, const std::string& old, const NewName& name)
{
   Follower follower(old, name);
   follow_eggs(data, {kStep}, follower);
   follow_each(data, kCheck, follower);
   return follower.found;
}

std::vector<std::string> follow_method(const LiveData& data, const std::string& old, const NewName& name)
{
   Follower follower(old, name);
   follow_each(data, kMethod, follower);
   return follower.found;
}

std::vector<std::string> follow_script(const LiveData& data, const std::string& old, const NewName& name)
{
   return followed_eggs(data, {kScript}, old, name);
}

} // namespace jasper::battle_edits::nurseries
