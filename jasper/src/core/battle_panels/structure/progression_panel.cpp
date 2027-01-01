/// @file
/// The Progression panel: learning, experience and what a new record holds.
#include <algorithm>
#include <map>
#include <memory>
#include <optional>
#include <set>
#include <string>
#include <vector>

#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battle_panels/structure/record_values.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/battle_kinds.h"
#include "battles/expressions.h"
#include "battles/structure/generation.h"
#include "battles/structure/record.h"
#include "collections.h"
#include "compilers/battles/generation_compiler.h"
#include "compilers/battles/record_layout.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kUsualOrder = "(engine default)";
constexpr const char* kDefaultTip = "engine default (the manifest leaves it out)";
constexpr int kMaxElement = UINT8_MAX;

std::string choice_title(const std::string& key)
{
   return key == generation::kOnFull         ? "No free move slot"
          : key == generation::kDefaultMoves ? "Starting moves"
          : key == generation::kShare        ? "Shared by"
          : key == generation::kReceivers    ? "Received by"
          : key == generation::kOutsider     ? "Outsider bonus"
                                             : key;
}

std::string way_text(const GenerationRow& row)
{
   if (row.way == generation::kRandom)
   {
      return message("random [", fields::shown(row.low), ", ", fields::shown(row.high), "]",
                     row.order ? " " + *row.order : "");
   }

   if (row.way == generation::kConstant)
   {
      return "constant " + fields::shown(row.value);
   }

   if (row.way == generation::kDerived)
   {
      return message("derived ", row.expression.value_or(""),
                     row.range ? " in " + json::repr(json::Value(*row.range)) : "");
   }

   return "?";
}

std::string draws_text(const GenerationRow& row)
{
   if (row.draws == 0)
   {
      return "no draw";
   }

   int first = row.first.value_or(0);
   std::string text = row.draws == 1 ? message("draw ", first) : message("draws ", first, "-", first + row.draws - 1);
   return text + (row.is_species ? " (when the species has two passives)" : "");
}

class ProgressionPanel : public BattlePanel
{
public:
   explicit ProgressionPanel(BattlePage& page)
      : BattlePanel(page, "progression", "Progression"), entries_(*this, "generation")
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      std::vector<std::string> targets = battle.targets();
      std::vector<GenerationRow> rows = generation::rows(battle);
      bool is_usual = generation::is_default(battle);
      Node table = entry_table(battle, rows, is_usual);
      std::optional<int> now = entries_.picked(count_of(rows));
      return fields::page({
         policy(battle, generation::kLearn, "Learning moves"),
         policy(battle, generation::kExperience, "Experience"),
         fields::group("Record (also on the Record page)", {fields::row({
            nodes::number("Creatures per " + word("party"), record::party_size(battle), 1,
                          record::max_party_size(targets), [this, targets](int64_t value)
            {
               edit("Party size", [&] { record::set_party_size(project(), value, targets); });
            }),
            nodes::number("Move slots", record::move_slots(battle), 1, battles::layout_compiler::kMaxMoveSlots,
                          [this](int64_t value)
            {
               edit("Move slots", [&] { record::set_move_slots(project(), value); });
            }),
         })}),
         nodes::label("Generation of a new record, in random-draw order:"),
         fields::note(is_usual ? "engine default (the manifest has no generation list)"
                               : message(rows.size(), "/", battles::generation_compiler::kMaxEntries, " entries")),
         table,
         now ? std::optional(form(battle, at(rows, *now))) : std::nullopt,
      });
   }

private:
   Node policy(const BattleProject& battle, const std::string& part, const std::string& heading)
   {
      std::vector<Node> controls;

      for (const auto& [key, options] : generation::choices())
      {
         if (!key.starts_with(part + "."))
         {
            continue;
         }

         auto [value, is_usual] = generation::choice(battle, key);
         controls.push_back(fields::choice(choice_title(key), options, value,
                                           [this, choice_key = key](const std::string& name)
         {
            edit("Progression", [&] { generation::set_choice(project(), choice_key, name); });
         }).with({.tip = is_usual ? kDefaultTip : ""}));
      }

      std::optional<std::string> problem = generation::problem_of(battle, part);
      return fields::group(heading, {
         fields::row(controls),
         problem ? std::optional(nodes::label(*problem, TextStyle::Error)) : std::nullopt,
      });
   }

   Node entry_table(const BattleProject& battle, const std::vector<GenerationRow>& rows, bool is_usual)
   {
      TextStyle style = is_usual ? TextStyle::Muted : TextStyle::Normal;
      std::optional<int> now = entries_.picked(count_of(rows));
      std::optional<int> after = now ? std::optional(*now + 1) : std::nullopt;
      RowActions actions;
      actions.add = [this, after, roles = generation::role_choices(battle)]
      {
         ask_one("Add generation entry", "Role", roles, [this, after](const std::string& role)
         {
            edit("Add generation entry", [&] { generation::add(project(), role, generation::kRandom, after); });
         });
      };
      actions.remove = [this](int row)
      {
         edit("Remove generation entry", [&] { generation::remove(project(), row); });
      };
      actions.move = [this](int row, int by)
      {
         edit("Move generation entry", [&] { generation::move_to(project(), row, row + by); });
      };
      actions.more = [this](std::optional<int>)
      {
         return std::vector<Node>{nodes::button("Engine default", [this]
         {
            edit("Engine generation", [&] { generation::reset(project()); });
         }).with({.tip = "The engine's generation list"})};
      };
      return entries_.node(
         {{.title = "#"}, {.title = "Role"}, {.title = "Fills it with"}, {.title = "Random draws"}, {.title = "Kind"},
          {.title = "Problem"}},
         mapped(rows, [style](const GenerationRow& one)
         {
            return Cells{styled(std::to_string(one.index), style), styled(one.role.value_or("?"), style),
                         styled(way_text(one), style), styled(draws_text(one), style),
                         styled(one.kind.value_or(""), style), styled(one.problem.value_or(""), TextStyle::Error)};
         }), actions);
   }

   Node form(const BattleProject& battle, const GenerationRow& row)
   {
      int place = row.index;
      std::optional<Node> way;

      if (row.way == generation::kRandom)
      {
         way = random(row);
      }
      else if (row.way == generation::kConstant)
      {
         const int64_t* value = row.value.integer();
         way = nodes::row({nodes::number("Constant", value != nullptr ? *value : 0, 0, UINT32_MAX,
                                         [this, place](int64_t wanted)
         {
            edit("Generation constant", [&] { generation::set_constant(project(), place, wanted); });
         })});
      }
      else if (row.way == generation::kDerived)
      {
         way = derived(battle, row);
      }

      return fields::group("Selected entry", {
         fields::row({
            fields::choice("Role", generation::role_choices(battle), row.role, [this, place](const std::string& role)
            {
               edit("Generation role", [&] { generation::set_role(project(), place, role); });
            }),
            fields::choice("Fills it with", generation::ways(), row.way, [this, place](const std::string& wanted)
            {
               edit("Generation way", [&] { generation::set_way(project(), place, wanted); });
            }),
         }),
         way,
      });
   }

   Node random(const GenerationRow& row)
   {
      std::string low = fields::shown(row.low);
      std::string high = fields::shown(row.high);
      std::vector<std::string> orders = mapped(battles::generation_compiler::wide_orders(),
                                               [](const auto& one) { return one.first; });
      auto set = [this, place = row.index](const std::string& from, const std::string& to)
      {
         edit("Generation range", [&] { generation::set_random(project(), place, trimmed(from), trimmed(to)); });
      };
      return fields::row({
         nodes::text("Random range", low, [set, high](const std::string& text) { set(text, high); }),
         nodes::text("to", high, [set, low](const std::string& text) { set(low, text); }),
         fields::optional_choice("Draw order", orders, row.order,
                                 [this, place = row.index](const std::optional<std::string>& order)
         {
            edit("Generation draw order", [&] { generation::set_order(project(), place, order); });
         }, kUsualOrder)
            .with({.tip = message("Which half of a wide range is drawn first (default ", orders.front(), ")"),
                   .enabled = row.is_wide}),
      });
   }

   Node derived(const BattleProject& battle, const GenerationRow& row)
   {
      ExpressionNames names = generation::derived_names(battle);
      std::string range =
         row.range ? names_joined(*row.range, [](const json::Value& one) { return fields::shown(one); }) : "";
      auto set = [this, place = row.index](const std::string& text, const std::optional<json::Array>& wanted)
      {
         edit("Generation expression", [&] { generation::set_derived(project(), place, text, wanted); });
      };
      return nodes::column({
         fields::expression("Derived", row.expression ? json::Value(*row.expression) : json::Value(),
                            [set, kept_range = row.range](const std::string& text) { set(text, kept_range); },
                            names.words(), row.problem),
         nodes::text("Derived range", range,
                     [this, set, expression = row.expression.value_or("")](const std::string& text)
         {
            std::optional<std::optional<json::Array>> wanted = range_of(text);

            if (wanted)
            {
               set(expression, *wanted);
            }
            else
            {
               refuse("The range is two whole numbers (or empty: the role's values).");
            }
         }).with({.tip = "Two whole numbers; empty: the role's values"}),
         fields::note(message("Reads: ", join(names.inputs, ", "), ". Constants: ", join(names.constants, ", "))),
         preview(battle, row.index, names),
      });
   }

   /// A typed range: nothing for the role's own, and nothing at all when it isn't a range.
   static std::optional<std::optional<json::Array>> range_of(const std::string& text)
   {
      constexpr int kEnds = 2;
      json::Array ends;

      for (const std::string& part : split(replaced(text, ",", " "), ' '))
      {
         std::optional<int64_t> number = fields::typed(part);

         if (number)
         {
            ends.add(*number);
         }
         else if (!trimmed(part).empty())
         {
            return std::nullopt;
         }
      }

      if (count_of(ends) == 0)
      {
         return std::optional<json::Array>();
      }

      return count_of(ends) == kEnds ? std::optional(std::optional(ends)) : std::nullopt;
   }

   Node preview(const BattleProject& battle, int place, const ExpressionNames& names)
   {
      std::vector<std::string> all = battle.names(battle_kinds::kSpecies);
      species_ = species_ && contains(all, *species_) ? species_ : std::nullopt;
      std::vector<std::string> shown = without(names.inputs, {battles::generation_compiler::kElement});
      std::map<std::string, int64_t> values;
      std::vector<std::string> usual;

      for (const auto& [name, value] : generation::species_values(battle, species_))
      {
         values.emplace(name, value);
         usual.push_back(name);
      }

      for (const auto& [name, value] : inputs_)
      {
         values[name] = value;
      }

      std::map<std::string, int64_t> given;

      for (const std::string& name : shown)
      {
         given.emplace(name, values.contains(name) ? values.at(name) : 0);
      }

      std::string result;

      try
      {
         result = message("= ", generation::preview(battle, place, given, element_, species_));
      }
      catch (const StudioError& error)
      {
         result = error.what();
      }

      TableNode table = {};
      table.columns = {{.title = "Input"}, {.title = "Value", .is_text = true}};
      table.rows =
         mapped(shown, [&](const std::string& name) { return Cells{{name}, {std::to_string(given.at(name))}}; });
      table.commit = [this, shown](int row, int, const std::string& text)
      {
         inputs_[at(shown, row)] = RecordValues::number_of(text).value_or(0);
         refresh();
      };
      return fields::group("Preview (derived entries: rules::derive())", {
         fields::row({
            fields::optional_choice("Species", all, species_, [this, usual](const std::optional<std::string>& name)
            {
               species_ = name;

               for (const std::string& key : usual)
               {
                  inputs_.erase(key);
               }

               refresh();
            }),
            nodes::number("Element", element_, 0, kMaxElement, [this](int64_t value)
            {
               element_ = static_cast<int>(value);
               refresh();
            }),
         }),
         Node{std::move(table)}.with({.key = "inputs"}),
         nodes::label(result).with({.key = "result"}),
      });
   }

   RowPart entries_;
   std::map<std::string, int64_t> inputs_;   ///< What was typed for the preview.
   std::optional<std::string> species_;
   int element_ = 0;
};

} // namespace

std::unique_ptr<BattlePanel> progression_panel(BattlePage& page)
{
   return std::make_unique<ProgressionPanel>(page);
}

} // namespace jasper::battle_edits::views
