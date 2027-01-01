/// @file
/// See ai_edits.h.
#include "battles/content/ai_edits.h"

#include <algorithm>

#include "battles/battle_entries.h"
#include "battles/battle_kinds.h"
#include "battles/bench/scenario_files.h"
#include "battles/structure/guarded.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "text.h"

namespace jasper::battle_edits::ai_edits
{

namespace
{

using battles::AiArgument;
using battles::AiProfiles;
using battle_kinds::kParties;

constexpr const char* kDefault = "default";
constexpr const char* kRule = "rule";
constexpr const char* kItem = "item";
constexpr const char* kWhere = "battle";
constexpr const char* kPipelines = "pipelines";

const json::Object& implicit_profile()
{
   static const json::Object kProfile = *AiProfiles::implicit_profiles()[0].object();
   return kProfile;
}

/// The profiles, the engine's one when the battle has none.
std::vector<const json::Object*> profiles(const BattleProject& project)
{
   const json::Object& data = project.data_of(kKey);

   if (data.array(kKey) == nullptr)
   {
      return {&implicit_profile()};
   }

   return kept(data.objects(kKey), [](const json::Object* one) { return one->text(kName) != nullptr; });
}

std::vector<const json::Object*> parties(const BattleProject& project)
{
   return project.battle().data().objects(kParties);
}

const json::Object& profile(const BattleProject& project, const std::string& name)
{
   for (const json::Object* one : profiles(project))
   {
      if (one->get(kName).is(name))
      {
         return *one;
      }
   }

   deny("no AI profile ", json::repr(name), " (profiles: ", battles::listed(names(project)), ")");
}

std::string checked_name(const BattleProject& project, const std::string& name,
                         const std::optional<std::string>& current = std::nullopt)
{
   std::string given = trimmed(name);

   if (given.empty())
   {
      deny("an AI profile needs a name");
   }

   if (given != current && contains(names(project), given))
   {
      deny("there is already an AI profile ", json::repr(given));
   }

   return given;
}

void check_item(const BattleProject& project, const std::optional<std::string>& item)
{
   std::vector<std::string> choices = item_choices(project);

   if (!item || !contains(choices, *item))
   {
      deny("an item-use rule names an item used in battle (", battles::listed(choices), "), got ", quoted(item));
   }
}

const std::vector<AiArgument>* arguments_in(const std::string& list, const std::string& rule)
{
   const AiProfiles::Kinds& kinds = kinds_of(list);
   int place = place_of_first(kinds, [&](const auto& one) { return one.first == rule; });
   return place >= 0 ? &at(kinds, place).second : nullptr;
}

const std::vector<AiArgument>& arguments(const std::string& list, const std::string& rule)
{
   const std::vector<AiArgument>* found = arguments_in(list, rule);

   if (found == nullptr)
   {
      deny("no ", word_of(list), " rule ", json::repr(rule), " (rules: ",
           names_joined(kinds_of(list), [](const auto& one) { return one.first; }), ")");
   }

   return *found;
}

/// The profiles, written into the battle when it had only the engine's one.
json::Array& live(const BattleProject& project)
{
   json::Object& data = project.live(kKey);

   if (data.array(kKey) == nullptr)
   {
      json::Array made;
      made.add(implicit_profile());
      data.set(kKey, std::move(made));
   }

   return *data.edit_array(kKey);
}

json::Object& edit_profile(const BattleProject& project, const std::string& name)
{
   json::Array& all = live(project);
   return *edit_object_at(all, place_of_named(all, name));
}

json::Array& edit_rules(const BattleProject& project, const RulePlace& place)
{
   return edit_profile(project, place.profile).array_or_new(place.list);
}

int count_in(const json::Object& entry, const std::string& list)
{
   const json::Array* rules = entry.array(list);
   return rules != nullptr ? count_of(*rules) : 0;
}

/// A rule; throws DocumentError without it.
const json::Object& rule_at(const BattleProject& project, const RulePlace& place)
{
   const json::Object& own = profile(project, place.profile);
   int count = count_in(own, place.list);
   const json::Object* rule = place.index >= 0 && place.index < count
                                 ? (*own.array(place.list))[static_cast<size_t>(place.index)].object() : nullptr;

   if (rule == nullptr)
   {
      deny("AI profile ", json::repr(place.profile), " has no ", word_of(place.list), " rule ", place.index, " (",
           count, " rules)");
   }

   return *rule;
}

void check(const BattleProject& project)
{
   const json::Object* pipelines = project.ruleset().data().child(kPipelines);
   AiProfiles compiled = AiProfiles::compile(manifests::strip(project.data_of(kKey).get(kKey)), kWhere,
                                             pipelines != nullptr ? pipelines->keys() : std::vector<std::string>(),
                                             project.names(battle_kinds::kItems));

   for (const json::Object* party : parties(project))
   {
      compiled.of_party(party->get(kParty), message(kWhere, ": party ", json::repr(party->get(kName))));
   }
}

void change_kept(const BattleProject& project, const std::function<void()>& change)
{
   guarded(project, change, [&] { check(project); });
}

} // namespace

// -- Reading ----------------------------------------------------------------------------------------------------------

const std::vector<std::string>& lists()
{
   static const std::vector<std::string> kLists = {kRules, kSwitching, kItems};
   return kLists;
}

const AiProfiles::Kinds& kinds_of(const std::string& list)
{
   return list == kSwitching ? AiProfiles::switch_kinds()
          : list == kItems ? AiProfiles::item_kinds() : AiProfiles::rule_kinds();
}

std::string word_of(const std::string& list)
{
   return list == kSwitching ? "switching" : list == kItems ? "item-use" : "scoring";
}

bool is_stated(const BattleProject& project)
{
   return project.data_of(kKey).contains(kKey);
}

std::vector<std::string> names(const BattleProject& project)
{
   return mapped(profiles(project), [](const json::Object* one) { return *one->text(kName); });
}

std::optional<std::string> default_name(const BattleProject& project)
{
   std::vector<const json::Object*> all = profiles(project);
   auto usual =
      std::ranges::find_if(all, [](const json::Object* one) { return one->get(kDefault) == json::Value(true); });
   usual = usual == all.end() ? all.begin() : usual;
   return usual != all.end() ? text_in(**usual, kName) : std::nullopt;
}

std::vector<std::string> flag_parties(const BattleProject& project)
{
   std::vector<std::string> found;

   for (const json::Object* one : parties(project))
   {
      if (one->array(kParty) != nullptr)
      {
         found.push_back(one->text_or(kName, ""));
      }
   }

   return found;
}

std::optional<std::string> of_party(const BattleProject& project, const std::string& party)
{
   return text_in(battle_entries::entry(project, kParties, party), kParty);
}

std::vector<std::string> users(const BattleProject& project, const std::string& name)
{
   bool is_default = default_name(project) == name;
   std::vector<std::string> found;

   for (const json::Object* one : parties(project))
   {
      if (one->get(kParty).is(name) || (is_default && !one->contains(kParty)))
      {
         found.push_back("party " + one->text_or(kName, ""));
      }
   }

   return found;
}

std::vector<AiProfileRow> rows(const BattleProject& project)
{
   std::optional<std::string> usual = default_name(project);
   return mapped(profiles(project), [&](const json::Object* one)
   {
      std::string name = *one->text(kName);
      return AiProfileRow{name, name == usual, count_in(*one, kRules), count_in(*one, kSwitching),
                          count_in(*one, kItems), users(project, name)};
   });
}

std::vector<AiRuleRow> rules(const BattleProject& project, const std::string& name, const std::string& list)
{
   static const json::Object kNothing;
   static const std::vector<AiArgument> kNoArguments;
   const json::Array* given = profile(project, name).array(list);
   std::vector<AiRuleRow> found;

   for (size_t i = 0; given != nullptr && i < given->size(); i++)
   {
      const json::Object& one = (*given)[i].object() != nullptr ? *(*given)[i].object() : kNothing;
      const std::vector<AiArgument>* known = arguments_in(list, one.text_or(kRule, ""));
      AiRuleRow row = {static_cast<int>(i), battles::shown(one.get(kRule)), {}, {}, std::nullopt};

      for (const AiArgument& argument : known != nullptr ? *known : kNoArguments)
      {
         const int64_t* stated = one.get(argument.key).integer();
         std::optional<int64_t> usual = argument.usual ? std::optional<int64_t>(*argument.usual) : std::nullopt;
         row.numbers.emplace_back(argument.key, stated != nullptr ? std::optional(*stated) : usual);

         if (one.contains(argument.key))
         {
            row.stated.push_back(argument.key);
         }
      }

      if (list == kItems && !one.get(kItem).is_null())
      {
         row.item = battles::shown(one.get(kItem));
      }

      found.push_back(std::move(row));
   }

   return found;
}

std::vector<std::string> item_choices(const BattleProject& project)
{
   std::vector<std::string> found;

   for (const json::Object* one : project.battle().data().objects(battle_kinds::kItems))
   {
      if (one->get("use").is("battle") || one->get("use").is("both"))
      {
         found.push_back(one->text_or(kName, ""));
      }
   }

   return found;
}

// -- Changes ----------------------------------------------------------------------------------------------------------

void add(const BattleProject& project, const std::string& name, const std::optional<std::string>& like,
         std::optional<int> at)
{
   std::string given = checked_name(project, name);

   if (count_of(names(project)) >= AiProfiles::kMaxProfiles)
   {
      deny("at most ", AiProfiles::kMaxProfiles, " AI profiles");
   }

   json::Object made = like ? profile(project, *like) : implicit_profile();
   made.remove(kDefault);
   put_first(made, kName, given);
   change_kept(project, [&] { insert_entry(live(project), made, at); });
}

void remove(const BattleProject& project, const std::string& name)
{
   std::vector<std::string> named;

   for (const json::Object* one : parties(project))
   {
      if (one->get(kParty).is(name))
      {
         named.push_back("party " + one->text_or(kName, ""));
      }
   }

   if (!named.empty())
   {
      deny("AI profile ", json::repr(name), " is used by ", join(named, ", "));
   }

   if (count_of(names(project)) <= 1)
   {
      deny("a battle keeps at least one AI profile");
   }

   profile(project, name);
   change_kept(project, [&]
   {
      json::Array& all = live(project);
      all.remove_at(static_cast<size_t>(place_of_named(all, name)));
   });
}

std::vector<std::string> rename(const BattleProject& project, const std::string& old, const std::string& name)
{
   std::string now = checked_name(project, name, old);
   profile(project, old);
   change_kept(project, [&]
   {
      edit_profile(project, old).set(kName, now);

      for (json::Object* party : edit_objects(project.battle().edit_data(), kParties))
      {
         if (party->get(kParty).is(old))
         {
            party->set(kParty, now);
         }
      }
   });
   return scenario_files::follow(project, kKey, old, now, "Rename AI profile");
}

void move(const BattleProject& project, const std::string& name, int by)
{
   if (!contains(names(project), name))
   {
      deny("no AI profile ", json::repr(name));
   }

   change_kept(project, [&]
   {
      json::Array& all = live(project);
      move_entry(all, place_of_named(all, name), by);
   });
}

void set_default(const BattleProject& project, const std::string& name)
{
   profile(project, name);
   change_kept(project, [&]
   {
      json::Array& all = live(project);

      for (int i = 0; i < count_of(all); i++)
      {
         if (json::Object* one = edit_object_at(all, i))
         {
            put(*one, kDefault, one->get(kName).is(name) ? json::Value(true) : json::Value());
         }
      }
   });
}

void set_of_party(const BattleProject& project, const std::string& party, const std::optional<std::string>& name)
{
   if (name)
   {
      profile(project, *name);
   }

   battle_entries::entry(project, kParties, party);
   change_kept(project, [&] { put(battle_entries::edit_entry(project, kParties, party), kParty, name); });
}

void add_rule(const BattleProject& project, const std::string& name, const std::string& list,
              const std::string& rule, const std::optional<std::string>& item, std::optional<int> at)
{
   arguments(list, rule);
   json::Object made = {{kRule, rule}};

   if (list == kItems)
   {
      std::vector<std::string> choices = item_choices(project);
      std::optional<std::string> used = item || choices.empty() ? item : std::optional(choices[0]);
      check_item(project, used);
      made.set(kItem, *used);
   }

   if (count_in(profile(project, name), list) >= AiProfiles::kMaxRules)
   {
      deny("at most ", AiProfiles::kMaxRules, " ", word_of(list), " rules per profile");
   }

   change_kept(project, [&] { insert_entry(edit_rules(project, {name, list}), made, at); });
}

void remove_rule(const BattleProject& project, const RulePlace& place)
{
   rule_at(project, place);
   change_kept(project, [&] { edit_rules(project, place).remove_at(static_cast<size_t>(place.index)); });
}

void move_rule(const BattleProject& project, const RulePlace& place, int by)
{
   rule_at(project, place);
   change_kept(project, [&] { move_entry(edit_rules(project, place), place.index, by); });
}

void set_number(const BattleProject& project, const RulePlace& place, const std::string& key,
                std::optional<int64_t> value)
{
   std::string rule = rule_at(project, place).text_or(kRule, "");
   const std::vector<AiArgument>& known = arguments(place.list, rule);
   auto argument = std::ranges::find(known, key, &AiArgument::key);

   if (argument == known.end())
   {
      deny("a ", rule, " rule takes ", battles::listed(mapped(known, &AiArgument::key), "no numbers"), " (not ",
           json::repr(key), ")");
   }

   if (value && (*value < argument->lowest || *value > argument->highest))
   {
      deny(rule, ".", key, ": ", argument->lowest, " to ", argument->highest, " (got ", *value, ")");
   }

   change_kept(project, [&] { put(*edit_object_at(edit_rules(project, place), place.index), key, value); });
}

void set_item(const BattleProject& project, const std::string& name, int index, const std::string& item)
{
   RulePlace place = {name, kItems, index};
   rule_at(project, place);
   check_item(project, item);
   change_kept(project, [&] { edit_object_at(edit_rules(project, place), index)->set(kItem, item); });
}

void follow_item(const BattleProject& project, Follower& follower)
{
   for (json::Object* one : edit_objects(project.live(kKey), kKey))
   {
      json::Array* rules = one->edit_array(kItems);

      for (int i = 0; rules != nullptr && i < count_of(*rules); i++)
      {
         follower.follow(edit_object_at(*rules, i), kItem,
                         message("AI profile ", battles::shown(one->get(kName)), " item rule ", i));
      }
   }
}

} // namespace jasper::battle_edits::ai_edits
