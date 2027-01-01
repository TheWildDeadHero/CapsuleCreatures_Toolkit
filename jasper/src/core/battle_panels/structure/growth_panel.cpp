/// @file
/// The Growth & training panel: what transformations and training read.
#include <algorithm>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/structure/named_list.h"
#include "battles/structure/species_fields.h"
#include "battles/structure/stats.h"
#include "battles/structure/transformation.h"
#include "collections.h"
#include "compilers/battles/growth_compiler.h"
#include "compilers/battles/when_scope.h"
#include "pages/battle_page.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kSet = "Set transformation";
constexpr const char* kSetContext = "Set context value";
constexpr const char* kAddContext = "Add context value";
constexpr int kValuesColumn = 2;
constexpr const char* kNote =
   "A species' rules (Content > Species: Transformations, Forms) are expressions over the record, its stats "
   "(stat.NAME), its species' fields (species.NAME), the trigger, the item and the context values below. Training "
   "values are gained for each defeated foe by everyone sharing its experience.";

json::Value or_null(const std::optional<std::string>& text)
{
   return text ? json::Value(*text) : json::Value();
}

/// The rules the species' transformations and forms compile to.
Node rules_table(const BattleProject& battle)
{
   std::vector<std::vector<std::string>> rows;
   std::shared_ptr<const battles::BattleInfo> compiled = battle.compile().battle;

   if (compiled != nullptr)
   {
      const std::vector<std::string>& triggers = battles::WhenScope::triggers();

      for (const battles::GrowthRule& rule : compiled->growth_rules.rules)
      {
         std::vector<std::string> on;

         for (size_t bit = 0; bit < triggers.size(); bit++)
         {
            if ((rule.triggers >> bit & 1) != 0)
            {
               on.push_back(triggers[bit]);
            }
         }

         rows.push_back({std::to_string(rows.size()), rule.owner, rule.expr, join(on, ", "),
                         names_joined(rule.tree.used_inputs(), [](const std::string& one) { return one; })});
      }
   }

   return nodes::table({"#", "Rule", "When", "Looked at on", "Reads"}, rows);
}

class GrowthPanel : public BattlePanel
{
public:
   explicit GrowthPanel(BattlePage& page)
      : BattlePanel(page, "growth_training", "Growth & training"), contexts_(*this, "contexts")
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      return fields::page({
         fields::note(kNote),
         transformations(battle),
         context_values(battle),
         training(battle),
         nodes::label("Rules"),
         rules_table(battle).with({.key = "rules"}),
      });
   }

private:
   Node transformations(const BattleProject& battle)
   {
      const json::Object& given = transformation::section(battle);
      std::vector<std::string> cancel = given.texts(transformation::kCancel);
      std::vector<Node> stops = {nodes::label("Player may stop")};

      for (const std::string& trigger : transformation::cancellable())
      {
         stops.push_back(nodes::check(trigger, contains(cancel, trigger), [this, trigger, cancel](bool is_on)
         {
            edit(kSet, [&]
            {
               transformation::set_cancel(project(), kept(transformation::cancellable(), [&](const std::string& one)
               {
                  return one == trigger ? is_on : contains(cancel, one);
               }));
            });
         }));
      }

      return fields::group("Transformation", {
         fields::row(stops),
         fields::expression("Blocked while", given.get(transformation::kBlocked), [this](const std::string& text)
         {
            edit(kSet, [&] { transformation::set_blocked(project(), text); });
         }).with({.tip = "Empty: never (e.g. held_item == still_stone && trigger != item_use)"}),
         nodes::check("A transformed creature learns its new species' moves of its level",
                      transformation::learns(battle), [this](bool is_on)
         {
            edit(kSet, [&] { transformation::set_learn(project(), is_on); });
         }),
         nodes::row({fields::optional_choice("Form role", transformation::form_role_choices(battle),
                                             text_in(given, transformation::kFormRole),
                                             [this](const std::optional<std::string>& role)
         {
            edit(kSet, [&] { transformation::set_form_role(project(), role); });
         })}),
      });
   }

   Node context_values(const BattleProject& battle)
   {
      std::vector<ContextRow> rows = transformation::contexts(battle);
      RowActions actions;
      actions.commit = [this, rows](int row, int column, const std::string& text)
      {
         change(at(rows, row).name, column, trimmed(text));
      };
      actions.add = [this] { add_context(); };
      actions.remove = [this, rows](int row)
      {
         edit("Remove context value", [&] { transformation::remove_context(project(), at(rows, row).name); });
      };
      return fields::group("Context values", {contexts_.node(
         {{.title = "#"}, {.title = "Name"}, {.title = "Values (or range lo,hi)", .is_text = true},
          {.title = "Default", .is_text = true}, {.title = "From"}, {.title = "Read by"}},
         mapped(rows, [](const ContextRow& one)
         {
            bool is_named = one.usual >= 0 && one.usual < count_of(one.values);
            return Cells{{std::to_string(one.index)},
                         {one.name},
                         {one.values.empty() ? message(one.low, ",", one.high) : join(one.values, ", ")},
                         {is_named ? at(one.values, static_cast<int>(one.usual)) : std::to_string(one.usual)},
                         {one.is_clock ? "the clock" : "the game"},
                         {one.readers.empty() ? "-" : join(one.readers, ", ")}};
         }), actions)});
   }

   void add_context()
   {
      ask_name(kAddContext, "", [this](const std::string& name)
      {
         ask_value(kAddContext, "Value names, comma separated (empty: a number)", "",
                   [this, name](const std::string& values)
         {
            edit(kAddContext, [&]
            {
               transformation::add_context(project(), {.name = name, .values = asked::names(values)});
            });
         });
      }, "Name (a lower-case identifier)");
   }

   void change(const std::string& name, int column, const std::string& text)
   {
      if (column != kValuesColumn)
      {
         std::optional<int64_t> number = fields::typed(text);
         set_context(name, transformation::kDefault,
                     number ? json::Value(*number) : text.empty() ? json::Value() : json::Value(text));
         return;
      }

      std::vector<std::string> parts = asked::names(text);
      json::Array range;

      for (const std::string& part : parts)
      {
         if (std::optional<int64_t> number = fields::typed(part))
         {
            range.add(*number);
         }
      }

      if (!parts.empty() && range.size() == parts.size())
      {
         set_context(name, transformation::kRange, range);
         return;
      }

      std::optional<std::string> warning = transformation::value_moves(project(), name, join(parts, ","));
      ask_first("Context values", warning ? std::optional(*warning + "\n\nChange them anyway?") : std::nullopt,
                "Change",
                [this, name, parts]
      {
         set_context(name, transformation::kValues,
                     parts.empty() ? json::Value() : json::Value(json::Array::of(parts)));
      });
   }

   void set_context(const std::string& name, const std::string& part, const json::Value& value)
   {
      edit(kSetContext, [&] { transformation::set_context(project(), name, part, value); });
   }

   Node training(const BattleProject& battle)
   {
      std::optional<json::Object> given = transformation::training(battle);
      return fields::group("Training", {
         nodes::check("Training values", given.has_value(), [this](bool is_on) { turn_training(is_on); }),
         given ? std::optional(training_form(battle, *given)) : std::nullopt,
      });
   }

   void turn_training(bool is_on)
   {
      if (!is_on)
      {
         edit("Training off", [&] { transformation::disable_training(project()); });
         return;
      }

      std::vector<std::string> formulas = transformation::gain_formulas(project());

      if (formulas.empty())
      {
         refuse(message("training: the ruleset has no formula taking (",
                        join(battles::GrowthCompiler::gain_arguments(), ", "), ") (Logic > Rules)"));
         return;
      }

      edit("Training on", [&] { transformation::enable_training(project(), formulas.front()); });
   }

   Node training_form(const BattleProject& battle, const json::Object& given)
   {
      std::vector<std::string> stats = stats::names(battle);
      std::vector<std::string> species_numbers = species_fields::names(battle);
      int64_t most = transformation::stat_cap_max(battle);
      std::optional<std::string> gain = text_in(given, transformation::kGain);
      const json::Object* yields = given.child(transformation::kYields);
      auto give = [this](const char* part)
      {
         return [this, part](const auto& value)
         {
            edit("Set training", [&] { transformation::set_training(project(), part, json::Value(value)); });
         };
      };
      return nodes::column({
         fields::row({
            fields::choice("Gain per foe", transformation::gain_formulas(battle), gain, give(transformation::kGain)),
            nodes::label("(" + join(battles::GrowthCompiler::gain_arguments(), ", ") + ")"),
            nodes::button("Formula", [this, gain] { page().open_formula(gain.value_or("")); })
               .with({.tip = "Show the formula on Logic > Rules", .enabled = gain.has_value()}),
         }),
         fields::row({
            nodes::number("Most of one stat", given.integer(transformation::kStatCap, 0), 0, most,
                          give(transformation::kStatCap)),
            nodes::number("Most in all", given.integer(transformation::kTotalCap, 0), 0, most * count_of(stats),
                          give(transformation::kTotalCap)),
            fields::optional_choice("Gain point", transformation::training_points(battle),
                                    text_in(given, transformation::kPoint),
                                    [give](const std::optional<std::string>& point)
            {
               give(transformation::kPoint)(or_null(point));
            }),
         }),
         nodes::label("Yields"),
         fields::row(mapped(stats, [&](const std::string& stat)
         {
            return fields::optional_choice(stat, species_numbers,
                                           yields != nullptr ? text_in(*yields, stat) : std::nullopt,
                                           [this, stat](const std::optional<std::string>& field)
            {
               edit("Training yield", [&] { transformation::set_yield(project(), stat, field); });
            });
         })),
      });
   }

   RowPart contexts_;
};

} // namespace

std::unique_ptr<BattlePanel> growth_panel(BattlePage& page)
{
   return std::make_unique<GrowthPanel>(page);
}

} // namespace jasper::battle_edits::views
