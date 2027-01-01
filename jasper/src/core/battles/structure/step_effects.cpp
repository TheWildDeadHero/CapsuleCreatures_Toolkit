/// @file
/// See step_effects.h.
#include "battles/structure/step_effects.h"

#include <algorithm>

#include "battles/follower.h"
#include "battles/logic/logic_references.h"
#include "battles/logic/logic_source.h"
#include "battles/structure/calls.h"
#include "battles/structure/nurseries.h"
#include "battles/structure/script_mentions.h"
#include "collections.h"
#include "compilers/battles/battle_messages.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/field_compiler.h"
#include "text.h"

namespace jasper::battle_edits::step_effects
{

namespace
{

namespace fields = battles::field_compiler;

constexpr const char* kHook = "steps";
constexpr const char* kScript = "script";
constexpr int64_t kMaxEvery = battles::kU16Max;

std::vector<std::string> declared(const BattleProject& project)
{
   return battles::battle_messages::declared_messages(project.data_of(kMessages).get(kMessages, json::Object()));
}

std::string variable_of(const std::string& name)
{
   return fields::kStepVariable + name;
}

void check_every(int64_t every)
{
   if (every < 1 || every > kMaxEvery)
   {
      deny("every: 1 to ", kMaxEvery, " steps (got ", every, ")");
   }
}

} // namespace

const NamedList& list()
{
   static const NamedList kList = {fields::kSteps, "step effect", fields::kMaxSteps, [](const BattleProject& project)
   {
      fields::compile_steps(project.data_of(fields::kSteps).get(fields::kSteps), declared(project), "structure");
   }};
   return kList;
}

std::vector<StepEffectRow> rows(const BattleProject& project)
{
   return mapped(list().all(project), [&](const json::Object* one)
   {
      const std::string& name = *one->text(kName);
      StepEffectRow row = {.name = name, .label = battles::shown(one->get(kLabel, name)),
                           .every = one->integer(kEvery, 0),
                           .damage = battles::shown(one->get(kDamage, fields::damage_rules()[0])), .messages = {},
                           .script = one->text_or(kScript, ""), .variable = variable_of(name),
                           .users = users(project, name)};

      if (const json::Object* messages = one->child(kMessages))
      {
         for (const auto& [moment, value] : *messages)
         {
            if (value.text() != nullptr)
            {
               row.messages.add(moment, *value.text());
            }
         }
      }

      return row;
   });
}

std::vector<std::string> users(const BattleProject& project, const std::string& name)
{
   return logic_references::per_owner(logic_references::follow(project, {fields::kSteps}, name));
}

std::vector<std::string> message_choices(const BattleProject& project)
{
   return kept(declared(project), [](const std::string& key) { return key != battles::battle_messages::kAbsent; });
}

std::vector<std::string> message_uses(const BattleProject& project, const std::string& key, const NewName& name)
{
   Follower follower(key, name);

   for (json::Object* one : edit_objects(project.live(fields::kSteps), fields::kSteps))
   {
      json::Object* messages = has_name(*one) ? one->edit_child(kMessages) : nullptr;

      for (const std::string& moment : messages != nullptr ? messages->keys() : std::vector<std::string>())
      {
         follower.follow(messages, moment, message(fields::kSteps, " ", *one->text(kName), ": ", kMessages, ".",
                                                   moment));
      }
   }

   return follower.found;
}

void add(const BattleProject& project, const std::string& name, int64_t every, std::optional<int> at)
{
   std::string given = list().check_name(project, name);
   check_every(every);
   list().check_room(project);
   list().insert(project, {{kName, given}, {kEvery, every}}, at);
}

void remove(const BattleProject& project, const std::string& name)
{
   list().entry(project, name);
   std::vector<std::string> found = users(project, name);
   append(found, nurseries::follow_step_effect(project.live(), name, std::nullopt));
   append(found, calls::follow_step_effect(project.live(), name, std::nullopt));

   if (!found.empty())
   {
      deny("step effect ", json::repr(name), " is used by ", join(found, ", "));
   }

   list().remove(project, name);
}

std::vector<std::string> rename(BattleProject& project, const std::string& old, const std::string& name)
{
   std::string now = list().check_name(project, name, old);
   list().entry(project, old);
   std::vector<std::string> places;

   list().change(project, [&]
   {
      list().edit_entry(project, old).set(kName, now);
      std::vector<std::string> followed = nurseries::follow_step_effect(project.live(), old, now);
      append(followed, calls::follow_step_effect(project.live(), old, now));
      places = logic_references::follow(project, {fields::kSteps}, old, now, "Rename step effect");
      append(places, mapped(followed, [](const std::string& place) { return "structure: " + place; }));
   });

   append(places, script_mentions::follow(project, {"", {}}, old, now, {{variable_of(old), variable_of(now)}}));
   return places;
}

void set_every(const BattleProject& project, const std::string& name, int64_t every)
{
   check_every(every);
   list().set(project, name, kEvery, every);
}

void set_damage(const BattleProject& project, const std::string& name, const std::string& damage)
{
   list().set(project, name, kDamage, asked::choice(damage, fields::damage_rules(), kDamage),
              fields::damage_rules()[0]);
}

void set_message(const BattleProject& project, const std::string& name, const std::string& moment,
                 const std::optional<std::string>& message)
{
   asked::choice(moment, fields::step_moments(), "moment");
   set_message(project, list(), name, moment, message, fields::step_moments());
}

void set_message(const BattleProject& project, const NamedList& list, const std::string& name,
                 const std::string& moment, const std::optional<std::string>& message,
                 const std::vector<std::string>& moments)
{
   std::optional<std::string> wanted = message && !message->empty() ? message : std::nullopt;

   if (wanted && !contains(message_choices(project), *wanted))
   {
      deny(json::repr(*wanted), " is not one of the battle's messages");
   }

   list.entry(project, name);
   list.change_entry(project, name, [&](json::Object& one)
   {
      json::Object given = one.child(kMessages) != nullptr ? *one.child(kMessages) : json::Object();
      put(given, moment, wanted);
      json::Object ordered;

      for (const std::string& key : moments)
      {
         if (given.contains(key))
         {
            ordered.set(key, given.get(key));
         }
      }

      put(one, kMessages, given.empty() ? json::Value() : json::Value(std::move(ordered)));
   });
}

void set_script(const BattleProject& project, const std::string& name, const std::optional<std::string>& script)
{
   std::string given = trimmed(script.value_or(""));
   list().set(project, name, kScript, given.empty() ? json::Value() : json::Value(given));
}

std::vector<HandlerUse> handlers(const BattleProject& project)
{
   static const std::vector<std::string> kOrder = {"global", "status", "passive", "item"};
   std::vector<HandlerUse> found = handlers_at(project, {kHook});
   std::ranges::stable_sort(found, std::less(), [](const HandlerUse& use)
   {
      int place = index_of(kOrder, use.kind);
      return place >= 0 ? place : count_of(kOrder);
   });
   return found;
}

std::vector<HandlerUse> handlers_at(const BattleProject& project, const std::vector<std::string>& hooks)
{
   std::vector<HandlerUse> found;

   for (const SharedSource& source : logic_sources::all(project))
   {
      for (const LogicSource::Owner& owner : source->owners)
      {
         for (const json::Object* handler : owner.node->objects("handlers"))
         {
            const std::string* hook = handler->text("on");

            if (hook != nullptr && contains(hooks, *hook))
            {
               found.push_back({owner.span.kind, owner.span.name, source->file, *hook});
            }
         }
      }
   }

   return found;
}

} // namespace jasper::battle_edits::step_effects
