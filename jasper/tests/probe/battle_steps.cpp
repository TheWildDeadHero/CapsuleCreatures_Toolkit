/// @file
/// See battle_steps.h.
#include "battle_steps.h"

#include <algorithm>
#include <map>

#include "battles/entry_tools.h"
#include "calls.h"
#include "errors.h"
#include "json/json_text.h"
#include "scripts/script_project.h"
#include "scripts/script_surroundings.h"

namespace jasper::probe
{

namespace
{

/// The data as text, where the order of the keys counts; an empty list of items says nothing.
std::string ordered(json::Object data)
{
   const json::Array* items = data.array("items");

   if (items != nullptr && items->empty())
   {
      data.remove("items");
   }

   return json::format_flat(data);
}

/// Takes a step.
/// @param gives_places  whether to answer with the places a rename changed too
json::Value taken(battle_edits::BattleProject& project, const Step& step, bool gives_places = false)
{
   json::Value result;

   try
   {
      project.edit(step.name(), [&] { result = battle_steps().at(step.name())(project, step); });
      bool is_told = step.name().starts_with("battle.") || (gives_places && result.array() != nullptr);
      return is_told ? result : json::Value();
   }
   catch (const StudioError& error)
   {
      return json::Object{{"refused", error.what()}};
   }
}

/// Renames something of the scripts.
json::Value rename_in_scripts(ScriptProject& scripts, const Step& step, const std::filesystem::path& engine)
{
   try
   {
      ScriptSurroundings surroundings(scripts.manifest(), scripts.path(), engine);
      ScriptCheck check = surroundings.check(scripts.manifest(), scripts.texts());
      return scripts.rename(step.text(0), step.text(1), surroundings.language(), check.outline,
                            [&engine] { return engine; });
   }
   catch (const StudioError& error)
   {
      return json::Object{{"refused", error.what()}};
   }
}

/// The documents with a changed revision, each with the one it has now.
using Revisions = std::map<std::shared_ptr<Document>, int>;

Revisions revisions_of(const Workspace& workspace)
{
   Revisions found;

   for (const std::shared_ptr<Document>& document : workspace.documents())
   {
      found[document] = document->revision();
   }

   return found;
}

} // namespace

Step::Step(const json::Array& given) : given_(given)
{
}

std::string Step::name() const
{
   return *given_[0].text();
}

const json::Value& Step::value(size_t index) const
{
   static const json::Value kNothing;
   return index + 1 < given_.size() ? given_[index + 1] : kNothing;
}

std::string Step::text(size_t index) const
{
   return filled(index);
}

std::optional<std::string> Step::word(size_t index) const
{
   return value(index).text() != nullptr ? std::optional(filled(index)) : std::nullopt;
}

std::string Step::filled(size_t index) const
{
   return value(index).text() != nullptr ? *value(index).text() : std::string();
}

int64_t Step::number(size_t index) const
{
   return *value(index).integer();
}

std::optional<int64_t> Step::some(size_t index) const
{
   return value(index).integer() != nullptr ? std::optional(number(index)) : std::nullopt;
}

int Step::place(size_t index) const
{
   return static_cast<int>(number(index));
}

std::optional<int> Step::at(size_t index) const
{
   return value(index).integer() != nullptr ? std::optional(place(index)) : std::nullopt;
}

bool Step::flag(size_t index) const
{
   return value(index) == json::Value(true);
}

std::optional<bool> Step::choice(size_t index) const
{
   return value(index).is_null() ? std::nullopt : std::optional(flag(index));
}

std::vector<std::string> Step::texts(size_t index) const
{
   return value(index).array()->texts();
}

std::optional<std::vector<std::string>> Step::some_texts(size_t index) const
{
   return value(index).array() != nullptr ? std::optional(texts(index)) : std::nullopt;
}

std::vector<std::string> Step::listed(size_t index) const
{
   return some_texts(index).value_or(std::vector<std::string>());
}

std::optional<std::pair<int64_t, int64_t>> Step::pair(size_t index) const
{
   return battle_edits::pair_of(value(index));
}

std::optional<json::Array> Step::list(size_t index) const
{
   return value(index).array() != nullptr ? std::optional(*value(index).array()) : std::nullopt;
}

const BattleSteps& battle_steps()
{
   static const BattleSteps kSteps = []
   {
      BattleSteps made;
      add_content_steps(made);
      add_rule_steps(made);
      add_place_steps(made);
      add_record_steps(made);
      add_combine_steps(made);
      return made;
   }();
   return kSteps;
}

std::unique_ptr<battle_edits::BattleProject> opened_battle(const json::Object& request)
{
   std::filesystem::path engine = *request.text("engine");
   return std::make_unique<battle_edits::BattleProject>(*request.text("path"), std::make_shared<Workspace>(),
                                                        [engine] { return engine; });
}

json::Value edit_battle(const json::Object& request)
{
   std::unique_ptr<battle_edits::BattleProject> opened = opened_battle(request);
   battle_edits::BattleProject& project = *opened;
   json::Array results;

   for (const json::Value& step : *request.array("steps"))
   {
      results.add(taken(project, Step(*step.array())));
   }

   json::Object effects;

   for (const auto& [name, source] : project.effects())
   {
      effects.set(name, source->data().get("text"));
   }

   return json::Object{{"results", std::move(results)}, {"battle", ordered(project.battle().data())},
                       {"structure", ordered(project.structure().data())},
                       {"ruleset", ordered(project.ruleset().data())}, {"effects", std::move(effects)}};
}

json::Value rename_everywhere(const json::Object& request)
{
   std::filesystem::path engine = *request.text("engine");
   auto workspace = std::make_shared<Workspace>();
   ScriptProject scripts = ScriptProject::open(*request.text("scripts"), workspace);
   battle_edits::BattleProject battle(*request.text("battle"), workspace, [engine] { return engine; });
   json::Array results;
   std::vector<std::shared_ptr<Document>> changed;

   for (const json::Value& given : *request.array("steps"))
   {
      Step step(*given.array());
      Revisions before = revisions_of(*workspace);
      results.add(step.name() == "scripts.rename" ? rename_in_scripts(scripts, step, engine)
                                                  : taken(battle, step, true));

      for (const auto& [document, revision] : revisions_of(*workspace))
      {
         auto known = before.find(document);

         if (known != before.end() ? known->second != revision : document->dirty())
         {
            changed.push_back(document);
            break;
         }
      }
   }

   if (request.get("undo") == json::Value(true))
   {
      // One undo takes a rename back in every file, whichever of them it is asked in.
      std::for_each(changed.rbegin(), changed.rend(), [](const std::shared_ptr<Document>& one) { one->undo(); });
   }

   for (const std::shared_ptr<Document>& document : workspace->unsaved())
   {
      document->save();
   }

   return results;
}

} // namespace jasper::probe
