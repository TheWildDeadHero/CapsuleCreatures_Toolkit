/// @file
/// The Resources panel: the pools a battler spends or loses.
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/structure/resources.h"
#include "battles/structure/stats.h"
#include "collections.h"
#include "compilers/battles/resource_checks.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr int kNameColumn = 1;
constexpr int kLabelColumn = 2;
constexpr int kScopeColumn = 3;
constexpr const char* kRefill = "(refill each battle)";
constexpr const char* kNote =
   "Resources are the pools a battler spends or loses, paid in this order. A battler resource has one pool per battler "
   "(its maximum is a stat); a move resource one per move slot (each move states its base field; the maximum is a "
   "named formula of (base, raises), or the base). A persist role keeps the pool in the record between battles; "
   "without one it is refilled at the start of every battle. Exactly one resource faints its battler when empty: the "
   "hit points. Moves pay their cost (Content > Moves; default 1 of every move resource).";

std::string budget_of(const BattleProject& battle, const std::vector<ResourceRow>& rows)
{
   int moves = count_of(kept(rows, &ResourceRow::is_of_moves));
   std::vector<std::string> parts = mapped(battle.targets(), [&](const std::string& target)
   {
      return message(count_of(rows) - moves, "/", resources::most(resources::kBattler, {target}), " battler, ", moves,
                     "/", resources::most(resources::kMove, {target}), " move (", target, ")");
   });
   parts.push_back(message(resources::formula_count(battle), "/", battles::ResourceChecks::kMaxFormulas, " formulas"));
   return join(parts, "; ");
}

class ResourcesPanel : public BattlePanel
{
public:
   explicit ResourcesPanel(BattlePage& page) : BattlePanel(page, "resources", "Resources"), table_(*this, "resources")
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      std::vector<ResourceRow> rows = resources::rows(battle);
      RowActions actions;
      actions.commit = [this, rows](int row, int column, const std::string& text)
      {
         change(at(rows, row).name, column, trimmed(text));
      };
      actions.remove = [this, rows](int row)
      {
         edit("Remove resource", [&] { resources::remove(project(), at(rows, row).name); });
      };
      actions.move = [this, rows](int row, int by)
      {
         edit("Move resource", [&] { resources::move(project(), at(rows, row).name, by); });
      };
      actions.more = [this](std::optional<int>) -> std::vector<Node>
      {
         return {adder(resources::kBattler, "Add battler",
                       "Add a battler resource (one pool per battler; its maximum is a stat)"),
                 adder(resources::kMove, "Add move",
                       "Add a move resource (one pool per move slot; every move gets its base field)")};
      };
      Node table = table_.node(
         {{.title = "#"}, {.title = "Name", .is_text = true}, {.title = "Label", .is_text = true},
          {.title = "Scope", .options = {resources::kBattler, resources::kMove}}, {.title = "Paid by"}},
         mapped(rows, [](const ResourceRow& one)
         {
            return Cells{{std::to_string(one.index)}, {one.name}, {one.label}, {one.scope.value_or("")},
                         {message(one.payers, " move(s)")}};
         }), actions);
      std::optional<int> now = table_.picked(count_of(rows));
      return fields::page({
         fields::note(kNote),
         fields::note(budget_of(battle, rows)),
         table,
         now ? std::optional(form(battle, at(rows, *now))) : std::nullopt,
      });
   }

private:
   Node adder(const std::string& scope, const std::string& label, const std::string& tip)
   {
      return nodes::button(label, [this, scope]
      {
         ask_name(message("Add ", scope, " resource"), "", [this, scope](const std::string& name)
         {
            edit("Add resource", [&] { resources::add(project(), {.name = name, .scope = scope}); });
         }, "Name (lower case)");
      }).with({.tip = tip});
   }

   void change(const std::string& name, int column, const std::string& text)
   {
      switch (column)
      {
      case kNameColumn:
         edit("Rename resource", [&] { resources::rename(project(), name, text); });
         break;

      case kLabelColumn:
         set(name, kLabel, text.empty() ? json::Value() : json::Value(text));
         break;

      case kScopeColumn:
         edit("Resource scope", [&] { resources::set_scope(project(), name, text); });
         break;

      default:
         break;
      }
   }

   void set(const std::string& name, const std::string& key, const json::Value& value)
   {
      edit("Resource " + key, [&] { resources::set(project(), name, key, value); });
   }

   Node form(const BattleProject& battle, const ResourceRow& row)
   {
      std::vector<std::string> formulas = resources::formula_choices(battle);
      std::vector<std::string> roles = resources::role_choices(battle, row.scope, row.name);
      auto put = [this, name = row.name](const char* key)
      {
         return [this, name, key](const std::optional<std::string>& value)
         {
            set(name, key, value ? json::Value(trimmed(*value)) : json::Value());
         };
      };
      std::vector<Node> controls;

      if (row.is_of_moves())
      {
         controls.push_back(fields::text("Base field", row.base_field ? json::Value(*row.base_field) : json::Value(),
                                         put(resources::kBase)));
         controls.push_back(fields::optional_choice("Max formula", formulas, row.max, put(resources::kMax)));
         controls.push_back(fields::optional_choice("Raises", roles, row.raises, put(resources::kRaises)));
      }
      else
      {
         controls.push_back(fields::choice("Stat (max)", stats::names(battle), row.stat, put(resources::kStat)));
      }

      controls.push_back(fields::optional_choice("Persist", roles, row.persist, put(resources::kPersist), kRefill));

      if (!row.is_of_moves())
      {
         controls.push_back(fields::choice("Empty", {resources::kNoEmpty, resources::kFaint}, row.empty,
                                           put(resources::kEmpty)));
      }

      controls.push_back(fields::expression("Regen", row.regen, [this, name = row.name](const std::string& text)
      {
         std::optional<int64_t> number = fields::typed(text);
         set(name, resources::kRegen, text.empty() ? json::Value() : number ? json::Value(*number) : json::Value(text));
      }).with({.tip = message("A whole number from ", resources::kLowestRegen, " to ", resources::kHighestRegen,
                              " (the engine's REGEN_RANGE) or a named formula of (value, max); none: no regen. "
                              "Formulas: ", join(formulas, ", "))}));
      return fields::group(row.label, {fields::row(controls)});
   }

   RowPart table_;
};

} // namespace

std::unique_ptr<BattlePanel> resources_panel(BattlePage& page)
{
   return std::make_unique<ResourcesPanel>(page);
}

} // namespace jasper::battle_edits::views
