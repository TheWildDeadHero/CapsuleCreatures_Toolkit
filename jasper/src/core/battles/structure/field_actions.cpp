/// @file
/// See field_actions.h.
#include "battles/structure/field_actions.h"

#include <algorithm>

#include "battles/battle_kinds.h"
#include "battles/structure/game_names.h"
#include "battles/structure/script_mentions.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/field_compiler.h"
#include "text.h"

namespace jasper::battle_edits::field_actions
{

namespace
{

namespace fields = battles::field_compiler;

constexpr const char* kStatement = "field_action";
constexpr const char* kFlag = "flag";
constexpr const char* kLevel = "level";

struct Target
{
   std::string kind;
   std::string name;
};

Target target_of(const json::Object& one)
{
   const json::Object* target = one.child(kTarget);

   if (target == nullptr || target->size() != 1)
   {
      return {kMenu, ""};
   }

   const auto& [kind, name] = *target->begin();
   return {kind, battles::shown(name)};
}

json::Value target_value(const std::string& kind, const std::optional<std::string>& name)
{
   asked::choice(kind, fields::targets(), kTarget);

   if (kind == kMenu)
   {
      return {};
   }

   if (!name || !is_filled(*name))
   {
      deny("a ", kind, " target needs a name");
   }

   return json::Object{{kind, trimmed(*name)}};
}

std::string check_script(const std::string& script)
{
   if (!is_filled(script))
   {
      deny("a field action needs the script it runs");
   }

   return trimmed(script);
}

bool is_game_word(const std::string& word)
{
   return word.starts_with("flag.") || word.starts_with("var.");
}

/// The moves a species knows at a level.
json::Array known_moves(const json::Object* species, int64_t level)
{
   constexpr size_t kPair = 2;
   const json::Array* learnset = species != nullptr ? species->array("learnset") : nullptr;
   json::Array found;

   for (const json::Value& entry : learnset != nullptr ? *learnset : json::Array())
   {
      const json::Array* pair = entry.array();

      if (pair != nullptr && pair->size() == kPair && (*pair)[0].integer() != nullptr && *(*pair)[0].integer() <= level)
      {
         found.add((*pair)[1]);
      }
   }

   return found;
}

} // namespace

const NamedList& list()
{
   static const NamedList kList = {fields::kActions, "field action", fields::kMaxActions,
                                   [](const BattleProject& project)
   {
      fields::read_actions(project.data_of(fields::kActions).get(fields::kActions), "structure");
   }};
   return kList;
}

std::string default_prompt(const std::string& label)
{
   return message("Use ", label, "?");
}

std::vector<FieldActionRow> rows(const BattleProject& project)
{
   return mapped(list().all(project), [](const json::Object* one)
   {
      const std::string& name = *one->text(kName);
      std::string label = battles::shown(one->get(kLabel, name));
      bool asks = one->get(kAsk, true).is_truthy();
      Target target = target_of(*one);
      return FieldActionRow{name, label, one->text_or(kRequires, ""), target.kind, target.name, asks,
                            one->text_or(kPrompt, default_prompt(label)), battles::shown(one->get(kScript, "")),
                            asks ? fields::kAskScript + name : ""};
   });
}

std::vector<std::string> target_choices(const BattleProject& project, const std::string& kind)
{
   if (kind == kMenu)
   {
      return {};
   }

   std::map<std::string, std::vector<std::string>> world = game_names::of_world(project);
   auto known = world.find(kind);
   std::vector<std::string> found = known != world.end() ? known->second : std::vector<std::string>();

   for (const json::Object* one : list().all(project))
   {
      if (Target target = target_of(*one); target.kind == kind)
      {
         found.push_back(target.name);
      }
   }

   return distinct(found);
}

std::vector<std::string> script_names(const BattleProject& project)
{
   return game_names::of_scripts(project).scripts;
}

std::vector<std::string> requirement_words(const BattleProject& project)
{
   std::vector<std::string> words;

   if (std::shared_ptr<const battles::BattleInfo> battle = project.compile().battle)
   {
      words = kept(battle->growth_rules.scope->inputs.names(), [](const std::string& word)
      {
         return !is_game_word(word);
      });
      std::ranges::sort(words);
      std::vector<std::string> moves = without(mapped(battle->names[battle_kinds::kMoves], fields::move_word), words);
      std::ranges::sort(moves);
      append(words, moves);
      std::vector<std::string> passives = mapped(battle->names[battle_kinds::kPassives], fields::passive_word);
      std::ranges::sort(passives);
      append(words, passives);

      if (!contains(words, fields::kPassive))
      {
         words.push_back(fields::kPassive);
      }
   }

   DeclaredNames names = game_names::of_scripts(project);
   append(words, mapped(names.flags, [](const std::string& name) { return "flag." + name; }));
   append(words, mapped(names.variables, [](const std::string& name) { return "var." + name; }));
   return words;
}

std::optional<std::string> problem_of(const BattleProject& project, const std::string& name, const std::string& text)
{
   json::Object structure = project.structure().data();

   if (json::Object* one = edit_named(structure, fields::kActions, name))
   {
      put(*one, kRequires, is_filled(text) ? json::Value(text) : json::Value());
   }

   if (std::optional<std::string> problem = project.problem_of(project.options_for(std::nullopt, nullptr, &structure)))
   {
      return problem;
   }

   std::optional<DeclaredNames> names = game_names::of_expressions(project);

   if (names)
   {
      for (const battles::GameReference& one : fields::references_of({text}))
      {
         if (!contains(one.kind == kFlag ? names->flags : names->variables, one.name))
         {
            return message("a requirement reads ", one.kind, ".", one.name, ", which the scripts do not declare");
         }
      }
   }

   return std::nullopt;
}

void add(const BattleProject& project, const std::string& name, const std::string& script, const std::string& target,
         const std::optional<std::string>& target_name, std::optional<int> at)
{
   std::string given = list().check_name(project, name);
   list().check_room(project);
   json::Object one = {{kName, given}};
   put(one, kTarget, target_value(target, target_name));
   one.set(kScript, check_script(script));
   list().insert(project, one, at);
}

std::vector<std::string> rename(BattleProject& project, const std::string& old, const std::string& name)
{
   std::string now = list().check_name(project, name, old);
   list().change_entry(project, old, [&](json::Object& one) { one.set(kName, now); });
   return script_mentions::follow(project, {kStatement, {"available"}}, old, now);
}

void set_requires(const BattleProject& project, const std::string& name, const std::string& text)
{
   std::string given = trimmed(text);

   if (std::optional<std::string> problem = problem_of(project, name, given))
   {
      throw DocumentError(*problem);
   }

   list().set(project, name, kRequires, given.empty() ? json::Value() : json::Value(given));
}

void set_target(const BattleProject& project, const std::string& name, const std::string& kind,
                const std::optional<std::string>& target)
{
   list().entry(project, name);
   json::Value value = target_value(kind, target);
   list().change_entry(project, name, [&](json::Object& one)
   {
      one.remove(kTarget);
      put(one, kTarget, value);
   });
}

void set_ask(const BattleProject& project, const std::string& name, bool asks)
{
   list().set(project, name, kAsk, asks, true);
}

void set_prompt(const BattleProject& project, const std::string& name, const std::string& prompt)
{
   std::string given = trimmed(prompt);

   if (static_cast<int>(character_count(given)) > fields::kMaxPrompt)
   {
      deny("a prompt is at most ", fields::kMaxPrompt, " letters");
   }

   list().set(project, name, kPrompt, given.empty() ? json::Value() : json::Value(given));
}

void set_script(const BattleProject& project, const std::string& name, const std::string& script)
{
   list().set(project, name, kScript, check_script(script));
}

std::vector<json::Object> party_records(const BattleProject& project, const std::string& party)
{
   const json::Object& data = project.battle().data();
   const json::Object* given = named(data, battle_kinds::kParties, party);

   if (given == nullptr)
   {
      deny("no party ", json::repr(party));
   }

   return mapped(given->objects("members"), [&](const json::Object* member)
   {
      int64_t level = member->integer(kLevel, 1);
      const json::Value& species = member->get("species");
      const std::string* name = species.text();
      const json::Array* moves = member->array("moves");
      json::Array known = moves != nullptr ? json::Array::of(moves->texts())
         : known_moves(name != nullptr ? named(data, battle_kinds::kSpecies, *name) : nullptr, level);
      return json::Object{{"species", species}, {kLevel, level}, {"moves", known}};
   });
}

} // namespace jasper::battle_edits::field_actions
