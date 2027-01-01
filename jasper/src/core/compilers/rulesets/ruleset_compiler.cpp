/// @file
/// See ruleset_compiler.h.
#include "compilers/rulesets/ruleset_compiler.h"

#include <algorithm>
#include <functional>
#include <map>
#include <set>

#include "compilers/manifests.h"
#include "compilers/rulesets/formula_bounds.h"
#include "compilers/rulesets/formula_math.h"
#include "compilers/rulesets/formula_parser.h"
#include "compilers/rulesets/pipeline_contracts.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::ruleset_compiler
{

namespace
{

using json::repr;
using manifests::Keys;
using manifests::refuse;

constexpr size_t kRangeEnds = 2;
constexpr int64_t kFirstGrownLevel = 2;

constexpr const char* kPpMaxRetired =
   "the pp_max slot is gone: a move resource's \"max\" names a formula of (base, raises); declare it as a named "
   "formula, e.g. \"pp_max\": {\"args\": [\"pp_base\", \"pp_ups\"], \"expr\": ..., \"range\": ...} "
   "(tools/battle_resources.py migrates a battle)";

const Keys kKeys = {"schema", "id", "constants", "inputs", "formulas", "stat_formulas", "points", "pipelines"};
const Keys kFormulaKeys = {"expr", "range", "args"};
const Keys kPointKeys = {"holder", "sources", "range", "combine"};

struct StepForm
{
   const char* key;
   StepKind kind;
   Keys allowed;
};

const std::vector<StepForm> kStepForms = {{"let", StepKind::Let, {"let", "expr", "range"}},
                                          {"point", StepKind::Point, {"point", "on"}},
                                          {"roll", StepKind::Roll, {"roll", "span"}}};

bool is_small(char letter)
{
   return letter >= 'a' && letter <= 'z';
}

bool is_capital(char letter)
{
   return letter >= 'A' && letter <= 'Z';
}

bool is_digit(char letter)
{
   return letter >= '0' && letter <= '9';
}

/// Whether a name starts with some letters and goes on with those, digits and '_'.
bool is_name(std::string_view name, const std::function<bool(char)>& is_letter, bool may_start_low = false)
{
   return !name.empty() && (is_letter(name.front()) || (may_start_low && name.front() == '_')) &&
          std::ranges::all_of(name, [&](char c) { return is_letter(c) || is_digit(c) || c == '_'; });
}

bool is_slot(const std::string& name)
{
   return pipeline_contracts::slot_inputs(name) != nullptr;
}

/// The value of a key; one left out or empty is an empty object.
json::Value or_empty(const json::Object& data, const char* key)
{
   const json::Value& value = data.get(key);
   return value.is_truthy() ? value : json::Value(json::Object());
}

/// A section that must be an object.
json::Object section(const json::Object& data, const char* key)
{
   json::Value value = or_empty(data, key);

   if (value.object() == nullptr)
   {
      refuse(key, " must be an object");
   }

   return *value.object();
}

/// The names that fail a test, sorted.
std::vector<std::string> sorted_keys(const json::Object& given, const std::function<bool(const std::string&)>& test)
{
   std::vector<std::string> found;

   for (const auto& [key, value] : given)
   {
      if (test(key))
      {
         found.push_back(key);
      }
   }

   std::ranges::sort(found);
   return found;
}

void refuse_unknown(const json::Object& given, const Keys& allowed, const std::string& where)
{
   std::vector<std::string> unknown =
      sorted_keys(given, [&](const std::string& key) { return !allowed.contains(key); });

   if (!unknown.empty())
   {
      refuse(where, ": unknown key(s) ", join(unknown, ", "));
   }
}

bool has_other_keys(const json::Object& given, const Keys& allowed)
{
   return std::ranges::any_of(given, [&](const json::Object::Entry& entry) { return !allowed.contains(entry.first); });
}

std::string names_of_pipelines()
{
   std::vector<std::string> names;
   std::ranges::transform(pipeline_contracts::pipelines(), std::back_inserter(names), &PipelineContract::name);
   return join(names, ", ");
}

Constants constants_of(const json::Object& given, const std::string& where)
{
   Constants constants;

   for (const auto& [name, value] : given)
   {
      if (!is_name(name, is_capital))
      {
         refuse(where, ": constant names are upper case (", repr(name), ")");
      }

      if (contains(battle_constants(), name))
      {
         refuse(where, ": constant ", name, " comes from the battle rules");
      }

      if (value.integer() == nullptr || !kInt32Range.holds({*value.integer(), *value.integer()}))
      {
         refuse(where, ": constant ", name, " must be an int32");
      }

      constants[name] = *value.integer();
   }

   return constants;
}

/// A whole number, or nothing; true and false count as 1 and 0, as in the engine's tools.
std::optional<int64_t> whole(const json::Value& value)
{
   return value.flag() != nullptr      ? std::optional<int64_t>(*value.flag() ? 1 : 0)
          : value.integer() != nullptr ? std::optional(*value.integer())
                                       : std::nullopt;
}

Ranges inputs_of(const json::Object& given, const std::string& where)
{
   Ranges ranges;

   for (const auto& [name, value] : given)
   {
      if (!is_name(name, [](char c) { return is_small(c) || is_capital(c); }, true))
      {
         refuse(where, ": input ", repr(name), ": must be an identifier (letters, digits, _)");
      }

      const json::Array* ends = value.array();
      std::optional<int64_t> low = ends != nullptr && ends->size() == kRangeEnds ? whole((*ends)[0]) : std::nullopt;
      std::optional<int64_t> high = low ? whole((*ends)[1]) : std::nullopt;

      if (!low || !high || *low > *high)
      {
         refuse(where, ": input ", name, ": range must be [lo, hi]");
      }

      ranges[name] = {*low, *high};
   }

   return ranges;
}

Formula formula_of(const std::string& name, const json::Value& given, const std::vector<std::string>& inputs,
                   const Constants& constants, const Ranges& ranges, const std::string& where)
{
   const json::Object* spec = given.object();

   if (spec == nullptr || has_other_keys(*spec, kFormulaKeys) || !spec->contains("expr") || !spec->contains("range"))
   {
      refuse(where, ": a formula is {\"expr\": text, \"range\": [lo, hi]}");
   }

   Formula made = {.name = name, .inputs = inputs, .tree = {FormulaNode::Kind::Number, "0"}, .expr = {},
                   .range = check_range(spec->get("range"), {}, where), .bounds = {}, .ranges = {},
                   .constants = constants};

   for (const std::string& input : inputs)
   {
      auto range = ranges.find(input);

      if (range == ranges.end())
      {
         refuse(where, ": input ", repr(input), " needs a range in \"inputs\"");
      }

      made.ranges[input] = range->second;
   }

   made.tree = FormulaParser::parse(spec->get("expr"), inputs, constants, where);
   made.expr = *spec->text("expr");
   made.bounds = bounds_of(made.tree, ranges, constants, where);
   return made;
}

/// The names of a named formula's arguments.
std::vector<std::string> arguments_of(const json::Object& spec, const std::string& where)
{
   const json::Array* given = spec.array("args");
   std::vector<std::string> names = given != nullptr ? given->texts() : std::vector<std::string>();

   if (given == nullptr || names.size() != given->size() || distinct(names).size() != names.size())
   {
      refuse(where, ": args must be a list of distinct input names");
   }

   return names;
}

OrderedMap<Formula> formulas_of(const json::Object& given, const Constants& constants, const Ranges& ranges,
                                const std::string& where)
{
   auto has_arguments = [&](const std::string& name)
   {
      return given.child(name) != nullptr && given.child(name)->contains("args");
   };

   if (given.contains("pp_max") && !has_arguments("pp_max"))
   {
      refuse(where, ": ", kPpMaxRetired);
   }

   std::vector<std::string> slots;
   std::ranges::transform(pipeline_contracts::formula_slots(), std::back_inserter(slots),
                          [](const auto& slot) { return slot.first; });
   std::vector<std::string> unknown = sorted_keys(given, [&](const std::string& name)
   {
      return !is_slot(name) && !has_arguments(name);
   });

   if (!unknown.empty())
   {
      refuse(where, ": unknown formula slot(s) ", join(unknown, ", "), " (slots: ", join(slots, ", "),
             "; a named formula declares \"args\")");
   }

   std::vector<std::string> missing;
   std::ranges::copy_if(slots, std::back_inserter(missing),
                        [&](const std::string& slot) { return !given.contains(slot); });

   if (!missing.empty())
   {
      refuse(where, ": missing formula(s) ", join(missing, ", "));
   }

   OrderedMap<Formula> made;

   for (const auto& [slot, inputs] : pipeline_contracts::formula_slots())
   {
      made.add(slot, formula_of(slot, given.get(slot), inputs, constants, ranges, message(where, ": ", slot)));
   }

   for (const auto& [name, spec] : given)
   {
      std::string place = message(where, ": ", name);

      if (is_slot(name))
      {
         if (has_arguments(name))
         {
            refuse(place, ": a slot's inputs are fixed (no \"args\")");
         }

         continue;
      }

      if (!is_rule_name(name) || FormulaParser::is_function(name) || formula_math::is_helper(name))
      {
         refuse(place, ": a named formula is a lower-case identifier that is not a function name");
      }

      made.add(name, formula_of(name, spec, arguments_of(*spec.object(), place), constants, ranges, place));
   }

   return made;
}

/// A source's full name ("passive" is the holder's own).
std::string resolve_source(const json::Value& given, const std::string& holder, const std::string& where)
{
   using namespace pipeline_contracts;
   json::Value name = given;

   if (given.text() != nullptr && contains(holder_sources(), *given.text()))
   {
      name = message(holder == "target" ? "target" : "user", ".", *given.text());
   }

   if (name.text() == nullptr || !contains(point_sources(), *name.text()))
   {
      refuse(where, ": unknown source ", repr(name), " (sources: ", join(point_sources(), ", "), "; ",
             join(holder_sources(), ", "), " mean the holder's)");
   }

   return *name.text();
}

RulePoint point_of(const std::string& name, const json::Value& given, int id, const Constants& constants,
                   const std::string& where)
{
   using pipeline_contracts::holders;

   if (!is_rule_name(name))
   {
      refuse(where, ": a point name is a lower-case identifier");
   }

   const json::Object* spec = given.object();

   if (spec == nullptr || has_other_keys(*spec, kPointKeys) || !spec->contains("range"))
   {
      refuse(where, ": a point is {\"holder\", \"sources\": [...], \"range\": [lo, hi]}");
   }

   if (spec->contains("combine"))
   {
      refuse(where, ": \"combine\" is reserved (points combine sequentially)");
   }

   json::Value holder = spec->get("holder", "user");

   if (holder.text() == nullptr || !contains(holders(), *holder.text()))
   {
      refuse(where, ": holder must be one of ", join(holders(), ", "));
   }

   json::Value sources = spec->get("sources", json::Array());

   if (sources.array() == nullptr || sources.array()->size() > ruleset_limits::kMaxPointSources)
   {
      refuse(where, ": sources must be a list of at most ", ruleset_limits::kMaxPointSources);
   }

   std::vector<std::string> resolved;

   for (const json::Value& source : *sources.array())
   {
      resolved.push_back(resolve_source(source, *holder.text(), where + ".sources"));
   }

   if (distinct(resolved).size() != resolved.size())
   {
      refuse(where, ": a source is listed twice");
   }

   check_range(spec->get("range"), constants, where + ".range", false);
   return {.id = id, .holder = *holder.text(), .sources = resolved, .range_spec = *spec->array("range")};
}

OrderedMap<RulePoint> points_of(const json::Value& given, const Constants& constants, const std::string& where)
{
   const json::Object* specs = given.object();

   if (specs == nullptr)
   {
      refuse(where, ": points must be an object {name: point}");
   }

   if (specs->size() > ruleset_limits::kMaxPoints)
   {
      refuse(where, ": at most ", ruleset_limits::kMaxPoints, " points");
   }

   OrderedMap<RulePoint> points;

   for (const auto& [name, spec] : *specs)
   {
      points.add(name, point_of(name, spec, static_cast<int>(points.size()), constants,
                                message(where, ".", name)));
   }

   return points;
}

/// What the steps of the pipelines may name.
struct StepScope
{
   const Constants& constants;
   const OrderedMap<RulePoint>& points;
   const Functions& functions;
};

PipelineStep point_step(const PipelineContract& contract, const json::Object& spec,
                        const std::vector<std::string>& known, const StepScope& scope, const std::string& where)
{
   if (!contract.has_points)
   {
      refuse(where, ": ", contract.name, " runs out of battle (on the lead): it has no point steps");
   }

   const std::string* point = spec.text("point");

   if (point == nullptr || !scope.points.contains(*point))
   {
      refuse(where, ": unknown point ", repr(spec.get("point")));
   }

   const std::string* on = spec.text("on");

   if (on == nullptr || !contains(known, *on) || contains(contract.inputs, *on))
   {
      refuse(where, ": \"on\" names a variable set by an earlier let or roll (not an input)");
   }

   return {.kind = StepKind::Point, .variable = *on, .point = *point};
}

PipelineStep step_of(const PipelineContract& contract, const json::Value& given, std::vector<std::string>& known,
                     const StepScope& scope, const std::string& where)
{
   const json::Object* spec = given.object();
   std::vector<const StepForm*> forms;

   for (const StepForm& form : kStepForms)
   {
      if (spec != nullptr && spec->contains(form.key))
      {
         forms.push_back(&form);
      }
   }

   if (forms.size() != 1)
   {
      refuse(where, ": a step is {\"let\", \"expr\", \"range\"}, {\"point\", \"on\"} or {\"roll\", \"span\"}");
   }

   const StepForm& form = *forms.front();
   refuse_unknown(*spec, form.allowed, where);

   if (form.kind == StepKind::Point)
   {
      return point_step(contract, *spec, known, scope, where);
   }

   const std::string* variable = spec->text(form.key);

   if (variable == nullptr || !is_rule_name(*variable))
   {
      refuse(where, ": a variable name is a lower-case identifier");
   }

   if (contains(contract.inputs, *variable))
   {
      refuse(where, ": ", repr(*variable), " is an input of the pipeline");
   }

   const json::Value& text = spec->get(form.kind == StepKind::Let ? "expr" : "span");
   PipelineStep made = {.kind = form.kind, .variable = *variable};
   made.tree = FormulaParser::parse(text, known, scope.constants, where, scope.functions);
   made.expr = *text.text();

   if (spec->contains("range"))
   {
      check_range(spec->get("range"), scope.constants, where + ".range", false);
      made.range_spec = *spec->array("range");
   }

   if (!contains(known, *variable))
   {
      known.push_back(*variable);
   }

   return made;
}

Pipeline pipeline_of(const PipelineContract& contract, const json::Value& given, const StepScope& scope,
                     const std::string& where)
{
   if (given.array() == nullptr)
   {
      refuse(where, ": a pipeline is a list of steps");
   }

   std::vector<std::string> known = contract.inputs;
   Pipeline made = {.steps = {}, .inputs = contract.inputs, .outputs = {}};

   for (const json::Value& spec : *given.array())
   {
      made.steps.push_back(step_of(contract, spec, known, scope, message(where, "[", made.steps.size(), "]")));
   }

   for (const auto& [output, range] : contract.outputs)
   {
      if (!contains(known, output) || contains(contract.inputs, output))
      {
         refuse(where, ": needs a step that sets the output ", repr(output));
      }

      made.outputs.push_back(output);
   }

   return made;
}

OrderedMap<Pipeline> pipelines_of(const json::Value& given, const StepScope& scope, const std::string& where)
{
   using namespace pipeline_contracts;
   const json::Object* specs = given.object();

   if (specs == nullptr)
   {
      refuse(where, ": pipelines must be an object {name: [steps]}");
   }

   std::vector<std::string> unknown = sorted_keys(*specs, [](const std::string& name)
   {
      return pipeline_contracts::find(name) == nullptr;
   });

   if (!unknown.empty())
   {
      refuse(where, ": unknown pipeline(s) ", join(unknown, ", "), " (pipelines: ", names_of_pipelines(), ")");
   }

   std::vector<std::string> missing;

   for (const PipelineContract& contract : pipelines())
   {
      if (!specs->contains(contract.name) && !optional_pipelines().contains(contract.name))
      {
         missing.push_back(contract.name);
      }
   }

   if (!missing.empty())
   {
      refuse(where, ": missing pipeline(s) ", join(missing, ", "));
   }

   OrderedMap<Pipeline> made;

   for (const PipelineContract& contract : pipelines())
   {
      made.add(contract.name,
               pipeline_of(contract, specs->get(contract.name, optional_pipelines().get(contract.name)), scope,
                           message(where, ".", contract.name)));
   }

   return made;
}

OrderedMap<Formula> stat_formulas_of(const json::Object& data, const Constants& constants, const Ranges& ranges,
                                     const std::string& where)
{
   json::Value given = or_empty(data, "stat_formulas");

   if (given.object() == nullptr)
   {
      refuse(where, ": stat_formulas must be an object {name: formula}");
   }

   OrderedMap<Formula> made;

   for (const auto& [name, spec] : *given.object())
   {
      if (!is_rule_name(name) || is_slot(name))
      {
         refuse(where, ": stat formula ", repr(name), ": a lower-case identifier that is not a slot name");
      }

      made.add(name, formula_of(name, spec, pipeline_contracts::stat_inputs(), constants, ranges,
                                message(where, ": stat_formulas.", name)));
   }

   return made;
}

} // namespace

const std::vector<std::string>& battle_constants()
{
   static const std::vector<std::string> kNames = {"STAT_CAP", "LEVEL_MAX"};
   return kNames;
}

bool is_rule_name(std::string_view name)
{
   return is_name(name, is_small);
}

Ruleset load(const json::Value& given, const std::string& where)
{
   const json::Object* data = given.object();

   if (data == nullptr)
   {
      refuse(where, ": must be an object");
   }

   refuse_unknown(*data, kKeys, where);

   if (!data->get("schema").is(kSchema))
   {
      refuse(where, ": schema must be ", kSchema);
   }

   Ruleset made;
   made.constants = constants_of(section(*data, "constants"), where);
   made.inputs = inputs_of(section(*data, "inputs"), where);
   made.formulas = formulas_of(section(*data, "formulas"), made.constants, made.inputs, where);
   made.stat_formulas = stat_formulas_of(*data, made.constants, made.inputs, where);
   Constants names = made.constants;

   for (const std::string& name : battle_constants())
   {
      names[name] = 0;
   }

   made.points = points_of(or_empty(*data, "points"), names, where + ": points");
   Functions functions(formula_math::helpers().begin(), formula_math::helpers().end());

   for (const auto& [name, formula] : made.formulas)
   {
      if (!is_slot(name))
      {
         functions[name] = static_cast<int>(formula.inputs.size());
      }
   }

   made.pipelines = pipelines_of(or_empty(*data, "pipelines"), {names, made.points, functions},
                                 where + ": pipelines");
   return made;
}

Bounds check_range(const json::Value& given, const Constants& constants, const std::string& where, bool is_ordered)
{
   const json::Array* ends = given.array();

   if (ends == nullptr || ends->size() != kRangeEnds)
   {
      refuse(where, ": range must be [lo, hi]");
   }

   std::vector<int64_t> found;

   for (const json::Value& end : *ends)
   {
      if (end.text() != nullptr && constants.contains(*end.text()))
      {
         found.push_back(constants.at(*end.text()));
      }
      else if (end.integer() != nullptr)
      {
         found.push_back(*end.integer());
      }
      else if (end.big() != nullptr)
      {
         found.push_back(end.big()->digits.starts_with('-') ? INT64_MIN : INT64_MAX);
      }
      else
      {
         refuse(where, ": range bounds are integers or constant names (", repr(end), ")");
      }
   }

   if (is_ordered && found.front() > found.back())
   {
      refuse(where, ": range must be [lo, hi] with lo <= hi");
   }

   if (found.front() < INT32_MIN || found.back() > INT32_MAX)
   {
      refuse(where, ": range outside int32");
   }

   return {found.front(), found.back()};
}

std::vector<int64_t> growth_table(const json::Value& text, const Constants& constants, int64_t levels,
                                  const std::string& where, int64_t most)
{
   FormulaNode tree = FormulaParser::parse(text, {"n"}, constants, where);
   bounds_of(tree, {{"n", {1, levels}}}, constants, where);
   std::vector<int64_t> table = {0, 0};
   Bounds stored = {0, most};

   for (int64_t level = kFirstGrownLevel; level <= levels; level++)
   {
      int64_t needed = formula_math::evaluate(tree, {{"n", level}}, constants);
      table.push_back(std::max(stored.clamp(needed), table.back()));
   }

   return table;
}

} // namespace jasper::ruleset_compiler
