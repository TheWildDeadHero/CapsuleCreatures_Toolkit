/// @file
/// See delayed_hit_edits.h.
#include "battles/structure/delayed_hit_edits.h"

#include <climits>

#include "battles/logic/logic_names.h"
#include "battles/logic/logic_references.h"
#include "collections.h"
#include "compilers/battles/battle_messages.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/delayed_hits.h"
#include "text.h"

namespace jasper::battle_edits::delayed_hit_edits
{

namespace
{

namespace compiler = battles::delayed_hits;

constexpr const char* kKey = "delayed_hits";
constexpr const char* kAtUse = "at_use";
constexpr const char* kTyped = "typed";
constexpr const char* kCrit = "crit";
constexpr const char* kAccuracy = "accuracy";
constexpr const char* kMiss = "miss_message";
constexpr const char* kMessages = "messages";

} // namespace

const NamedList& list()
{
   static const NamedList kList = {kKey, "delayed hit", INT_MAX, [](const BattleProject& project)
   {
      compiler::compile(manifests::strip(project.structure().data().get(kKey)), "structure",
                        battles::battle_messages::declared_messages(project.battle().data().get(kMessages)));
   }};
   return kList;
}

std::vector<DelayedHitRow> rows(const BattleProject& project)
{
   return mapped(list().all(project), [&](const json::Object* one)
   {
      const json::Value no = false;
      std::string name = one->text_or(kName, "");
      const int64_t* accuracy = one->get(kAccuracy).integer();
      return DelayedHitRow{name, one->contains(kAtUse) ? one->texts(kAtUse) : compiler::at_use(),
                           !(one->get(kTyped) == no), !(one->get(kCrit) == no), accuracy != nullptr ? *accuracy : 0,
                           text_in(*one, kMiss).value_or(compiler::kDefaultMissMessage), users(project, name)};
   });
}

std::vector<std::string> users(const BattleProject& project, const std::string& name)
{
   return logic_references::per_owner(logic_references::users(project, kKey, name));
}

std::vector<std::string> message_choices(const BattleProject& project)
{
   return logic_names::lists(project).at(kMessages);
}

void add(const BattleProject& project, const std::string& name, std::optional<int> at)
{
   list().insert(project, json::Object{{kName, list().check_name(project, name)}}, at);
}

void remove(const BattleProject& project, const std::string& name)
{
   list().entry(project, name);
   std::vector<std::string> found = users(project, name);

   if (!found.empty())
   {
      deny("delayed hit ", json::repr(name), " is used by ", join(found, ", "));
   }

   list().remove(project, name);
}

std::vector<std::string> rename(const BattleProject& project, const std::string& old, const std::string& name)
{
   std::string now = list().check_name(project, name, old);
   list().entry(project, old);
   std::vector<std::string> found;
   list().change(project, [&]
   {
      list().edit_entry(project, old).set(kName, now);
      found = logic_references::follow(project, {kKey}, old, now, "Rename delayed hit");
   });
   return found;
}

void set_at_use(const BattleProject& project, const std::string& name, const std::vector<std::string>& values)
{
   const std::vector<std::string>& known = compiler::at_use();
   std::vector<std::string> unknown = without(values, known);

   if (!unknown.empty())
   {
      deny("at_use: ", join(known, ", "), " (not ", join(unknown, ", "), ")");
   }

   std::vector<std::string> ordered = kept(known, [&](const std::string& one) { return contains(values, one); });
   list().set(project, name, kAtUse,
              ordered.size() == known.size() ? json::Value() : json::Value(json::Array::of(ordered)));
}

void set_flag(const BattleProject& project, const std::string& name, const std::string& flag, bool value)
{
   if (!contains(compiler::hit_flags(), flag))
   {
      deny("a delayed hit's flags are ", join(compiler::hit_flags(), ", "), " (not ", json::repr(flag), ")");
   }

   list().set(project, name, flag, value ? json::Value() : json::Value(false));
}

void set_accuracy(const BattleProject& project, const std::string& name, int64_t accuracy)
{
   if (accuracy < 0 || accuracy > battles::kPercent)
   {
      deny("a landing accuracy is 0 to ", battles::kPercent, " (got ", accuracy, ")");
   }

   list().set(project, name, kAccuracy, accuracy, 0);
}

void set_miss_message(const BattleProject& project, const std::string& name, const std::string& key)
{
   std::vector<std::string> choices = message_choices(project);

   if (!choices.empty() && !contains(choices, key))
   {
      deny("miss_message: one of the battle's messages (not ", json::repr(key), ")");
   }

   list().set(project, name, kMiss, key, compiler::kDefaultMissMessage);
}

} // namespace jasper::battle_edits::delayed_hit_edits
