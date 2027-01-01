/// @file
/// The Stages panel: the steps a stat goes up and down.
#include <algorithm>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/structure/stages.h"
#include "battles/structure/stats.h"
#include "collections.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kNote =
   "A stage's place is its index. Effect code names it (stage target atk -1); its label is the in-game text. A table "
   "holds one entry per stage value from the lowest (multipliers num/den, odds n/m for the crit stage); a formula is a "
   "named ruleset formula of (value, stage); neither scales by x1.";
constexpr const char* kNoFormula = "The ruleset has no named formula of two arguments (value, stage).";
constexpr int64_t kPreviewValue = 100;

enum Column
{
   kNameColumn = 1,
   kLabelColumn,
   kKindColumn,
   kStatColumn,
   kLowestColumn,
   kHighestColumn,
   kModeColumn,
   kFormulaColumn,
};

Cells cells_of(const StageRow& one)
{
   return {
      {std::to_string(one.index)},
      {one.name.value_or("")},
      styled(one.label.value_or(""), one.is_labelled ? TextStyle::Normal : TextStyle::Muted,
             one.is_labelled ? "" : "The default: the stat's label, else the name (type one to set it)"),
      {one.kind.value_or("")},
      fixed(one.stat.value_or(""), one.kind != stages::kStat),
      {one.range ? std::to_string(one.range->first) : ""},
      {one.range ? std::to_string(one.range->second) : ""},
      {one.mode},
      fixed(one.formula.value_or(fields::kNone), one.kind == stages::kCrit),
   };
}

/// The stats that can have a stage.
std::vector<std::string> staged_stats(const BattleProject& battle)
{
   return mapped(kept(stats::rows(battle), [](const StatRow& one) { return !one.pool; }), &StatRow::name);
}

class StagesPanel : public BattlePanel
{
public:
   explicit StagesPanel(BattlePage& page)
      : BattlePanel(page, "stages", "Stages"), stages_(*this, "stages"), entries_(*this, "stage entries")
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      std::vector<StageRow> rows = stages::rows(battle);
      std::vector<std::string> targets = battle.targets();
      std::string budget = names_joined(targets, [&](const std::string& target)
      {
         return message(rows.size(), "/", stages::most({target}), " ", target);
      });
      bool is_over = std::any_of(targets.begin(), targets.end(), [&](const std::string& target)
      {
         return count_of(rows) > stages::most({target});
      });
      Node table = stage_table(battle, rows);
      std::optional<int> now = stages_.picked(count_of(rows));
      return fields::page({
         fields::note(kNote),
         fields::note_or_error("Stages per target: " + budget, is_over),
         table,
         now ? entry_table(battle, at(rows, *now)) : nodes::label("No stage selected."),
      });
   }

private:
   Node stage_table(const BattleProject& battle, const std::vector<StageRow>& rows)
   {
      std::vector<std::string> formulas = {fields::kNone};
      append(formulas, stages::formula_choices(battle));
      RowActions actions;
      actions.commit = [this, rows](int row, int column, const std::string& text)
      {
         change(at(rows, row), column, trimmed(text));
      };
      actions.add = [this]
      {
         ask_one("Add stage", "Kind", {stages::kStat, stages::kCrit}, [this](const std::string& kind) { add(kind); });
      };
      actions.remove = [this, rows](int row)
      {
         edit("Remove stage", [&] { stages::remove(project(), at(rows, row).name.value_or("")); });
      };
      actions.move = [this, rows](int row, int by)
      {
         edit("Move stage", [&] { stages::move(project(), at(rows, row).name.value_or(""), by); });
      };
      return stages_.node(
         {{.title = "#"}, {.title = "Name", .is_text = true}, {.title = "Label", .is_text = true}, {.title = "Kind"},
          {.title = "Stat", .options = staged_stats(battle)}, {.title = "Lowest", .is_text = true},
          {.title = "Highest", .is_text = true}, {.title = "Scales by", .options = stages::modes()},
          {.title = "Formula", .options = formulas}},
         mapped(rows, cells_of), actions);
   }

   void add(const std::string& kind)
   {
      if (kind != stages::kStat)
      {
         edit("Add stage", [&] { stages::add(project(), {.kind = kind}); });
         return;
      }

      std::vector<std::string> taken = mapped(stages::rows(project()),
                                              [](const StageRow& one) { return one.stat.value_or(""); });
      std::vector<std::string> free = without(staged_stats(project()), taken);

      if (free.empty())
      {
         report("Every stat but the pool stat has a stage already.");
         return;
      }

      ask_one("Add stage", "Stat", free, [this, kind](const std::string& stat)
      {
         edit("Add stage", [&] { stages::add(project(), {.kind = kind, .stat = stat}); });
      });
   }

   void change(const StageRow& one, int column, const std::string& text)
   {
      std::string name = one.name.value_or("");

      switch (column)
      {
      case kNameColumn:
         edit("Rename stage", [&] { stages::rename(project(), name, text); });
         break;

      case kLabelColumn:
         edit("Stage label", [&]
         {
            stages::set_label(project(), name, text.empty() ? std::nullopt : std::optional(text));
         });
         break;

      case kStatColumn:
         edit("Stage stat", [&] { stages::set_stat(project(), name, text); });
         break;

      case kLowestColumn:
      case kHighestColumn:
         change_range(one, column == kLowestColumn, text);
         break;

      case kModeColumn:
         set_mode(name, text, stages::formula_choices(project()));
         break;

      case kFormulaColumn:
         set_mode(name, text == fields::kNone ? stages::kNone : stages::kFormula, {text});
         break;

      default:
         break;
      }
   }

   void change_range(const StageRow& one, bool is_lowest, const std::string& text)
   {
      std::optional<int64_t> value = fields::typed(text);

      if (!value)
      {
         refuse("A stage's range is whole numbers.");
         return;
      }

      auto [low, high] = one.range.value_or(std::pair<int64_t, int64_t>(0, 0));
      (is_lowest ? low : high) = *value;
      edit("Stage range", [&, from = low, to = high]
      {
         stages::set_range(project(), one.name.value_or(""), from, to);
      });
   }

   void set_mode(const std::string& name, const std::string& mode, const std::vector<std::string>& formulas)
   {
      bool is_formula = mode == stages::kFormula;

      if (is_formula && formulas.empty())
      {
         refuse(kNoFormula);
         return;
      }

      edit("Stage scaling", [&]
      {
         stages::set_mode(project(), name, mode, is_formula ? std::optional(formulas.front()) : std::nullopt);
      });
   }

   Node entry_table(const BattleProject& battle, const StageRow& one)
   {
      std::string name = one.name.value_or("");

      if (!one.range)
      {
         return nodes::label(name + " has no range.");
      }

      std::string text = message(name, ": entries per stage value, and what the engine makes of ",
                                 one.kind == stages::kCrit ? "odds" : message("a value of ", kPreviewValue));
      std::map<int64_t, StagePreview> results;

      try
      {
         for (const StagePreview& row : stages::preview(battle, name, kPreviewValue))
         {
            results.emplace(row.stage, row);
         }
      }
      catch (const StudioError& error)
      {
         text += message(" (no results while the data does not compile: ", error.what(), ")");
      }

      int64_t low = one.range->first;
      Rows rows;

      for (int64_t stage = low; stage <= one.range->second; stage++)
      {
         size_t place = static_cast<size_t>(stage - low);
         std::string entry = one.table && place < one.table->size() ? stages::entry_text((*one.table)[place]) : "x1";
         auto found = results.find(stage);
         rows.push_back({{stage > 0 ? message("+", stage) : std::to_string(stage)},
                         fixed(entry, one.mode == stages::kFormula,
                               one.mode == stages::kTable
                                  ? "" : "Typing an entry gives the stage a table (x1 elsewhere)"),
                         {found == results.end() ? "" : found->second.how},
                         {found == results.end() ? "" : found->second.result}});
      }

      RowActions actions;
      actions.commit = [this, name, low](int row, int, const std::string& entry)
      {
         edit("Stage table", [&] { stages::set_entry(project(), name, low + row, trimmed(entry)); });
      };
      return nodes::column({
         nodes::label(text),
         entries_.node({{.title = "Stage"}, {.title = "Entry", .is_text = true}, {.title = "Means"},
                        {.title = "Result"}}, std::move(rows), actions),
      });
   }

   RowPart stages_;
   RowPart entries_;
};

} // namespace

std::unique_ptr<BattlePanel> stages_panel(BattlePage& page)
{
   return std::make_unique<StagesPanel>(page);
}

} // namespace jasper::battle_edits::views
