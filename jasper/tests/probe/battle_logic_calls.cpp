/// @file
/// What is said about a battle's effect logic, and its changes, for comparisons.
#include "battle_steps.h"
#include "battles/logic/logic_catalog.h"
#include "battles/logic/logic_check.h"
#include "battles/logic/logic_names.h"
#include "battles/logic/logic_owners.h"
#include "battles/logic/logic_parts.h"
#include "battles/logic/logic_tree.h"
#include "battles/logic/statement_fields.h"
#include "battles/logic/statement_palette.h"
#include "calls.h"
#include "compilers/effects/effect_formatter.h"
#include "errors.h"

#include <algorithm>

namespace jasper::probe
{

using namespace battle_edits;

namespace
{

constexpr const char* kBody = "body";

json::Value optional_text(const std::optional<std::string>& text)
{
   return text ? json::Value(*text) : json::Value();
}

json::Value shown_range(const std::optional<Bounds>& range)
{
   return range ? json::Value(json::Array{range->low, range->high}) : json::Value();
}

json::Array budgets(const BattleProject& project, const std::string& owner)
{
   std::vector<HandlerBudget> needed = *logic_check::budgets(project, owner);
   json::Array rows;

   for (const HandlerBudget& one : needed)
   {
      rows.add(json::Array{one.index, one.stack, one.events, one.events_limit, one.draws, one.yields, one.asks,
                           one.locals});
   }

   return rows;
}

/// The statements of a block and of the blocks inside them, with their fields.
void add_body(const BattleProject& project, const json::Object& tree, const NodePath& path, const json::Array* body,
              json::Array& shown)
{
   if (body == nullptr)
   {
      return;
   }

   for (size_t i = 0; i < body->size(); i++)
   {
      const json::Object& statement = *(*body)[i].object();
      NodePath at = path.then(static_cast<int>(i));
      json::Array fields;

      for (const StatementField& field : statement_fields::of(statement))
      {
         bool is_value = field.kind == StatementField::Kind::Expression && statement.contains(field.name);
         fields.add(json::Array{field.name, field.is_optional, field.list, json::Array::of(field.choices),
                                statement_fields::text_of(statement, field),
                                is_value ? shown_range(logic_check::range(project, tree, at.then(field.name)))
                                         : json::Value()});
      }

      shown.add(json::Array{at.text(), effects::statement_head(statement), std::move(fields)});

      for (const std::string& key : statement_fields::blocks_of(statement))
      {
         add_body(project, tree, at.then(key), statement.array(key), shown);
      }
   }
}

json::Value change(json::Object& tree, const json::Array& step)
{
   constexpr size_t kPath = 1;
   constexpr size_t kValue = 2;
   constexpr size_t kPlace = 3;
   std::string what = *step[0].text();
   NodePath path = NodePath::of(*step[kPath].text());
   std::string text = step[kValue].text() != nullptr ? *step[kValue].text() : std::string();
   std::optional<int> place;

   if (const int64_t* number = step[kPlace].integer())
   {
      place = static_cast<int>(*number);
   }

   if (what == "insert")
   {
      return logic_tree::insert(tree, path, place, logic_parts::statement(text));
   }

   if (what == "delete")
   {
      logic_tree::remove(tree, path);
   }
   else if (what == "move")
   {
      return logic_tree::move(tree, path, *place);
   }
   else if (what == "into")
   {
      return logic_tree::move_to(tree, path, NodePath::of(text), place).text();
   }
   else if (what == "expression")
   {
      logic_tree::set_expression(tree, path, text);
   }
   else if (const json::Object* statement = logic_tree::node_at(tree, path).object())
   {
      std::vector<StatementField> fields = statement_fields::of(*statement);

      if (!fields.empty())
      {
         statement_fields::set(tree, path, fields[static_cast<size_t>(*place) % fields.size()], text);
      }
   }

   return {};
}

} // namespace

json::Value check_logic(const json::Object& request)
{
   std::unique_ptr<BattleProject> project = opened_battle(request);

   for (const auto& [file, text] : *request.child("texts"))
   {
      logic_owners::write(project->effect_source(file), *text.text(), "Edit logic text");
   }

   const std::vector<LogicProblem>& problems = logic_check::problems(*project);
   json::Array told;

   for (const LogicProblem& one : problems)
   {
      told.add(one.text());
   }

   json::Value needed;

   if (std::none_of(problems.begin(), problems.end(), [](const LogicProblem& one) { return one.is_error; }))
   {
      json::Object owners;

      for (const OwnerRow& one : logic_owners::all(*project))
      {
         owners.set(one.id(), budgets(*project, one.id()));
      }

      needed = std::move(owners);
   }

   return json::Object{{"problems", std::move(told)}, {"budgets", std::move(needed)}};
}

json::Value list_logic(const json::Object& request)
{
   std::unique_ptr<BattleProject> project = opened_battle(request);
   json::Array hooks;
   json::Array points;
   json::Array functions;
   json::Array reads;
   json::Array palette;

   for (const HookChoice& one : logic_catalog::hooks())
   {
      hooks.add(json::Array{one.hook->name, one.is_phase(), one.can_repeat(), one.text()});
   }

   for (const PointChoice& one : logic_catalog::points(*project))
   {
      points.add(json::Array{one.name, one.text()});
   }

   for (const FunctionChoice& one : logic_catalog::functions())
   {
      functions.add(json::Array{one.name, one.least, one.most, one.signature, one.text,
                                logic_catalog::call(one.name, one.most)});
   }

   NameLists names = logic_names::lists(*project);

   for (const ReadSubject& one : logic_catalog::subjects())
   {
      json::Array fields;

      for (const auto& [name, read] : *one.fields)
      {
         fields.add(json::Array{name, read.kind, read.argument.empty() ? json::Value() : json::Value(read.argument),
                                json::Array::of(logic_catalog::arguments(names, read.argument))});
      }

      reads.add(json::Array{one.name, std::move(fields)});
   }

   for (const StatementTemplate& one : statement_palette::all(*project))
   {
      palette.add(json::Array{one.group, one.label, optional_text(one.text)});
   }

   return json::Object{{"hooks", std::move(hooks)}, {"points", std::move(points)},
                       {"functions", std::move(functions)}, {"reads", std::move(reads)},
                       {"palette", std::move(palette)},
                       {"words", json::Array::of(logic_catalog::words(*project))}};
}

json::Value show_logic_owner(const json::Object& request)
{
   std::unique_ptr<BattleProject> project = opened_battle(request);
   json::Object tree = logic_owners::tree_of(*project, *request.text("owner"));
   const json::Array& handlers = *tree.array("handlers");
   json::Array shown;

   for (size_t i = 0; i < handlers.size(); i++)
   {
      const json::Object* handler = handlers[i].object();

      if (handler == nullptr)
      {
         continue;
      }

      NodePath path = {"handlers", static_cast<int>(i)};
      shown.add(json::Array{path.text(), effects::handler_head(*handler)});

      if (handler->contains("when"))
      {
         shown.add(shown_range(logic_check::range(*project, tree, path.then("when"))));
      }

      add_body(*project, tree, path.then(kBody), handler->array(kBody), shown);
   }

   return shown;
}

json::Value edit_logic(const json::Object& request)
{
   std::unique_ptr<BattleProject> project = opened_battle(request);
   json::Object tree = logic_owners::tree_of(*project, *request.text("owner"));
   json::Array told;

   for (const json::Value& step : *request.array("steps"))
   {
      try
      {
         told.add(change(tree, *step.array()));
      }
      catch (const DocumentError& error)
      {
         told.add(error.what());
      }
   }

   return json::Object{{"told", std::move(told)}, {"tree", std::move(tree)}};
}

} // namespace jasper::probe
