/// @file
/// See pipelines.h.
#include "battles/pipelines.h"

#include <algorithm>
#include <map>

#include "battles/entry_tools.h"
#include "battles/logic/logic_owners.h"
#include "battles/logic/logic_references.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/checks.h"
#include "compilers/manifests.h"
#include "compilers/rulesets/pipeline_contracts.h"
#include "compilers/rulesets/ruleset_binder.h"
#include "compilers/rulesets/ruleset_compiler.h"
#include "compilers/rulesets/ruleset_limits.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::battle_edits::pipelines
{

namespace
{

constexpr const char* kAdvice = R"(a step is {"let", "expr", "range"}, {"point", "on"} or {"roll", "span"})";

/// The keys a kind of step has.
const std::vector<std::string>& keys_of(const std::string& kind)
{
   static const std::map<std::string, std::vector<std::string>> kKeys = {
      {kLet, {kLet, kExpression, kRange}}, {kPoint, {kPoint, kOn}}, {kRoll, {kRoll, kSpan}},
   };
   return kKeys.at(kind);
}

void check(const std::string& name)
{
   if (pipeline_contracts::find(name) == nullptr)
   {
      deny("unknown pipeline ", json::repr(name), " (pipelines: ", join(names(), ", "), ")");
   }
}

/// A pipeline's steps, for changing them; the engine's own are written into the ruleset first.
json::Array& live_steps(Document& ruleset, const std::string& name)
{
   json::Array given = shown_steps(ruleset, name);
   json::Object& all = ruleset.edit_data().child_or_new(kKey);

   if (all.array(name) == nullptr)
   {
      all.set(name, std::move(given));
   }

   return *all.edit_array(name);
}

json::Object& live_step(Document& ruleset, const std::string& pipeline, int index)
{
   json::Array& list = live_steps(ruleset, pipeline);

   if (index < 0 || index >= count_of(list))
   {
      if (list.empty())
      {
         deny("pipeline ", pipeline, " is empty");
      }

      deny("pipeline ", pipeline, " has no step ", index, " (steps 0 to ", count_of(list) - 1, ")");
   }

   json::Object* step = edit_object_at(list, index);

   if (step == nullptr)
   {
      deny(kAdvice);
   }

   return *step;
}

/// A point, for changing it.
json::Object& live_point(Document& ruleset, const std::string& name)
{
   point(ruleset, name);   // Refuses an unknown one.
   return *ruleset.edit_data().edit_child(kPoints)->edit_child(name);
}

/// A point's sources, which must hold one.
json::Array& sources_with(Document& ruleset, const std::string& name, const std::string& source)
{
   const json::Array* list = point(ruleset, name).array(kSources);

   if (list == nullptr || !list->contains(source))
   {
      deny("point ", name, " has no source ", json::repr(source));
   }

   return *live_point(ruleset, name).edit_array(kSources);
}

const std::string& checked_holder(const std::string& holder)
{
   if (!contains(pipeline_contracts::holders(), holder))
   {
      deny("holder: one of ", join(pipeline_contracts::holders(), ", "));
   }

   return holder;
}

json::Array checked_sources(const std::vector<std::string>& sources)
{
   std::vector<std::string> known = point_sources();

   if (!without(sources, known).empty())
   {
      deny("sources are a list of ", join(known, ", "));
   }

   if (distinct(sources).size() != sources.size())
   {
      deny("a source is listed twice");
   }

   return json::Array::of(sources);
}

json::Value checked_range(const json::Value& range)
{
   const json::Array* ends = range.array();
   bool is_right = ends != nullptr && ends->size() == battles::kPair &&
                   std::ranges::all_of(*ends, [](const json::Value& end)
   {
      return end.integer() != nullptr || end.text() != nullptr;
   });

   if (!is_right)
   {
      deny("a range is [lo, hi] (integers or constant names)");
   }

   return range;
}

} // namespace

const std::vector<std::string>& step_kinds()
{
   static const std::vector<std::string> kKinds = {kLet, kPoint, kRoll};
   return kKinds;
}

std::vector<std::string> point_sources()
{
   std::vector<std::string> sources = pipeline_contracts::point_sources();
   append(sources, pipeline_contracts::holder_sources());
   return sources;
}

std::vector<std::string> names()
{
   return mapped(pipeline_contracts::pipelines(), [](const PipelineContract& one) { return one.name; });
}

bool is_engine_default(const Document& ruleset, const std::string& name)
{
   const json::Object* given = ruleset.data().child(kKey);
   return pipeline_contracts::optional_pipelines().contains(name) && (given == nullptr || !given->contains(name));
}

std::string default_note(const std::string& name)
{
   std::string note = name == "effect_odds" ? "plain odds" : name == "ai_score" ? "adds nothing" : "the engine's steps";
   return "engine default (" + note + ")";
}

json::Array shown_steps(const Document& ruleset, const std::string& name)
{
   check(name);
   const json::Object* given = ruleset.data().child(kKey);
   const json::Array* steps = given != nullptr ? given->array(name) : nullptr;
   steps = steps != nullptr ? steps : pipeline_contracts::optional_pipelines().array(name);
   return steps != nullptr ? *steps : json::Array();
}

void reset(Document& ruleset, const std::string& name)
{
   check(name);

   if (!pipeline_contracts::optional_pipelines().contains(name))
   {
      deny(name, " has no engine default: every ruleset lists it");
   }

   if (json::Object* given = ruleset.edit_data().edit_child(kKey))
   {
      given->remove(name);
   }
}

std::string kind_of(const json::Object& step)
{
   std::vector<std::string> kinds = kept(step_kinds(), [&](const std::string& kind) { return step.contains(kind); });

   if (kinds.size() != 1)
   {
      deny(kAdvice);
   }

   return kinds[0];
}

std::string text_of(const json::Object& step)
{
   std::string kind = kind_of(step);

   if (kind == kPoint)
   {
      return message("point ", step.text_or(kPoint, ""), " on ", battles::shown(step.get(kOn)));
   }

   if (kind == kRoll)
   {
      return message("roll ", step.text_or(kRoll, ""), " in [0, ", battles::shown(step.get(kSpan)), ")");
   }

   std::string text = message("let ", step.text_or(kLet, ""), " = ", battles::shown(step.get(kExpression)));
   const json::Array* range = step.array(kRange);

   if (range != nullptr && range->size() == battles::kPair)
   {
      text += message(" [", battles::shown((*range)[0]), ", ", battles::shown((*range)[1]), "]");
   }

   return text;
}

std::string text_of(const PipelineStep& step)
{
   switch (step.kind)
   {
   case StepKind::Point:
      return message("point ", step.point, " on ", step.variable);

   case StepKind::Roll:
      return message("roll ", step.variable, " in [0, ", step.expr, ")");

   default:
      return message("let ", step.variable, " = ", step.expr);
   }
}

json::Object made(const std::string& kind, const std::string& variable, const std::optional<std::string>& text,
                  const json::Value& range)
{
   if (!contains(step_kinds(), kind))
   {
      deny("a step kind is one of ", join(step_kinds(), ", "));
   }

   if (!is_filled(variable) || !text || !is_filled(*text))
   {
      deny("a ", kind, " step needs a variable and ",
           kind == kLet ? "an expression" : kind == kPoint ? "a point" : "a span");
   }

   std::string name = trimmed(variable);
   std::string given = trimmed(*text);

   if (kind == kPoint)
   {
      return {{kPoint, given}, {kOn, name}};
   }

   if (kind == kRoll)
   {
      return {{kRoll, name}, {kSpan, given}};
   }

   json::Object step = {{kLet, name}, {kExpression, given}};
   put(step, kRange, range.is_null() ? json::Value() : checked_range(range));
   return step;
}

int add_step(Document& ruleset, const std::string& pipeline, const json::Object& step, std::optional<int> at)
{
   kind_of(step);   // Refuses what is no step.
   return insert_entry(live_steps(ruleset, pipeline), step, at);
}

void remove_step(Document& ruleset, const std::string& pipeline, int index)
{
   live_step(ruleset, pipeline, index);
   live_steps(ruleset, pipeline).remove_at(static_cast<size_t>(index));
}

bool move_step(Document& ruleset, const std::string& pipeline, int index, int by)
{
   live_step(ruleset, pipeline, index);
   return move_entry(live_steps(ruleset, pipeline), index, by);
}

void set_step(Document& ruleset, const std::string& pipeline, int index, const std::string& key,
              const json::Value& value)
{
   json::Object& step = live_step(ruleset, pipeline, index);
   std::string kind = kind_of(step);

   if (!contains(keys_of(kind), key))
   {
      deny("a ", kind, " step has ", join(keys_of(kind), ", "), ", not ", json::repr(key));
   }

   if (key == kRange)
   {
      put(step, kRange, value.is_null() ? json::Value() : checked_range(value));
      return;
   }

   if (value.text() == nullptr || !is_filled(*value.text()))
   {
      deny(key, ": a non-empty text");
   }

   step.set(key, trimmed(*value.text()));
}

std::vector<std::string> point_names(const Document& ruleset)
{
   const json::Object* points = ruleset.data().child(kPoints);
   return points != nullptr ? points->keys() : std::vector<std::string>();
}

const json::Object& point(const Document& ruleset, const std::string& name)
{
   const json::Object* points = ruleset.data().child(kPoints);
   const json::Object* found = points != nullptr ? points->child(name) : nullptr;

   if (found == nullptr)
   {
      deny("no point ", json::repr(name), " (points: ", battles::listed(point_names(ruleset)), ")");
   }

   return *found;
}

void add_point(Document& ruleset, const std::string& name, const std::string& holder,
               const std::vector<std::string>& sources, const json::Value& range)
{
   if (!ruleset_compiler::is_rule_name(name))
   {
      deny("a point name is a lower-case identifier (got ", json::repr(name), ")");
   }

   if (contains(point_names(ruleset), name))
   {
      deny("there is already a point ", json::repr(name));
   }

   if (count_of(point_names(ruleset)) >= ruleset_limits::kMaxPoints)
   {
      deny("at most ", ruleset_limits::kMaxPoints, " points");
   }

   const Bounds& usual = pipeline_contracts::kPointValueRange;
   json::Value asked = range.is_null() ? json::Value(json::Array{usual.low, usual.high}) : range;
   json::Object made = {{kHolder, checked_holder(holder)}, {kSources, checked_sources(sources)},
                        {kRange, checked_range(asked)}};
   ruleset.edit_data().child_or_new(kPoints).set(name, std::move(made));
}

std::vector<std::string> point_users(const BattleProject& project, const std::string& name)
{
   std::vector<std::string> found;
   const json::Object* all = project.ruleset().data().child(kKey);
   static const json::Object kNothing;

   for (const auto& [pipeline, steps] : all != nullptr ? *all : kNothing)
   {
      const json::Array* list = steps.array();

      for (size_t i = 0; list != nullptr && i < list->size(); i++)
      {
         const json::Object* step = (*list)[i].object();

         if (step != nullptr && step->get(kPoint).is(name) && step->contains(kOn))
         {
            found.push_back(message("pipeline ", pipeline, " step ", i));
         }
      }
   }

   auto logic = logic_owners::member_names(project);

   for (const auto& [list, kind] : logic_references::point_owners())
   {
      for (const json::Object* one : project.data_of(list).objects(list))
      {
         std::string owner = one->text_or(kName, "");
         auto members = logic.find({kind, owner});
         bool uses = std::ranges::any_of(one->objects("handlers"), [&](const json::Object* handler)
         {
            return handler->get(kPoint).is(name);
         });

         if (uses || (members != logic.end() && contains(members->second, name)))
         {
            found.push_back(kind + " " + owner);
         }
      }
   }

   return found;
}

void remove_point(const BattleProject& project, const std::string& name)
{
   point(project.ruleset(), name);
   std::vector<std::string> users = point_users(project, name);

   if (!users.empty())
   {
      users.resize(std::min(users.size(), kShownUsers));
      deny("point ", json::repr(name), " is still used by: ", join(users, ", "));
   }

   project.ruleset().edit_data().edit_child(kPoints)->remove(name);
}

void set_holder(Document& ruleset, const std::string& name, const std::string& holder)
{
   point(ruleset, name);
   live_point(ruleset, name).set(kHolder, checked_holder(holder));
}

void set_sources(Document& ruleset, const std::string& name, const std::vector<std::string>& sources)
{
   point(ruleset, name);
   live_point(ruleset, name).set(kSources, checked_sources(sources));
}

void set_range(Document& ruleset, const std::string& name, const json::Value& range)
{
   point(ruleset, name);
   live_point(ruleset, name).set(kRange, checked_range(range));
}

void add_source(Document& ruleset, const std::string& name, const std::string& source)
{
   std::vector<std::string> sources = point(ruleset, name).texts(kSources);
   sources.push_back(source);
   set_sources(ruleset, name, sources);
}

void remove_source(Document& ruleset, const std::string& name, const std::string& source)
{
   json::Array& list = sources_with(ruleset, name, source);
   list.remove_at(static_cast<size_t>(list.index_of(source)));
}

bool move_source(Document& ruleset, const std::string& name, const std::string& source, int by)
{
   json::Array& list = sources_with(ruleset, name, source);
   return move_entry(list, list.index_of(source), by);
}

Bound bound(const BattleProject& project)
{
   BattleProject::Compiled compiled = project.compile();

   if (compiled.battle != nullptr)
   {
      return {.ruleset = compiled.battle->pipelines, .is_own = true};
   }

   const Document& ruleset = project.ruleset();
   std::string file = ruleset.path().filename().string();

   try
   {
      Ruleset loaded = ruleset_compiler::load(manifests::strip(ruleset.data()), file);
      return {.ruleset = ruleset_binder::bind(loaded, std::nullopt, file), .problem = compiled.problem};
   }
   catch (const ManifestError& error)
   {
      return {.problem = error.what()};
   }
}

Report report(const BattleProject& project, const std::string& name)
{
   check(name);
   Bound compiled = bound(project);
   Report found = {.rows = {}, .problem = compiled.problem, .is_own = compiled.is_own};

   for (const PipelineStep& step : compiled.ruleset ? compiled.ruleset->pipelines.at(name).steps
                                                    : std::vector<PipelineStep>())
   {
      bool is_let = step.kind == StepKind::Let;
      found.rows.push_back({.index = count_of(found.rows), .kind = step.kind, .variable = step.variable,
                            .text = text_of(step), .bounds = step.bounds,
                            .analysed = is_let ? std::optional(step.analysed) : std::nullopt, .range = step.range,
                            .clamp_active = step.clamp_active()});
   }

   return found;
}

} // namespace jasper::battle_edits::pipelines
