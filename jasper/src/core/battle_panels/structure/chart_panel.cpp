/// @file
/// The Tiers & Chart panel: how types meet.
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/chart_grid.h"
#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/structure/chart.h"
#include "collections.h"
#include "compilers/battles/chart_compiler.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kFirstNeutral = "(the first x1 tier)";
constexpr const char* kNote =
   "A tier scales (Q8 factor, 256 = x1) or is decisive (zero: no effect; ko). The first decisive tier of a defender's "
   "types ends the matchup; the scaling ones combine as the combine mode says (exponent needs powers of two).";

enum Column
{
   kNameColumn,
   kKindColumn,
   kQ8Column,
   kFactorColumn,
   kExponentColumn,
   kMessageColumn,
   kShadeColumn,
};

class ChartPanel : public BattlePanel
{
public:
   explicit ChartPanel(BattlePage& page)
      : BattlePanel(page, "chart", "Tiers & Chart"), tiers_(*this, "tiers"), chart_(*this)
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      return nodes::split(false, {
         fields::page({fields::note(kNote), table(battle), options(battle)}),
         nodes::column({fields::note("Matchups: rows attack, columns defend."), chart_.node(battle)})
            .with({.fills = true}),
      }).with({.fills = true});
   }

private:
   Node table(const BattleProject& battle)
   {
      std::vector<TierRow> rows = chart::tiers(battle);
      std::vector<std::string> messages = {fields::kNone};
      append(messages, chart::message_keys(battle));
      std::vector<std::string> kinds = {chart::kScale};
      append(kinds, chart::decisive_kinds());

      RowActions actions;
      actions.commit = [this, rows](int row, int column, const std::string& text)
      {
         change(at(rows, row).name.value_or(""), column, trimmed(text));
      };
      actions.add = [this]
      {
         ask_name("Add tier", "", [this](const std::string& name)
         {
            edit("Add tier", [&] { chart::add_tier(project(), {.name = name}); });
         });
      };
      actions.remove = [this, rows](int row) { remove(at(rows, row)); };
      actions.move = [this, rows](int row, int by)
      {
         edit("Move tier", [&] { chart::move_tier(project(), at(rows, row).name.value_or(""), by); });
      };
      return tiers_.node(
         {{.title = "Name", .is_text = true}, {.title = "Kind", .options = kinds}, {.title = "Q8", .is_text = true},
          {.title = "Factor"}, {.title = "Exponent"}, {.title = "Message", .options = messages},
          {.title = "Shade", .is_text = true}, {.title = "Cells"}, {.title = "Default"}},
         mapped(rows, [](const TierRow& one)
         {
            bool scales = one.kind == chart::kScale;
            TableNode::Cell shade = {one.shade.value_or("")};
            shade.back = ChartGrid::shade_of(one);
            shade.tip = one.shade ? "" : "The default shade (type #rrggbb to choose one)";
            return Cells{{one.name.value_or("")},
                         {one.kind},
                         fixed(one.q8 ? std::to_string(*one.q8) : "", !scales),
                         {one.factor() ? "x" + fields::shown(*one.factor()) : ""},
                         {one.exponent ? std::to_string(*one.exponent) : ""},
                         fixed(one.message.value_or(fields::kNone), scales),
                         shade,
                         {std::to_string(one.uses)},
                         {one.is_default ? "yes" : ""}};
         }), actions);
   }

   void change(const std::string& name, int column, const std::string& text)
   {
      auto unless = [&](const char* none) { return text == none ? std::nullopt : std::optional(text); };

      switch (column)
      {
      case kNameColumn:
         edit("Rename tier", [&] { chart::rename_tier(project(), name, text); });
         break;

      case kKindColumn:
         edit("Tier decisive", [&] { chart::set_decisive(project(), name, unless(chart::kScale)); });
         break;

      case kQ8Column:
         if (std::optional<int64_t> q8 = fields::typed(text))
         {
            edit("Tier q8", [&] { chart::set_q8(project(), name, *q8); });
         }
         else
         {
            refuse("Q8 is a whole number (256 = x1).");
         }

         break;

      case kMessageColumn:
         edit("Tier message", [&] { chart::set_tier_message(project(), name, unless(fields::kNone)); });
         break;

      case kShadeColumn:
         edit("Tier shade", [&] { chart::set_shade(project(), name, unless("")); });
         break;

      default:
         break;
      }
   }

   void remove(const TierRow& tier)
   {
      std::string name = tier.name.value_or("");

      if (tier.uses == 0 && !tier.is_default)
      {
         edit("Remove tier", [&] { chart::remove_tier(project(), name); });
         return;
      }

      ask_one("Remove tier", message("Cells naming ", name, " take"), without(chart::tier_names(project()), {name}),
              [this, name](const std::string& other)
      {
         edit("Remove tier", [&] { chart::remove_tier(project(), name, other); });
      });
   }

   Node options(const BattleProject& battle)
   {
      ChartOptions now = chart::options(battle);
      std::vector<std::string> messages = chart::message_keys(battle);
      std::string types = word("type", true);
      auto give = [this](const char* key)
      {
         return [this, key](const auto& value) { set(key, value); };
      };
      auto give_name = [this](const char* key)
      {
         return [this, key](const std::optional<std::string>& name)
         {
            set(key, name ? json::Value(*name) : json::Value());
         };
      };
      return fields::row({
         fields::choice("Combine", battles::chart_compiler::combine_modes(), now.combine, give(chart::kCombine)),
         fields::optional_choice("Default tier", chart::tier_names(battle),
                                 now.is_default_given ? now.usual : std::nullopt, give_name(chart::kDefault),
                                 kFirstNeutral),
         fields::optional_choice("Above x1 says", messages, now.above, give_name(chart::kAbove)),
         fields::optional_choice("Below x1 says", messages, now.below, give_name(chart::kBelow)),
         nodes::number(types + " per species", now.types_per_species, 1, chart::kMaxTypes,
                       give(chart::kTypesPerSpecies)),
         nodes::number("Added " + types, now.added_types, 0, chart::kMaxTypes, give(chart::kAddedTypes)),
      });
   }

   void set(const std::string& key, const json::Value& value)
   {
      edit("Chart setting", [&] { chart::set_option(project(), key, value); });
   }

   RowPart tiers_;
   ChartGrid chart_;
};

} // namespace

std::unique_ptr<BattlePanel> chart_panel(BattlePage& page)
{
   return std::make_unique<ChartPanel>(page);
}

} // namespace jasper::battle_edits::views
