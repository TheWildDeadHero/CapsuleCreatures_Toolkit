/// @file
/// See guarded.h.
#include "battles/structure/guarded.h"

#include <string_view>

#include "battles/battle_kinds.h"
#include "battles/blank_battle.h"
#include "battles/entry_tools.h"
#include "collections.h"
#include "compilers/battles/battle_messages.h"
#include "compilers/battle_manifest.h"
#include "compilers/battles/checks.h"
#include "text.h"

namespace jasper::battle_edits
{

namespace
{

constexpr const char* kResources = "resources";
constexpr const char* kTypes = "types";
constexpr const char* kType = "type";
constexpr const char* kCategory = "category";
constexpr const char* kMessages = "messages";
constexpr const char* kPower = "power";
constexpr const char* kAccuracy = "accuracy";

/// A move with what the pipelines read of it.
/// @param is_plain  whether its numbers are usual ones instead of its own
json::Object binding_move(const json::Object& move, const std::vector<std::string>& types,
                          const std::vector<std::string>& bases, bool is_plain)
{
   json::Object made = {{kName, move.get(kName)}};

   if (!types.empty())
   {
      const std::string* type = move.text(kType);
      made.set(kType, type != nullptr && contains(types, *type) ? *type : types[0]);
   }

   if (const std::string* category = move.text(kCategory))
   {
      made.set(kCategory, *category);
   }

   for (const char* key : {kPower, kAccuracy, "crit_stage"})
   {
      if (!move.contains(key))
      {
         continue;
      }

      std::string_view name = key;
      json::Value usual = name == kPower ? battle_kinds::new_entry(battle_kinds::kMoves).get(kPower)
                          : json::Value(name == kAccuracy ? battles::kPercent : 0);
      made.set(key, is_plain ? usual : move.get(key));
   }

   for (const std::string& key : bases)
   {
      made.set(key, is_plain || !move.contains(key) ? json::Value(battle_kinds::kNewResourceBase) : move.get(key));
   }

   return made;
}

/// The least content the pipelines bind to: what is odd in it must not hide what the ruleset misses.
json::Object binding_content(const json::Object& content, const json::Object& structure, bool is_plain)
{
   json::Object made;

   for (const char* key : {"schema", "id", "ruleset", battle_manifest::kStructureKey})
   {
      if (const json::Value* value = content.find(key))
      {
         made.set(key, *value);
      }
   }

   std::vector<std::string> types = names(content, kTypes);
   std::vector<std::string> bases;
   json::Array type_entries;
   json::Array moves;

   for (const std::string& name : types)
   {
      type_entries.add(json::Object{{kName, name}, {"color", 0}});
   }

   for (const json::Object* one : structure.objects(kResources))
   {
      if (const std::string* base = one->text("base"); base != nullptr && one->get("scope").is("move"))
      {
         bases.push_back(*base);
      }
   }

   for (const json::Object* move : content.objects(battle_kinds::kMoves))
   {
      if (has_name(*move))
      {
         moves.add(binding_move(*move, types, bases, is_plain));
      }
   }

   made.set(kTypes, std::move(type_entries));
   made.set(battle_kinds::kMoves, std::move(moves));
   const json::Object* given = content.child(kMessages);

   if (!is_plain && given != nullptr)
   {
      made.set(kMessages, *given);
      return made;
   }

   json::Object messages;

   for (const std::string& key : battles::battle_messages::required_messages())
   {
      messages.set(key, key);
   }

   for (const std::string& key : given != nullptr ? given->keys() : std::vector<std::string>())
   {
      messages.set(key, key);
   }

   made.set(kMessages, std::move(messages));
   return made;
}

/// The structure with only what the pipelines bind to as it is.
json::Object binding_structure(const json::Object& structure)
{
   json::Object made = structure;

   for (const char* key : {"statuses", "weathers", "volatiles", "side_conditions", "field_conditions"})
   {
      if (structure.array(key) == nullptr)
      {
         continue;
      }

      json::Array entries;

      for (const json::Object* one : structure.objects(key))
      {
         if (has_name(*one))
         {
            json::Object entry = battle_kinds::new_entry(key);
            entry.set(kName, one->get(kName));
            entries.add(std::move(entry));
         }
      }

      made.set(key, std::move(entries));
   }

   made.remove("terms");
   made.remove("passive_slots");
   const json::Object& usual = blank_battle::structure();

   for (const char* key : {"formats", "learn", "exp_policy"})
   {
      if (const json::Value* value = usual.find(key))
      {
         made.set(key, *value);
      }
   }

   return made;
}

} // namespace

void guarded(const BattleProject& project, const std::function<void()>& change, const SectionCheck& section)
{
   std::optional<std::string> section_before = problem_of(section);
   std::optional<std::string> before = project.problem_now();
   change();

   if (!section_before)
   {
      if (std::optional<std::string> own = problem_of(section))
      {
         throw DocumentError(*own);
      }
   }

   if (!before)
   {
      if (std::optional<std::string> now = project.problem_now())
      {
         throw DocumentError(*now);
      }
   }
}

std::optional<std::string> problem_of(const SectionCheck& compile)
{
   try
   {
      if (compile)
      {
         compile();
      }

      return std::nullopt;
   }
   catch (const ManifestError& error)
   {
      return error.what();
   }
}

std::optional<std::string> ruleset_problem(const BattleProject& project)
{
   std::optional<std::string> problem = project.problem_now();
   std::string prefix = project.ruleset().path().filename().string() + ":";

   if (!problem || problem->starts_with(prefix))
   {
      return problem;
   }

   // Something else is wrong: ever less of the battle is kept until the ruleset is bound.
   const json::Object& structure = project.structure().data();
   json::Object least = binding_structure(structure);

   for (const auto& [is_plain, tried] : {std::pair(false, &structure), std::pair(true, &structure),
                                         std::pair(true, static_cast<const json::Object*>(&least))})
   {
      json::Object content = binding_content(project.battle().data(), *tried, is_plain);
      std::optional<std::string> found = project.problem_of(project.options_for(std::nullopt, &content, tried));

      if (!found || found->starts_with(prefix))
      {
         return found;
      }
   }

   return std::nullopt;
}

void check_ruleset_kept(const BattleProject& project, const std::string& what, const std::optional<std::string>& before)
{
   std::optional<std::string> after = ruleset_problem(project);

   if (after && after != before)
   {
      deny(what, " is still needed by the ruleset: ", *after);
   }
}

void keep_valid(const std::function<std::optional<std::string>()>& problem, const std::function<void()>& change)
{
   bool had_problem = problem().has_value();
   change();

   if (!had_problem)
   {
      if (std::optional<std::string> now = problem())
      {
         throw DocumentError(*now);
      }
   }
}

} // namespace jasper::battle_edits
