/// @file
/// See ruleset_writer.h.
#include "compilers/rulesets/ruleset_writer.h"

#include <algorithm>
#include <map>
#include <set>

#include "compilers/rulesets/formula_code.h"
#include "compilers/rulesets/pipeline_contracts.h"
#include "text.h"

namespace jasper::ruleset_writer
{

namespace
{

using Lines = std::vector<std::string>;

constexpr const char* kStatPrefix = "stat_formula_";
constexpr const char* kVariablePrefix = "l_";

void add_all(Lines& lines, const Lines& more)
{
   lines.insert(lines.end(), more.begin(), more.end());
}

std::string point_constant(const std::string& name)
{
   return "kPoint" + camel(name);
}

std::string parameters(const std::vector<std::string>& names)
{
   std::vector<std::string> all;
   std::ranges::transform(names, std::back_inserter(all), [](const std::string& name) { return "int32_t " + name; });
   return join(all, ", ");
}

std::string clamped(const std::string& code, const Bounds& range)
{
   return message("rules::clamp32(", code, ", int32_t{", range.low, "}, int32_t{", range.high, "})");
}

void write_function(Lines& lines, const std::string& function, const Formula& formula, const std::string& name,
                    bool is_maybe_unused)
{
   std::set<std::string> used = formula.tree.used_inputs();
   lines.push_back(message("// ", name, " = ", formula.expr));
   lines.push_back(message("//   analysed ", formula.bounds.text(), ", declared ", formula.range.text(), " ",
                           formula.clamp_active() ? "(clamp can engage)" : "(clamp never engages)"));
   lines.push_back(message(is_maybe_unused ? "[[maybe_unused]] " : "", "int32_t ", function, "(",
                           parameters(formula.inputs), ") {"));

   for (const std::string& input : formula.inputs)
   {
      if (!used.contains(input))
      {
         lines.push_back(message("    (void)", input, ";"));
      }
   }

   lines.push_back(message("    return ", clamped(formula_code::of(formula.tree, formula.constants), formula.range),
                           ";"));
   lines.emplace_back("}");
}

/// What the steps of a pipeline read.
std::set<std::string> reads_of(const Pipeline& pipeline)
{
   std::set<std::string> reads;

   for (const PipelineStep& step : pipeline.steps)
   {
      if (step.tree)
      {
         reads.merge(step.tree->used_inputs());
      }
   }

   return reads;
}

/// The code of a step that computes, with the comment above it.
std::string step_code(Lines& lines, const PipelineStep& step, const Constants& constants,
                      const std::map<std::string, std::string>& names)
{
   std::string code = formula_code::of(*step.tree, constants, names);

   if (step.kind == StepKind::Roll)
   {
      lines.push_back(message("    // ", step.variable, " = roll in [0, ", step.expr, ")"));
      return message("battle::pipeline_roll(ctx, ", code, ")");
   }

   lines.push_back(message("    // ", step.variable, " = ", step.expr, "   analysed ", step.analysed.text(),
                           step.range ? ", clamped to " + step.range->text() : ""));
   return step.range ? clamped(code, *step.range) : code;
}

void write_pipeline(Lines& lines, const std::string& name, const Pipeline& pipeline, const Constants& constants)
{
   bool has_odds = pipeline.outputs.size() > 1;
   std::set<std::string> reads = reads_of(pipeline);
   std::map<std::string, std::string> names;
   std::set<std::string> declared;
   lines.emplace_back();
   lines.push_back(message(has_odds ? "battle::ChanceResult" : "int32_t", " ", name,
                           "(battle::PipelineCtx& ctx, const battle::", pipeline_contracts::find(name)->struct_name,
                           "& in) {"));

   for (const std::string& input : pipeline.inputs)
   {
      names[input] = "in." + input;
   }

   if (std::ranges::all_of(pipeline.steps, [](const PipelineStep& step) { return step.kind == StepKind::Let; }))
   {
      lines.emplace_back("    (void)ctx;");
   }

   if (std::ranges::none_of(pipeline.inputs, [&](const std::string& input) { return reads.contains(input); }))
   {
      lines.emplace_back("    (void)in;");
   }

   for (const PipelineStep& step : pipeline.steps)
   {
      std::string target = kVariablePrefix + step.variable;

      if (step.kind == StepKind::Point)
      {
         lines.push_back(message("    ", target, " = battle::run_point(ctx, ", point_constant(step.point), ", ",
                                 target, ");"));
         continue;
      }

      std::string code = step_code(lines, step, constants, names);

      if (declared.insert(step.variable).second)
      {
         lines.push_back(message("    int32_t ", target, " = ", code, ";"));
         lines.push_back(message("    (void)", target, ";"));
      }
      else
      {
         lines.push_back(message("    ", target, " = ", code, ";"));
      }

      names[step.variable] = target;
   }

   Lines outputs;
   std::ranges::transform(pipeline.outputs, std::back_inserter(outputs),
                          [](const std::string& output) { return kVariablePrefix + output; });
   lines.push_back(has_odds ? message("    return battle::ChanceResult{", join(outputs, ", "), "};")
                            : message("    return ", outputs.front(), ";"));
   lines.emplace_back("}");
}

} // namespace

std::string camel(const std::string& name)
{
   constexpr int kToCapital = 'a' - 'A';
   std::string made;
   bool is_first = true;

   for (char letter : name)
   {
      if (letter == '_')
      {
         is_first = true;
         continue;
      }

      made += is_first && letter >= 'a' && letter <= 'z' ? static_cast<char>(letter - kToCapital) : letter;
      is_first = false;
   }

   return made;
}

Lines functions(const Ruleset& ruleset, const Lines& stat_formulas)
{
   Lines lines;
   OrderedMap<Formula> named = ruleset.named_formulas();

   for (const auto& [slot, inputs] : pipeline_contracts::formula_slots())
   {
      write_function(lines, slot, ruleset.formulas.at(slot), slot, false);
   }

   if (named.empty() && stat_formulas.empty())
   {
      return lines;
   }

   add_all(lines, {"", "namespace", "{", ""});

   for (const auto& [name, formula] : named)
   {
      write_function(lines, formula_code::kFormulaPrefix + name, formula, name, true);
   }

   for (const std::string& name : distinct(stat_formulas))
   {
      write_function(lines, kStatPrefix + name, ruleset.stat_formulas.at(name), name, false);
   }

   add_all(lines, {"", "} // namespace"});
   return lines;
}

Lines stat_dispatch(const Lines& stat_formulas)
{
   const Lines& inputs = pipeline_contracts::stat_inputs();
   std::string call = join(inputs, ", ");
   Lines lines = {message("int32_t stat(int32_t index, ", parameters(inputs), ") {"), "    switch (index) {"};

   for (size_t i = 0; i < stat_formulas.size(); i++)
   {
      lines.push_back(message("    case ", i, ": return ", kStatPrefix, stat_formulas[i], "(", call, ");"));
   }

   add_all(lines, {message("    default: return ", kStatPrefix, stat_formulas.front(), "(", call, ");"), "    }", "}"});
   return lines;
}

Lines pipelines(const BoundRuleset& ruleset)
{
   Lines lines = {"", "namespace", "{", ""};

   for (const auto& [name, point] : ruleset.points)
   {
      lines.push_back(message("[[maybe_unused]] constexpr uint8_t ", point_constant(name), " = ", point.id,
                              ";   // sources: ", point.sources.empty() ? "none" : join(point.sources, ", "),
                              "; range ", point.range.text()));
   }

   add_all(lines, {"", "} // namespace"});

   for (const auto& [name, pipeline] : ruleset.pipelines)
   {
      write_pipeline(lines, name, pipeline, ruleset.pipeline_constants);
   }

   return lines;
}

} // namespace jasper::ruleset_writer
