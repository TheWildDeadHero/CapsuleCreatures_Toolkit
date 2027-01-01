/// @file
/// The Pipelines & Points panel: the steps of the engine's calculations, the points in them, and a damage calculator.
#include <cstdint>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battle_panels/battle_panel.h"
#include "battle_panels/fields.h"
#include "battle_panels/logic/damage_part.h"
#include "battle_panels/logic/logic_panels.h"
#include "battle_panels/logic/points_part.h"
#include "battle_panels/row_part.h"
#include "battles/expressions.h"
#include "battles/pipelines.h"
#include "collections.h"
#include "compilers/rulesets/pipeline_contracts.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kCalculator = "calculator";
constexpr const char* kPointsTab = "points";
constexpr const char* kClampTip = "The value is cut to this range; an emptied end takes the clamp away";

/// @name What a new step holds
///@{
constexpr const char* kNewVariable = "v";
constexpr const char* kNewExpression = "0";
constexpr const char* kNewRoll = "roll";
constexpr const char* kNewSpan = "1";
///@}

std::string range_text(const Bounds& bounds)
{
   return message("[", bounds.low, ", ", bounds.high, "]");
}

std::string analysis_of(const StepRow* row)
{
   if (row == nullptr)
   {
      return "(the ruleset does not compile: no analysis)";
   }

   return row->analysed
      ? message(range_text(*row->analysed), " before the clamp; ", row->variable, " is ", range_text(row->bounds),
                " after it")
      : message(row->variable, " is ", range_text(row->bounds), " after this step");
}

std::optional<std::string> text_at(const json::Object& step, const char* key)
{
   const std::string* text = step.text(key);
   return text != nullptr ? std::optional(*text) : std::nullopt;
}

/// The variable a step works on, or nothing.
std::optional<std::string> variable_of(const json::Object& step)
{
   if (step.contains(pipelines::kPoint))
   {
      return text_at(step, pipelines::kOn);
   }

   std::optional<std::string> made = text_at(step, pipelines::kLet);
   return made ? made : text_at(step, pipelines::kRoll);
}

class PipelinesPanel : public RulesPanel
{
public:
   explicit PipelinesPanel(BattlePage& page)
      : RulesPanel(page, "pipelines", "Pipelines & Points"), steps_(*this, "steps"), calculator_(*this),
        points_(*this), pipeline_(pipelines::names().front())
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      return nodes::split(true, {
         steps_node(battle),
         nodes::tabs({{kCalculator, "Damage calculator"}, {kPointsTab, "Points"}}, side_,
                     nodes::scroll(side_ == kPointsTab ? points_.node(battle) : calculator_.node(battle)),
                     keeps(side_)).with({.fills = true}),
      });
   }

private:
   Node steps_node(const BattleProject& battle)
   {
      json::Array all = pipelines::shown_steps(battle.ruleset(), pipeline_);
      pipelines::Report report = pipelines::report(battle, pipeline_);
      bool is_default = pipelines::is_engine_default(battle.ruleset(), pipeline_);
      std::optional<int> now = steps_.picked(count_of(all));

      if (report.rows.size() != all.size())
      {
         report.rows.clear();
      }

      std::vector<Node> adds = mapped(pipelines::step_kinds(), [&](const std::string& kind)
      {
         return nodes::button("Add " + kind, [this, kind] { add(kind); })
            .with({.tip = message("Add a ", kind, " step after the selected one")});
      });
      return fields::page({
         fields::choice("Pipeline", pipelines::names(), pipeline_, [this](const std::string& name)
         {
            pipeline_ = name;
            steps_.pick(0);
            refresh();
         }).with({.key = "pipeline"}),
         contract_note(),
         default_node(is_default),
         table(all, report.rows, is_default),
         report.problem ? std::optional(nodes::label("Not analysed: " + *report.problem, TextStyle::Error))
                        : std::nullopt,
         fields::row(adds),
         now ? step_node(battle, all, *now, report.rows) : std::nullopt,
      });
   }

   Node contract_note() const
   {
      const PipelineContract* contract = pipeline_contracts::find(pipeline_);
      return fields::note(message("Inputs: ", join(contract->inputs, ", "), ". Sets: ",
                                  names_joined(contract->outputs, [](const auto& one) { return one.first; }),
                                  " (the first is the result)."));
   }

   /// What holds while the ruleset leaves the pipeline out, for one that may be.
   std::optional<Node> default_node(bool is_default)
   {
      if (!pipeline_contracts::optional_pipelines().contains(pipeline_))
      {
         return std::nullopt;
      }

      std::string note = is_default
         ? pipelines::default_note(pipeline_) + ": the ruleset leaves it out; an edit starts from these steps"
         : std::string();
      return nodes::row({
         nodes::label(note, TextStyle::Muted).with({.fills = true}),
         nodes::button("Engine default", [this]
         {
            edit_rules("Engine default pipeline", [&] { pipelines::reset(project().ruleset(), pipeline_); });
         }).with({.tip = "Leave this pipeline out of the ruleset: the engine runs its default steps",
                  .enabled = !is_default}),
      });
   }

   Node table(const json::Array& all, const std::vector<StepRow>& analysed, bool is_default)
   {
      Rows rows;

      for (size_t i = 0; i < all.size(); ++i)
      {
         const json::Object* step = all[i].object();
         rows.push_back(cells(i, step != nullptr ? *step : json::Object(), i < analysed.size() ? &analysed[i] : nullptr,
                              is_default));
      }

      RowActions actions;
      actions.remove = [this](int row)
      {
         edit_rules("Remove step", [&] { pipelines::remove_step(project().ruleset(), pipeline_, row); });
      };
      actions.move = [this](int row, int by)
      {
         edit_rules("Move step", [&] { pipelines::move_step(project().ruleset(), pipeline_, row, by); });
      };
      return steps_.node({{.title = "#"}, {.title = "Step"}, {.title = "Range"}}, std::move(rows), actions);
   }

   static Cells cells(size_t index, const json::Object& step, const StepRow* row, bool is_default)
   {
      std::string text;

      try
      {
         text = pipelines::text_of(step);
      }
      catch (const StudioError& error)
      {
         text = message("(not a step: ", error.what(), ")");
      }

      TextStyle style = is_default ? TextStyle::Muted : TextStyle::Normal;
      bool clamps = row != nullptr && row->clamp_active;
      std::string range = row != nullptr ? range_text(row->bounds) + (clamps ? "  clamps" : "") : std::string();
      return {styled(std::to_string(index), style), styled(text, style),
              styled(range, clamps ? TextStyle::Warning : style)};
   }

   void add(const std::string& kind)
   {
      Document& ruleset = project().ruleset();
      json::Array all = pipelines::shown_steps(ruleset, pipeline_);
      std::optional<int> now = steps_.picked(count_of(all));
      const json::Object* beside = now ? all[static_cast<size_t>(*now)].object() : nullptr;
      std::optional<std::string> variable = beside != nullptr ? variable_of(*beside) : std::nullopt;
      std::vector<std::string> points = pipelines::point_names(ruleset);

      if (kind == pipelines::kPoint && points.empty())
      {
         report("The ruleset has no points: add one first.");
         return;
      }

      int place = now ? *now + 1 : 0;
      bool is_done = edit_rules(message("Add ", kind, " step"), [&]
      {
         json::Object made = kind == pipelines::kLet
            ? pipelines::made(kind, variable.value_or(kNewVariable), variable.value_or(kNewExpression))
            : kind == pipelines::kPoint ? pipelines::made(kind, variable.value_or(kNewVariable), points.front())
            : pipelines::made(kind, kNewRoll, kNewSpan);
         pipelines::add_step(ruleset, pipeline_, made, place);
      });

      if (is_done)
      {
         steps_.pick(place);
         refresh();
      }
   }

   std::optional<Node> step_node(const BattleProject& battle, const json::Array& all, int index,
                                 const std::vector<StepRow>& rows)
   {
      const json::Object* step = all[static_cast<size_t>(index)].object();

      if (step == nullptr)
      {
         return std::nullopt;
      }

      std::string kind;

      try
      {
         kind = pipelines::kind_of(*step);
      }
      catch (const StudioError& error)
      {
         return fields::group("Step", {nodes::label(error.what(), TextStyle::Error)});
      }

      const StepRow* row = rows.empty() ? nullptr : &at(rows, index);
      std::string variable_key = kind == pipelines::kPoint ? pipelines::kOn : kind;
      return fields::group("Step: " + kind, {
         fields::text("Variable", step->get(variable_key),
                      [this, index, variable_key](const std::optional<std::string>& text)
         {
            set(index, variable_key, text ? json::Value(*text) : json::Value());
         }),
         value_node(battle, kind, *step, index),
         kind == pipelines::kLet ? std::optional(clamp_node(*step, index)) : std::nullopt,
         nodes::label(analysis_of(row), TextStyle::Muted).with({.key = "analysed"}),
         clamp_verdict(row),
      });
   }

   Node value_node(const BattleProject& battle, const std::string& kind, const json::Object& step, int index)
   {
      if (kind == pipelines::kPoint)
      {
         return fields::choice("Point", pipelines::point_names(battle.ruleset()), text_at(step, pipelines::kPoint),
                               [this, index](const std::string& name) { set(index, pipelines::kPoint, name); });
      }

      const char* key = kind == pipelines::kRoll ? pipelines::kSpan : pipelines::kExpression;
      return fields::expression(kind == pipelines::kRoll ? "Span" : "Expression", step.get(key),
                                [this, index, key](const std::string& text) { set(index, key, text); },
                                expressions::of_pipeline(battle, pipeline_, index).words());
   }

   static std::optional<Node> clamp_verdict(const StepRow* row)
   {
      if (row == nullptr || !row->range)
      {
         return std::nullopt;
      }

      return row->clamp_active
         ? nodes::label("The clamp can engage: some values are cut to the range.", TextStyle::Warning)
         : nodes::label("The clamp never engages (the value always fits).", TextStyle::Muted);
   }

   Node clamp_node(const json::Object& step, int index)
   {
      const json::Array* range = step.array(pipelines::kRange);
      bool had_range = range != nullptr;
      std::string low = had_range && !range->empty() ? fields::shown((*range)[0]) : "";
      std::string high = had_range && range->size() > 1 ? fields::shown((*range)[1]) : "";
      return fields::row({
         nodes::text("Clamp: lowest", low, [this, index, had_range, high](const std::string& text)
         {
            clamp(index, had_range, text, high);
         }).with({.key = "lowest", .tip = kClampTip}),
         nodes::text("highest", high, [this, index, had_range, low](const std::string& text)
         {
            clamp(index, had_range, low, text);
         }).with({.key = "highest", .tip = kClampTip}),
      });
   }

   void clamp(int index, bool had_range, const std::string& low, const std::string& high)
   {
      bool has_low = !trimmed(low).empty();
      bool has_high = !trimmed(high).empty();
      json::Array range;

      // The first end that is typed stands for both until the other follows.
      if ((has_low && has_high) || (!had_range && (has_low || has_high)))
      {
         range.add(range_end(has_low ? low : high));
         range.add(range_end(has_high ? high : low));
      }

      set(index, pipelines::kRange, range.empty() ? json::Value() : json::Value(range));
   }

   void set(int index, const std::string& key, const json::Value& value)
   {
      edit_rules("Edit step " + key, [&] { pipelines::set_step(project().ruleset(), pipeline_, index, key, value); });
   }

   RowPart steps_;
   DamagePart calculator_;
   PointsPart points_;
   std::string pipeline_;
   std::string side_ = kCalculator;
};

} // namespace

std::unique_ptr<BattlePanel> pipelines_panel(BattlePage& page)
{
   return std::make_unique<PipelinesPanel>(page);
}

} // namespace jasper::battle_edits::views
