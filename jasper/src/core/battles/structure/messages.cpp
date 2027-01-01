/// @file
/// See messages.h.
#include "battles/structure/messages.h"

#include <algorithm>

#include "battles/blank_battle.h"
#include "battles/follower.h"
#include "battles/logic/logic_references.h"
#include "battles/structure/chart.h"
#include "battles/structure/combination.h"
#include "battles/structure/conditions.h"
#include "battles/structure/guarded.h"
#include "battles/structure/recruit.h"
#include "battles/structure/step_effects.h"
#include "collections.h"
#include "compilers/battles/battle_messages.h"
#include "compilers/rulesets/ruleset_compiler.h"
#include "text.h"

namespace jasper::battle_edits::messages
{

namespace
{

namespace engine = battles::battle_messages;

const json::Object& given(const BattleProject& project)
{
   static const json::Object kNothing;
   const json::Object* found = project.data_of(kKey).child(kKey);
   return found != nullptr ? *found : kNothing;
}

json::Object& live(const BattleProject& project)
{
   return project.live(kKey).child_or_new(kKey);
}

bool is_engine(const std::string& key)
{
   return contains(engine::messages(), key);
}

/// The places outside the logic that name a message; they follow a new name.
std::vector<std::string> in_structure(const BattleProject& project, const std::string& key, const NewName& name)
{
   Follower follower(key, name);

   if (json::Object* own = project.live(chart::kKey).edit_child(chart::kKey))
   {
      json::Object* options = own->edit_child(chart::kMessages);

      for (const std::string& option : options != nullptr ? options->keys() : std::vector<std::string>())
      {
         follower.follow(options, option, message("chart: ", kKey, ".", option));
      }

      for (json::Object* tier : edit_objects(*own, chart::kTiers))
      {
         follower.follow(tier, conditions::kMessage, "chart: tier " + json::repr(tier->get(kName)));
      }
   }

   for (const auto& [list, kind] : conditions::lists())
   {
      for (json::Object* one : edit_objects(project.live(list), list))
      {
         json::Object* texts = one->edit_child(conditions::kTexts);

         for (const std::string& slot : texts != nullptr ? texts->keys() : std::vector<std::string>())
         {
            follower.follow(texts->edit_child(slot), conditions::kMessage,
                            message(kind, " ", json::repr(one->get(kName)), ": text ", slot));
         }
      }
   }

   append(follower.found, recruit::message_uses(project, key, name));
   append(follower.found, step_effects::message_uses(project, key, name));
   append(follower.found, combination::message_uses(project, key, name));
   return follower.found;
}

void check_text(const BattleProject& project, const std::string& key, const std::string& text)
{
   if (std::optional<std::string> problem = text_problem(project, key, text))
   {
      throw DocumentError(*problem);
   }
}

void check_key(const BattleProject& project, const std::string& key, const std::optional<std::string>& current)
{
   if (!ruleset_compiler::is_rule_name(key))
   {
      deny("a message of the battle's own needs a lower-case identifier for its key, got ", json::repr(key));
   }

   if (key == engine::kRetiredMessage)
   {
      deny(engine::kRetiredMessageWhy);
   }

   if (is_engine(key))
   {
      deny(json::repr(key), " is an engine message (add an optional one with its own key)");
   }

   if (key != current && given(project).contains(key))
   {
      deny("there is already a message ", json::repr(key));
   }
}

} // namespace

// -- Reading ----------------------------------------------------------------------------------------------------------

int most()
{
   return engine::kMaxMessages - count_of(engine::messages());
}

std::vector<std::string> given_keys(const BattleProject& project)
{
   return given(project).keys();
}

std::string kind_of(const std::string& key)
{
   return contains(engine::required_messages(), key) ? kRequired
          : contains(engine::optional_messages(), key) ? kOptional : kGame;
}

std::vector<std::string> arguments_of(const BattleProject& project, const std::string& key)
{
   std::vector<std::string> found = engine::arguments(key, combination::message_arguments(project));
   std::ranges::sort(found);
   return found;
}

std::vector<MessageRow> rows(const BattleProject& project)
{
   const json::Object& now = given(project);
   std::vector<std::string> declared = engine::declared_messages(now);
   std::vector<std::string> keys = engine::messages();
   append(keys, engine::game_messages(now));
   std::vector<MessageRow> found;

   for (int i = 0; i < count_of(keys); i++)
   {
      const std::string& key = at(keys, i);
      found.push_back({key, kind_of(key), at(declared, i) == engine::kAbsent ? std::nullopt : std::optional(i),
                       now.contains(key), text_in(now, key), arguments_of(project, key)});
   }

   return found;
}

std::vector<std::string> absent(const BattleProject& project)
{
   return without(engine::optional_messages(), given_keys(project));
}

std::optional<std::string> text_problem(const BattleProject& project, const std::string& key, const std::string& text)
{
   return problem_of([&]
   {
      project.texts().term_text(text, message(kKey, ".", key), arguments_of(project, key));
   });
}

std::vector<std::string> users(const BattleProject& project, const std::string& key)
{
   std::vector<std::string> found = logic_references::users(project, kKey, key);
   append(found, in_structure(project, key, std::nullopt));
   return found;
}

// -- Changes ----------------------------------------------------------------------------------------------------------

void set_text(const BattleProject& project, const std::string& key, const std::string& text)
{
   if (!is_engine(key) && !given(project).contains(key))
   {
      deny("no message ", json::repr(key), " (add a message of the battle's own first)");
   }

   check_text(project, key, text);
   live(project).set(key, text);
}

std::string add(const BattleProject& project, const std::string& key, const std::optional<std::string>& text)
{
   std::string wanted = trimmed(key);

   if (is_engine(wanted))
   {
      if (kind_of(wanted) == kRequired || given(project).contains(wanted))
      {
         deny("the data already has the message ", json::repr(wanted));
      }
   }
   else
   {
      check_key(project, wanted, std::nullopt);

      if (count_of(engine::game_messages(given(project))) >= most())
      {
         deny("a battle declares at most ", most(), " messages of its own (message ids up to ",
              engine::kMaxMessages - 1, ")");
      }
   }

   json::Object blank = blank_battle::battle();
   const json::Object* usual = blank.child(kKey);
   std::string said = text ? *text : usual != nullptr ? text_in(*usual, wanted).value_or("") : "";
   check_text(project, wanted, said);
   live(project).set(wanted, said);
   return wanted;
}

void remove(const BattleProject& project, const std::string& key)
{
   if (!given(project).contains(key))
   {
      deny("no message ", json::repr(key));
   }

   if (kind_of(key) == kRequired)
   {
      deny(json::repr(key), " is a message the engine always says (it cannot be removed)");
   }

   std::vector<std::string> found = users(project, key);

   if (!found.empty())
   {
      deny("the message ", json::repr(key), " is still used by: ", join(found, ", "));
   }

   live(project).remove(key);
}

std::vector<std::string> rename(const BattleProject& project, const std::string& old, const std::string& name)
{
   std::string now = trimmed(name);

   if (!given(project).contains(old) || kind_of(old) != kGame)
   {
      deny(json::repr(old), " is not a message of the battle's own (engine messages keep their keys)");
   }

   if (now == old)
   {
      return {};
   }

   check_key(project, now, old);
   std::vector<std::string> places = logic_references::follow(project, {kKey}, old, now, "Rename message");
   append(places, in_structure(project, old, now));
   rename_key(live(project), old, now);
   return places;
}

} // namespace jasper::battle_edits::messages
