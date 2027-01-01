/// @file
/// The Stats panel.
#include <cctype>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/structure/formulas.h"
#include "battles/structure/stats.h"
#include "collections.h"
#include "pages/battle_page.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kNote =
   "A stat's position is its record and engine index. Exactly one stat is the pool (hit points) and one the order stat "
   "(turn order, escape); at most one is the odds stat (the effect_odds pipeline's user_stat / target_stat). A renamed "
   "stat keeps its old name as its transfer key, so creatures moved between games still match. Stage gives the stat a "
   "stage (its range and table: Structure > Stages).";

/// The keys of the first columns.
const std::vector<std::string>& text_keys()
{
   static const std::vector<std::string> kKeys = {kName, kLabel, stats::kShort, stats::kFormula};
   return kKeys;
}

std::string titled(std::string text)
{
   text.front() = static_cast<char>(std::toupper(static_cast<unsigned char>(text.front())));
   return text;
}

bool has_flag(const StatRow& row, const std::string& flag)
{
   return flag == stats::kPool    ? row.pool
          : flag == stats::kOrder ? row.order
          : flag == stats::kOdds  ? row.odds
          : flag == stats::kStage ? row.stage_index.has_value()
                                  : row.trait;
}

class StatsPanel : public BattlePanel
{
public:
   explicit StatsPanel(BattlePage& page) : BattlePanel(page, "stats", "Stats"), stats_(*this, "stats")
   {
   }

   std::string shown_title() const override
   {
      return page().project() != nullptr ? word("stat", true) : title();
   }

protected:
   Node build(BattleProject& battle) override
   {
      std::vector<StatRow> rows = stats::rows(battle);
      std::vector<std::string> targets = battle.targets();
      std::string budget = names_joined(targets, [&](const std::string& target)
      {
         return message(rows.size(), "/", stats::most({target}), " ", target);
      });
      std::vector<Node> parts = {
         fields::note(kNote),
         nodes::label(message(word("stat", true), " per target: ", budget)),
      };

      for (const std::string& problem : stats::limit_problems(battle, targets))
      {
         parts.push_back(nodes::label(problem, TextStyle::Error));
      }

      parts.push_back(table(battle, rows));
      return fields::page(parts);
   }

private:
   Node table(const BattleProject& battle, const std::vector<StatRow>& rows)
   {
      std::string noun = word("stat");
      std::vector<std::string> formulas = formulas::of_stats(battle);

      for (const StatRow& one : rows)
      {
         if (one.formula && !contains(formulas, *one.formula))
         {
            formulas.push_back(*one.formula);
         }
      }

      Columns columns = {{.title = "Name", .is_text = true}, {.title = "Label", .is_text = true},
                         {.title = "Short", .is_text = true}, {.title = "Formula", .options = formulas}};

      for (const std::string& flag : stats::flags())
      {
         columns.push_back({.title = titled(flag)});
      }

      int transfer = count_of(columns);
      columns.push_back({.title = "Transfer key", .is_text = true, .tip = "The default: the stat's name"});
      columns.push_back({.title = "Stage #"});

      RowActions actions;
      actions.commit = [this, rows, transfer](int row, int column, const std::string& text)
      {
         set(at(rows, row).name, column == transfer ? stats::kTransfer : at(text_keys(), column), trimmed(text));
      };
      actions.tick = [this, rows](int row, int column, bool is_on)
      {
         const std::string& flag = at(stats::flags(), column - count_of(text_keys()));
         edit("Stat " + flag, [&] { stats::set_flag(project(), at(rows, row).name, flag, is_on); });
      };
      actions.add = [this, noun]
      {
         ask_name("Add " + noun, "", [this, noun](const std::string& name)
         {
            edit("Add " + noun, [&] { stats::add(project(), {.name = name}); });
         }, "Name (lower-case)");
      };
      actions.remove = [this, rows, noun](int row)
      {
         edit("Remove " + noun, [&] { stats::remove(project(), at(rows, row).name); });
      };
      actions.move = [this, rows, noun](int row, int by)
      {
         edit("Move " + noun, [&] { stats::move(project(), at(rows, row).name, by); });
      };
      return stats_.node(std::move(columns), mapped(rows, [](const StatRow& one)
      {
         Cells cells = {{one.name}, {one.label}, {one.shorter.value_or("")}, {one.formula.value_or("")}};

         for (const std::string& flag : stats::flags())
         {
            cells.push_back(box(has_flag(one, flag)));
         }

         cells.push_back({one.transfer});
         cells.push_back({one.stage_index ? std::to_string(*one.stage_index) : ""});
         return cells;
      }), actions);
   }

   void set(const std::string& name, const std::string& key, const std::string& text)
   {
      if (key == kName)
      {
         edit("Rename " + word("stat"), [&] { stats::rename(project(), name, text); });
      }
      else if (key == kLabel && text.empty())
      {
         report("A label can't be empty.");
         refresh();
      }
      else
      {
         bool is_usual = text.empty() || (key == stats::kTransfer && text == name);
         edit("Stat " + key, [&]
         {
            stats::set_text(project(), name, key, is_usual ? std::nullopt : std::optional(text));
         });
      }
   }

   RowPart stats_;
};

} // namespace

std::unique_ptr<BattlePanel> stats_panel(BattlePage& page)
{
   return std::make_unique<StatsPanel>(page);
}

} // namespace jasper::battle_edits::views
