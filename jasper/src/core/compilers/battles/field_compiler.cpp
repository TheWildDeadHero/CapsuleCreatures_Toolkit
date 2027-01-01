/// @file
/// See field_compiler.h.
#include "compilers/battles/field_compiler.h"

#include <algorithm>

#include "collections.h"
#include "compilers/battles/when_rules.h"

namespace jasper::battles
{

namespace
{

constexpr const char* kScript = "script";
constexpr const char* kLabel = "label";
constexpr const char* kMessages = "messages";
constexpr const char* kAllowEggs = "allow_eggs";
constexpr const char* kFlag = "flag";
constexpr const char* kVariable = "var";
constexpr int kMaxReferences = 64;

const Keys kEffectKeys = {"name", kLabel, "unit", "stack", "expiry", "persists"};
const Keys kLeadKeys = {"when", field_compiler::kHookWhen, kAllowEggs};
const Keys kTargetKeys = {"behavior", "object", "tag"};
const Keys kMomentKeys = {"hurt", "survived", "fainted"};
const Keys kActionKeys = {"name", kLabel, "requires", "target", "ask", "prompt", kScript, kAllowEggs};
const Keys kStepKeys = {"name", kLabel, "every", "damage", kMessages, kScript, kAllowEggs};

/// Names whose variables are the step effects' own.
const std::vector<std::string> kReservedSteps = {"member", "outcome"};

bool is_word_character(char c)
{
   return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '_';
}

/// @return whether a value is a text that says something
bool is_condition(const json::Value& value)
{
   return value.text() != nullptr && !trimmed(*value.text()).empty();
}

/// @return whether a value is a text with at least one character
bool is_name(const json::Value& value)
{
   return value.text() != nullptr && !value.text()->empty();
}

std::optional<std::string> optional_text(const json::Value& value, int most, const std::string& problem)
{
   if (value.is_null())
   {
      return std::nullopt;
   }

   if (value.text() == nullptr || value.text()->empty() || static_cast<int>(character_count(*value.text())) > most)
   {
      refuse(problem);
   }

   return *value.text();
}

std::pair<std::string, std::optional<std::string>> target_of(const json::Value& value, const std::string& place)
{
   const std::vector<std::string>& targets = field_compiler::targets();

   if (value.is_null())
   {
      return {targets[0], std::nullopt};
   }

   const json::Object& given = check_keys(value, kTargetKeys, place);

   if (given.size() != 1 || !is_name(given.begin()->second))
   {
      refuse(place, ": one of {", join({targets.begin() + 1, targets.end()}, ", "),
             ": NAME}, or null (a menu action)");
   }

   return {given.begin()->first, *given.begin()->second.text()};
}

/// Lets the actions' conditions ask about moves, passives, flags and variables.
void extend(WhenScope& scope, const BattleNames& names, const std::vector<GameReference>& references,
            const std::string& where)
{
   using field_compiler::kPassive;
   std::vector<std::string> moves = names["moves"];
   std::vector<std::string> passives = names["passives"];

   for (int i = 0; i < count_of(moves); i++)
   {
      scope.inputs.add(field_compiler::move_word(at(moves, i)), {{0, 1}, InputKind::Knows, i});
   }

   if (scope.inputs.contains(kPassive))
   {
      refuse(where, ": a role or input named ", quote(kPassive),
             " hides the field actions' passive input; rename it");
   }

   scope.inputs.set(kPassive, {{0, count_of(passives)}, InputKind::Passive});

   for (int i = 0; i < count_of(passives); i++)
   {
      scope.constants.emplace(field_compiler::passive_word(at(passives, i)), i + 1);
   }

   for (int i = 0; i < count_of(references); i++)
   {
      scope.inputs.set(at(references, i).word(), {at(references, i).range(), InputKind::Game, i});
   }
}

} // namespace

std::string FieldAction::question() const
{
   return prompt.value_or(message("Use ", label, "?"));
}

std::string GameReference::word() const
{
   return message(kind, ".", name);
}

Bounds GameReference::range() const
{
   return kind == kFlag ? kBoolRange : Bounds{0, INT32_MAX};
}

int FieldInfo::first_rule() const
{
   return !actions.empty() ? actions[0].rule : kNone16;
}

Lines FieldInfo::write() const
{
   Lines lines = {
      "",
      "namespace capsule::battle {",
      "",
      message("const FieldRules kFieldRules = {", hex_word(lead_rule), ", ", effects.size(), ", ", actions.size(),
              ", ", hex_word(first_rule()), ", ", steps.size(), ", 0, ", hex_word(hook_lead_rule), ", 0};"),
      message("static_assert(", effects.size(), " <= script::kMaxFieldEffects);"),
      message("static_assert(", actions.size(), " <= script::kMaxFieldActions);"),
   };

   if (!steps.empty())
   {
      lines.push_back(message("static_assert(", steps.size(), " <= script::kMaxStepEffects);"));
   }

   append(lines, Lines{"", "} // namespace capsule::battle", ""});
   return lines;
}

Lines FieldInfo::write_ids() const
{
   Lines lines;
   auto add_rows = [&](const std::string& prefix, const std::string& what, const auto& all)
   {
      for (size_t i = 0; i < all.size(); i++)
      {
         std::string name = all[i].name;
         std::ranges::transform(name, name.begin(), [](char c) { return c >= 'a' && c <= 'z' ? c - 'a' + 'A' : c; });
         lines.push_back(message("inline constexpr uint8_t ", prefix, "_", name, " = ", i, ";   ///< ", what, " ",
                                 all[i].label, "."));
      }

      lines.push_back(message("inline constexpr int NUM_", prefix, "S = ", all.size(), ";"));
   };
   add_rows("FIELD_EFFECT", "Field effect", effects);

   if (!actions.empty())
   {
      add_rows("FIELD_ACTION", "Field action", actions);
   }

   if (!steps.empty())
   {
      add_rows("STEP_EFFECT", "Step effect", steps);
   }

   lines.emplace_back();
   return lines;
}

namespace field_compiler
{

const std::vector<std::string>& units()
{
   static const std::vector<std::string> kUnits = {"steps", "minutes"};
   return kUnits;
}

const std::vector<std::string>& stacks()
{
   static const std::vector<std::string> kStacks = {"refresh", "add", "refuse"};
   return kStacks;
}

const std::vector<std::string>& targets()
{
   static const std::vector<std::string> kTargets = {"none", "behavior", "object", "tag"};
   return kTargets;
}

const std::vector<std::string>& damage_rules()
{
   static const std::vector<std::string> kRules = {"faint", "survive"};
   return kRules;
}

const std::vector<std::string>& step_moments()
{
   static const std::vector<std::string> kMoments = {"hurt", "survived", "fainted"};
   return kMoments;
}

std::string move_word(const std::string& name)
{
   return "knows." + word_of(name);
}

std::string passive_word(const std::string& name)
{
   return "passive." + word_of(name);
}

std::vector<FieldEffect> compile_effects(const json::Value& value, const std::string& where)
{
   std::vector<FieldEffect> found;
   each_named(value, kEffects, kMaxEffects, kEffectKeys, "records", where,
              [&](const json::Object& entry, const std::string& name, const std::string& place)
   {
      FieldEffect made = {};
      made.name = name;
      made.label = label_of(entry, name, place);
      made.unit = one_of(entry.get("unit"), units(), place + ".unit");
      made.stack = one_of(entry.get("stack", stacks()[0]), stacks(), place + ".stack");
      made.expiry = optional_text(entry.get("expiry"), kMaxExpiry,
                                  message(place, ".expiry: a message of 1 to ", kMaxExpiry, " letters"));
      made.persists = flag(entry, "persists", true, place);
      found.push_back(std::move(made));
   });
   return found;
}

std::vector<StepEffect> compile_steps(const json::Value& value, const std::vector<std::string>& messages,
                                      const std::string& where)
{
   std::vector<StepEffect> found;
   each_named(value, kSteps, kMaxSteps, kStepKeys, "records", where,
              [&](const json::Object& entry, const std::string& name, const std::string& place)
   {
      if (contains(kReservedSteps, name))
      {
         refuse(place, ": ", quote(name), " is taken (the implicit variable ", kStepVariable, name,
                " is the step effects' own)");
      }

      StepEffect made = {};
      made.name = name;
      made.label = label_of(entry, name, place);
      const int64_t* every = entry.get("every").integer();

      if (every == nullptr || *every < 1 || *every > kU16Max)
      {
         refuse(place, ".every: the steps between two runs, 1 to ", kU16Max);
      }

      made.every = static_cast<int>(*every);
      made.damage = one_of(entry.get("damage", damage_rules()[0]), damage_rules(), place + ".damage");
      std::string told = message(place, ".", kMessages);
      json::Value given_messages = entry.get(kMessages, json::Object());
      const json::Object& given = check_keys(given_messages, kMomentKeys, told);

      for (const std::string& moment : step_moments())
      {
         const json::Value& one = given.get(moment);

         if (!one.is_null() && position(messages, one) < 0)
         {
            refuse(told, ".", moment, ": ", quote(one), " is not one of the battle's messages");
         }
      }

      const json::Value& script = entry.get(kScript);

      if (!script.is_null() && !is_name(script))
      {
         refuse(place, ".script: the name of a game script (or leave it out)");
      }

      made.script = script.is_null() ? std::nullopt : std::optional(*script.text());
      found.push_back(std::move(made));
   });
   return found;
}

std::vector<FieldAction> read_actions(const json::Value& value, const std::string& where)
{
   std::vector<FieldAction> found;
   each_named(value, kActions, kMaxActions, kActionKeys, "records", where,
              [&](const json::Object& entry, const std::string& name, const std::string& place)
   {
      FieldAction made = {};
      made.name = name;
      made.label = label_of(entry, name, place);
      const json::Value& needed = entry.get("requires");

      if (!needed.is_null() && !is_condition(needed))
      {
         refuse(place, ".requires: an expression over a party member and the game state");
      }

      made.requires_text = needed.is_null() ? std::nullopt : std::optional(*needed.text());
      std::tie(made.target, made.target_name) = target_of(entry.get("target"), place + ".target");
      made.asks = flag(entry, "ask", true, place);
      made.prompt = optional_text(entry.get("prompt"), kMaxPrompt,
                                  message(place, ".prompt: a question of 1 to ", kMaxPrompt, " letters"));

      if (!is_name(entry.get(kScript)))
      {
         refuse(place, ".script: the script it runs");
      }

      made.script = *entry.text(kScript);
      found.push_back(std::move(made));
   });
   return found;
}

std::string label_of(const json::Object& entry, const std::string& name, const std::string& place)
{
   json::Value label = entry.get(kLabel, name);

   if (label.text() == nullptr || label.text()->empty() || character_count(*label.text()) > kMaxLabel)
   {
      refuse(place, ".label: 1 to ", kMaxLabel, " letters");
   }

   return *label.text();
}

int compile_lead(const json::Value& value, GrowthInfo& growth, const std::string& where)
{
   if (value.is_null())
   {
      return kNone16;
   }

   std::string place = message(where, ": ", kLead);
   const json::Object& given = check_keys(value, kLeadKeys, place);
   const json::Value& text = given.get("when");

   if (text.is_null() && (!given.get(kHookWhen).is_null() || given.contains(kAllowEggs)))
   {
      return kNone16;
   }

   if (!is_condition(text))
   {
      refuse(place, ".when: an expression over a party member (the first one it holds for leads)");
   }

   return growth.add(when_rules::compile(text, json::Array{kLeadTrigger}, growth.scope, place, kLead));
}

int compile_hook_lead(const json::Value& value, GrowthInfo& growth, const std::string& where)
{
   json::Value text = value_in(value, kHookWhen);

   if (text.is_null())
   {
      return kNone16;
   }

   std::string place = message(where, ": ", kLead, ".", kHookWhen);

   if (!is_condition(text))
   {
      refuse(place, ": an expression over a party member (the first one it holds for runs the encounter hooks of its "
             "passive and held item)");
   }

   return growth.add(when_rules::compile(text, json::Array{kLeadTrigger}, growth.scope, place, kLead));
}

std::vector<GameReference> references_of(const std::vector<std::string>& texts)
{
   std::vector<GameReference> found;

   for (const std::string& text : texts)
   {
      size_t i = 0;

      while (i < text.size())
      {
         size_t start = i;

         while (i < text.size() && is_word_character(text[i]))
         {
            i++;
         }

         if (i == start)
         {
            i++;
            continue;
         }

         std::string kind = text.substr(start, i - start);
         bool is_after_dot = start > 0 && text[start - 1] == '.';
         bool has_name = i + 1 < text.size() && text[i] == '.' && is_word_character(text[i + 1]) &&
                         !(text[i + 1] >= '0' && text[i + 1] <= '9');

         if (is_after_dot || !has_name || (kind != kFlag && kind != kVariable))
         {
            continue;
         }

         size_t end = i + 1;

         while (end < text.size() && is_word_character(text[end]))
         {
            end++;
         }

         GameReference one = {kind, text.substr(i + 1, end - i - 1)};
         i = end;

         if (std::ranges::find(found, one) == found.end())
         {
            found.push_back(std::move(one));
         }
      }
   }

   return found;
}

std::pair<std::vector<FieldAction>, std::vector<GameReference>> compile_actions(
   const json::Value& value, GrowthInfo& growth, const BattleNames& names, const std::string& where,
   const std::vector<std::string>& texts)
{
   std::vector<FieldAction> actions = read_actions(value, where);
   std::vector<std::string> all =
      mapped(actions, [](const FieldAction& one) { return one.requires_text.value_or(""); });
   append(all, texts);
   std::vector<GameReference> references = references_of(all);

   if (references.size() > kMaxReferences)
   {
      refuse(where, ": ", kActions, " and combine_methods read ", references.size(), " flags and variables (at most ",
             kMaxReferences, ")");
   }

   if (actions.empty())
   {
      return {actions, references};
   }

   extend(*growth.scope, names, references, where);

   for (size_t i = 0; i < actions.size(); i++)
   {
      FieldAction& action = actions[i];
      action.rule = growth.add(when_rules::compile(action.requires_text.value_or("1"), json::Array{kLeadTrigger},
                                                   growth.scope, message(where, ": ", kActions, "[", i, "].requires"),
                                                   message(kActions, ":", action.name)));
   }

   return {actions, references};
}

void each_named(const json::Value& value, const std::string& key, int most, const Keys& keys, const std::string& what,
                const std::string& where,
                const std::function<void(const json::Object&, const std::string&, const std::string&)>& each)
{
   if (value.is_null())
   {
      return;
   }

   if (value.array() == nullptr || static_cast<int>(value.array()->size()) > most)
   {
      refuse(where, ": ", key, " must be a list of at most ", most, " ", what);
   }

   std::vector<std::string> seen;

   for (const json::Value& one : *value.array())
   {
      std::string place = message(where, ": ", key, "[", seen.size(), "]");
      const json::Object& entry = check_keys(one, keys, place);

      if (!is_identifier(entry.get("name")) || contains(seen, *entry.text("name")))
      {
         refuse(place, ": needs a name of its own (a lower-case identifier)");
      }

      const std::string& name = *entry.text("name");
      each(entry, name, place);
      seen.push_back(name);
   }
}

} // namespace field_compiler

} // namespace jasper::battles
