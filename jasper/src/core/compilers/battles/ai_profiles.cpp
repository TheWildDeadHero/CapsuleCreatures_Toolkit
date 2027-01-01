/// @file
/// See ai_profiles.h.
#include "compilers/battles/ai_profiles.h"

#include <algorithm>

#include "collections.h"
#include "compilers/battles/inventory_compiler.h"
#include "json/json_text.h"

namespace jasper::battles
{

namespace
{

constexpr const char* kHook = "hook";
constexpr const char* kRule = "rule";
constexpr const char* kItem = "item";
constexpr const char* kDefaults = R"([{"name": "default", "rules": [{"rule": "noise"}, {"rule": "status_move"}]}])";

const Keys kProfileKeys = {"name", "default", "rules", "switching", "items"};
const Keys kRuleKeys = {kRule, "max", "weight", "ko_bonus", "score", "whole_pool", "veto_below", "percent", "margin",
                        kItem};

int place_of_kind(const AiProfiles::Kinds& kinds, std::string_view name)
{
   return place_of_first(kinds, [&](const auto& one) { return one.first == name; });
}

int first_item_kind()
{
   return count_of(AiProfiles::rule_kinds()) + count_of(AiProfiles::switch_kinds());
}

/// @param first  the number of the first of these kinds among all
AiRule compile_rule(const json::Value& value, const AiProfiles::Kinds& kinds, int first, const std::string& where)
{
   const json::Object& rule = check_keys(value, kRuleKeys, where);
   const std::string* name = rule.text(kRule);
   int kind = name != nullptr ? place_of_kind(kinds, *name) : -1;

   if (kind < 0)
   {
      refuse(where, ".rule: one of ", names_joined(kinds, [](const auto& one) { return one.first; }));
   }

   if (rule.contains(kItem) && &kinds != &AiProfiles::item_kinds())
   {
      refuse(where, ": only an item-use rule names an ", quote(kItem));
   }

   const std::vector<AiArgument>& arguments = at(kinds, kind).second;
   std::vector<std::string> keys = mapped(arguments, &AiArgument::key);
   std::vector<std::string> wrong = without(rule.keys(), keys);
   std::erase_if(wrong, [](const std::string& key) { return key == kRule || key == kItem; });

   if (!wrong.empty())
   {
      refuse(where, ": a ", *name, " rule takes ", listed(keys, "no numbers"), " (not ",
             quote(*std::ranges::min_element(wrong)), ")");
   }

   auto number = [&](bool is_second)
   {
      auto one = std::ranges::find(arguments, is_second, &AiArgument::is_second);

      if (one == arguments.end())
      {
         return 0;
      }

      return rule.contains(one->key) ? integer(rule.get(one->key), one->lowest, one->highest, where + "." + one->key)
                                     : one->usual.value_or(AiProfiles::kNoVeto);
   };
   int first_number = number(false);
   return {first + kind, first_number, number(true)};
}

AiRule item_rule(const json::Value& value, const std::vector<std::string>& items, const std::string& where)
{
   AiRule rule = compile_rule(value, AiProfiles::item_kinds(), first_item_kind(), where);
   json::Value name = value_in(value, kItem);
   int index = position(items, name);

   if (index < 0)
   {
      refuse(where, ".", kItem, ": an item of the battle (", listed(items), "), got ", quote(name));
   }

   rule.second = index + 1;
   return rule;
}

template <typename Compile>
std::vector<AiRule> rules_of(const json::Object& entry, const std::string& key, const std::string& place,
                             Compile compile)
{
   json::Value value = entry.get(key, json::Array());

   if (value.array() == nullptr || value.array()->size() > AiProfiles::kMaxRules)
   {
      refuse(place, ".", key, ": a list of at most ", AiProfiles::kMaxRules, " rules");
   }

   std::vector<AiRule> rules;

   for (const json::Value& rule : *value.array())
   {
      rules.push_back(compile(rule, message(place, ".", key, "[", rules.size(), "]")));
   }

   return rules;
}

AiProfile profile_of(const std::string& name, const json::Object& entry, const std::vector<std::string>& pipelines,
                     const std::vector<std::string>& items, const std::string& place)
{
   AiProfile profile = {name, {}, {}, {}};
   profile.rules = rules_of(entry, "rules", place, [](const json::Value& rule, const std::string& where)
   {
      return compile_rule(rule, AiProfiles::rule_kinds(), 0, where);
   });
   int runs_pipeline = place_of_kind(AiProfiles::rule_kinds(), "pipeline");

   if (std::ranges::find(profile.rules, runs_pipeline, &AiRule::kind) != profile.rules.end() &&
       !contains(pipelines, AiProfiles::kPipeline))
   {
      refuse(place, ".rules: a pipeline rule runs the ruleset's ", AiProfiles::kPipeline,
             " pipeline; the ruleset has none");
   }

   profile.switching = rules_of(entry, "switching", place, [](const json::Value& rule, const std::string& where)
   {
      return compile_rule(rule, AiProfiles::switch_kinds(), count_of(AiProfiles::rule_kinds()), where);
   });
   profile.items = rules_of(entry, "items", place, [&](const json::Value& rule, const std::string& where)
   {
      return item_rule(rule, items, where);
   });
   return profile;
}

} // namespace

const AiProfiles::Kinds& AiProfiles::rule_kinds()
{
   static const Kinds kKinds = {
      {"noise", {{"max", false, 1, INT16_MAX, 16}}},
      {"damage", {{"weight", false, 0, UINT8_MAX, 4}, {"ko_bonus", true, 0, INT16_MAX, 40}}},
      {"avoid_useless", {}},
      {"status", {{"score", false, INT16_MIN, INT16_MAX, 60}}},
      {"status_move", {{"score", false, INT16_MIN, INT16_MAX, 8}}},
      {"save_resources", {{"whole_pool", false, 0, INT16_MAX, 40}}},
      {"pipeline", {{"veto_below", false, INT16_MIN + 1, INT16_MAX, {}}}},
      {kHook, {}},
   };
   return kKinds;
}

const AiProfiles::Kinds& AiProfiles::switch_kinds()
{
   static const Kinds kKinds = {{"below", {{"score", false, INT16_MIN, INT16_MAX, 0}}}, {kHook, {}}};
   return kKinds;
}

const AiProfiles::Kinds& AiProfiles::item_kinds()
{
   static const Kinds kKinds = {{"below_hp", {{"percent", false, 1, kPercent, 25}}},
                                {kHook, {{"margin", false, INT16_MIN, INT16_MAX, 0}}}};
   return kKinds;
}

std::vector<std::string> AiProfiles::every_kind()
{
   std::vector<std::string> names;

   for (const Kinds* kinds : {&rule_kinds(), &switch_kinds(), &item_kinds()})
   {
      append(names, mapped(*kinds, [](const auto& one) { return one.first; }));
   }

   return names;
}

json::Array AiProfiles::implicit_profiles()
{
   return *json::parse(kDefaults).array();
}

AiProfiles AiProfiles::compile(const json::Value& value, const std::string& where,
                               const std::vector<std::string>& pipelines, const std::vector<std::string>& items)
{
   json::Value entries = value.is_null() ? json::Value(implicit_profiles()) : value;

   if (entries.array() == nullptr || entries.array()->empty() || entries.array()->size() > kMaxProfiles)
   {
      refuse(where, ": ai_profiles must be a list of 1 to ", kMaxProfiles, " profiles");
   }

   AiProfiles found;
   found.given = !value.is_null();
   std::optional<int> usual;

   for (const json::Value& one : *entries.array())
   {
      int index = count_of(found.profiles);
      std::string place = message(where, ": ai_profiles[", index, "]");
      const json::Object& entry = check_keys(one, kProfileKeys, place);
      const std::string* name = entry.text("name");

      if (name == nullptr || name->empty() || contains(found.names(), *name))
      {
         refuse(place, ": needs a name of its own");
      }

      if (flag(entry, "default", false, place))
      {
         if (usual)
         {
            refuse(place, ".default: only one profile is the default (", quote(at(found.profiles, *usual).name),
                   " is)");
         }

         usual = index;
      }

      found.profiles.push_back(profile_of(*name, entry, pipelines, items, place));
   }

   found.usual = usual.value_or(0);
   return found;
}

std::vector<std::string> AiProfiles::names() const
{
   return mapped(profiles, &AiProfile::name);
}

int AiProfiles::of_party(const json::Value& name, const std::string& where) const
{
   if (name.is_null())
   {
      return usual;
   }

   if (name.array() != nullptr)
   {
      refuse(where, ".ai: party AI flags are a profile now: run tools/battle_ai.py BATTLE.json");
   }

   int index = position(names(), name);

   if (index < 0)
   {
      refuse(where, ".ai: unknown AI profile ", quote(name), " (ai_profiles: ", join(names(), ", "), ")");
   }

   return index;
}

void AiProfiles::check_items(const std::vector<std::optional<ItemFields>>& fields,
                             const std::function<bool(int)>& has_score, const std::vector<std::string>& item_names,
                             const std::string& where) const
{
   int asks_logic = first_item_kind() + place_of_kind(item_kinds(), kHook);

   for (const AiProfile& profile : profiles)
   {
      for (size_t i = 0; i < profile.items.size(); i++)
      {
         const AiRule& rule = profile.items[i];
         std::string place = message(where, ": ai_profiles ", quote(profile.name), " items[", i, "]");
         std::string name = quote(at(item_names, rule.second - 1));
         const std::optional<ItemFields>& item = at(fields, rule.second);

         if (!item || !item->in_battle())
         {
            refuse(place, ": ", name, " is not used in battle (its use is battle or both)");
         }

         if (rule.kind == asks_logic && !has_score(rule.second))
         {
            refuse(place, ": a hook rule runs ", name, "'s own ai_score handler; it has none");
         }
      }
   }
}

Lines AiProfiles::write() const
{
   std::vector<std::string> kinds = every_kind();
   Lines rules;
   Lines rows;

   for (const AiProfile& profile : profiles)
   {
      rows.push_back(message("    {", rules.size(), ", ", rules.size() + profile.rules.size(), ", ",
                             profile.rules.size(), ", ", profile.switching.size(), ", ", profile.items.size(),
                             ", 0},   // ", profile.name));

      for (const std::vector<AiRule>* some : {&profile.rules, &profile.switching, &profile.items})
      {
         for (const AiRule& rule : *some)
         {
            rules.push_back(message("    {static_cast<AiRuleKind>(", rule.kind, "), 0, ", rule.first, ", ", rule.second,
                                    "},   // ", profile.name, ": ", at(kinds, rule.kind)));
         }
      }
   }

   Lines lines = {"const AiRuleData kAiRules[] = {"};
   append(lines, rows_or(std::move(rules), "    {AiRuleKind::Noise, 0, 1, 0},"));
   append(lines, Lines{kEndOfTable, "const AiProfileData kAiProfiles[] = {"});
   append(lines, rows);
   append(lines, Lines{kEndOfTable, message("static_assert(", profiles.size(), " <= kMaxAiProfiles);"),
                       message("static_assert(static_cast<int>(AiRuleKind::NUM_KINDS) == ", kinds.size(),
                               ", \"AI rule kinds differ from battlec.ai.RULES / SWITCH_RULES / ITEM_RULES\");")});
   return lines;
}

} // namespace jasper::battles
