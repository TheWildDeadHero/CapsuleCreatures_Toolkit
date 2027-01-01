/// @file
/// The Formulas panel: the ruleset's expressions with the ranges they are held to, and a try of the chosen one.
#include <algorithm>
#include <cstdint>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battle_panels/battle_panel.h"
#include "battle_panels/fields.h"
#include "battle_panels/logic/logic_panels.h"
#include "battle_panels/row_part.h"
#include "battles/expressions.h"
#include "battles/logic/formula_runs.h"
#include "battles/structure/formulas.h"
#include "battles/structure/named_list.h"
#include "collections.h"
#include "compilers/rulesets/ruleset.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

enum Column
{
   kName,
   kExpression,
   kLowest,
   kHighest,
   kAnalysed,
};

constexpr const char* kTitle = "Add named formula";
constexpr const char* kRange = "range";
constexpr const char* kNote =
   "Formulas are integer expressions (see the engine's ruleset_compiler.py). The engine refuses any formula that could "
   "overflow or divide by zero.";
constexpr int64_t kUsualValue = 50;
constexpr Bounds kUsualRange = {0, 9999};

class FormulasPanel : public RulesPanel
{
public:
   explicit FormulasPanel(BattlePage& page)
      : RulesPanel(page, kFormulasPanel, "Formulas"), formulas_(*this, "formulas")
   {
   }

   bool pick(const std::string& name) override
   {
      int at = index_of(formulas::all(project()), name);
      formulas_.pick(std::max(0, at));
      refresh();
      return at >= 0;
   }

protected:
   Node build(BattleProject& battle) override
   {
      std::vector<std::string> names = formulas::all(battle);
      formula_runs::Report made = formula_runs::report(battle);
      std::optional<std::string> wrong = formula_runs::named_in(made.problem, names);
      std::optional<int> row = formulas_.picked(count_of(names));
      std::optional<std::string> now = row ? std::optional(at(names, *row)) : std::nullopt;
      return fields::page({
         fields::note(kNote),
         made.problem ? std::optional(nodes::label("Ruleset: " + *made.problem, TextStyle::Error)) : std::nullopt,
         table(battle, names, made, wrong),
         now ? std::optional(editor(battle, *now, now == wrong ? made.problem : std::nullopt)) : std::nullopt,
         now ? std::optional(trial(battle, *now)) : std::nullopt,
      });
   }

private:
   Node table(const BattleProject& battle, const std::vector<std::string>& names, const formula_runs::Report& made,
              const std::optional<std::string>& wrong)
   {
      Rows rows = mapped(names, [&](const std::string& name)
      {
         bool is_wrong = name == wrong;
         return cells(battle, name, made, is_wrong);
      });
      RowActions actions;
      actions.commit = [this, names](int row, int column, const std::string& text)
      {
         change(at(names, row), column, trimmed(text));
      };
      actions.add_text = "Add named formula...";
      actions.add = [this] { add(); };
      actions.remove = [this, names](int row)
      {
         edit_rules("Remove formula", [&] { formulas::remove(project(), at(names, row)); });
      };
      return formulas_.node({{.title = "Formula"},
                             {.title = "Expression", .is_text = true},
                             {.title = "Lowest", .is_text = true},
                             {.title = "Highest", .is_text = true},
                             {.title = "Analysed range"}},
                            std::move(rows), actions);
   }

   static Cells cells(const BattleProject& battle, const std::string& name, const formula_runs::Report& made,
                      bool is_wrong)
   {
      json::Object given = formulas::entry(battle, name);
      const json::Array* range = given.array(kRange);
      const std::string* expression = given.text(formulas::kExpression);
      auto end = [range](size_t place)
      {
         return range == nullptr ? std::string("0") : range->size() > place ? fields::shown((*range)[place]) : "";
      };
      std::string analysed = is_wrong ? "error (see tool tip)" : "";

      for (const Formula& one : made.formulas)
      {
         if (one.name == name && !is_wrong)
         {
            analysed = one.bounds.text() + (one.clamp_active() ? " clamps" : "");
         }
      }

      std::vector<std::string> texts = {name, expression != nullptr ? *expression : "", end(0), end(1), analysed};
      return mapped(texts, [&](const std::string& text)
      {
         return styled(text, is_wrong ? TextStyle::Error : TextStyle::Normal,
                       is_wrong ? made.problem.value_or("") : "");
      });
   }

   void change(const std::string& name, int column, const std::string& text)
   {
      formulas::Change change;

      if (column == kExpression)
      {
         change.expression = text;
      }
      else if (std::optional<int64_t> value = fields::typed(text))
      {
         (column == kLowest ? change.low : change.high) = value;
      }
      else
      {
         refuse("Ranges are whole numbers.");
         return;
      }

      edit_rules("Formula", [&] { formulas::set(project(), name, change); });
   }

   void add()
   {
      ask_value(kTitle, "Name (a lower-case identifier)", "", [this](const std::string& name)
      {
         // One without arguments is fine, so an empty answer goes on too.
         ask_text(kTitle, "Its arguments, comma separated", "", [this, name](const std::string& arguments)
         {
            edit_rules(kTitle, [&] { formulas::set(project(), name, {.arguments = asked::names(arguments)}); });
         });
      });
   }

   Node editor(const BattleProject& battle, const std::string& name, const std::optional<std::string>& problem)
   {
      ExpressionNames names = expressions::of_formula(battle, name);
      json::Object entry = formulas::entry(battle, name);
      return nodes::column({
         nodes::label(name, TextStyle::Heading),
         fields::expression("Expression", entry.get(formulas::kExpression), [this, name](const std::string& text)
         {
            edit_rules("Formula", [&] { formulas::set(project(), name, {.expression = text}); });
         }, names.words(), problem),
         fields::note(message("Inputs: ", or_none(names.inputs), ". Constants: ", or_none(names.constants),
                              ". Binds from weak to strong: ", expressions::precedence())),
      });
   }

   Node trial(const BattleProject& battle, const std::string& name)
   {
      std::vector<Node> parts = {nodes::label("Try")};
      Values given;

      for (const auto& [input, range] : formula_runs::inputs_of(battle, name))
      {
         Bounds limits = range.value_or(kUsualRange);
         auto known = values_.find(input);
         int64_t value = limits.clamp(known != values_.end() ? known->second : kUsualValue);
         given[input] = value;
         parts.push_back(nodes::number(input, value, limits.low, limits.high, [this, input = input](int64_t number)
         {
            values_[input] = number;
            refresh();
         }));
      }

      parts.push_back(nodes::label(result(battle, name, given)).with({.key = "result"}));
      return fields::row(parts);
   }

   static std::string result(const BattleProject& battle, const std::string& name, const Values& given)
   {
      try
      {
         return message("= ", formula_runs::run(battle, name, given));
      }
      catch (const StudioError& error)
      {
         return error.what();
      }
   }

   RowPart formulas_;
   std::map<std::string, int64_t> values_;   ///< What was tried last, by input.
};

} // namespace

std::unique_ptr<BattlePanel> formulas_panel(BattlePage& page)
{
   return std::make_unique<FormulasPanel>(page);
}

} // namespace jasper::battle_edits::views
