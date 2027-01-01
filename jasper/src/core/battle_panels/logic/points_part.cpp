/// @file
/// See points_part.h.
#include "battle_panels/logic/points_part.h"

#include <optional>
#include <utility>
#include <vector>

#include "battle_panels/fields.h"
#include "battles/pipelines.h"
#include "battles/structure/named_list.h"
#include "collections.h"
#include "compilers/rulesets/pipeline_contracts.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

enum Column
{
   kPoint,
   kHolder,
   kSources,
   kLowest,
   kHighest,
   kUsers,
};

constexpr const char* kUsualHolder = "user";

std::string move_type_note()
{
   return message(pipeline_contracts::kMoveTypePoint, ": ", pipelines::kMoveTypeNote);
}

} // namespace

json::Value range_end(const std::string& text)
{
   std::optional<int64_t> number = fields::typed(text);
   return number ? json::Value(*number) : json::Value(trimmed(text));
}

PointsPart::PointsPart(BattlePanel& panel) : panel_(panel), rows_(panel, "points")
{
}

Node PointsPart::node(const BattleProject& battle)
{
   std::vector<std::string> names = pipelines::point_names(battle.ruleset());
   RowActions actions;
   actions.commit = [this, names](int row, int column, const std::string& text)
   {
      change(at(names, row), column, text);
   };
   actions.add_text = "Add point...";
   actions.add = [this]
   {
      panel_.ask_name("Add point", "", [this](const std::string& name)
      {
         panel_.edit_rules("Add point", [&] { pipelines::add_point(panel_.project().ruleset(), name); });
      }, "Name (lower-case)");
   };
   actions.remove = [this, names](int row)
   {
      panel_.edit_rules("Remove point", [&] { pipelines::remove_point(panel_.project(), at(names, row)); });
   };
   return nodes::column({
      fields::note(message("Sources run in the order listed, then their handlers; the point's range clamps its result "
                           "once at the end. Hover over Users to see what uses a point. Reserved point names (declare "
                           "one to use it) - ", move_type_note())),
      rows_.node({{.title = "Point"},
                  {.title = "Holder", .options = pipeline_contracts::holders()},
                  {.title = "Sources (in order)", .is_text = true,
                   .tip = "One of: " + join(pipelines::point_sources(), ", ")},
                  {.title = "Lowest", .is_text = true},
                  {.title = "Highest", .is_text = true},
                  {.title = "Users"}},
                 mapped(names, [&battle](const std::string& name) { return cells(battle, name); }), actions),
   });
}

Cells PointsPart::cells(const BattleProject& battle, const std::string& name)
{
   json::Object point = pipelines::point(battle.ruleset(), name);
   const json::Array* range = point.array(pipelines::kRange);
   std::vector<std::string> users = pipelines::point_users(battle, name);
   auto end = [range](size_t place)
   {
      return range != nullptr && range->size() > place ? fields::shown((*range)[place]) : "";
   };
   return {
      {.text = name, .tip = name == pipeline_contracts::kMoveTypePoint ? move_type_note() : ""},
      {.text = point.text_or(pipelines::kHolder, kUsualHolder)},
      {.text = join(point.texts(pipelines::kSources), ", ")},
      {.text = end(0)},
      {.text = end(1)},
      {.text = std::to_string(users.size()), .tip = users.empty() ? "Nothing uses this point" : join(users, "\n")},
   };
}

void PointsPart::change(const std::string& name, int column, const std::string& text) const
{
   Document& ruleset = panel_.project().ruleset();

   if (column == kHolder)
   {
      panel_.edit_rules("Point holder", [&] { pipelines::set_holder(ruleset, name, text); });
   }
   else if (column == kSources)
   {
      panel_.edit_rules("Point sources", [&] { pipelines::set_sources(ruleset, name, asked::names(text)); });
   }
   else if (trimmed(text).empty())
   {
      panel_.refuse("A point's range needs both ends.");
   }
   else
   {
      const json::Array* range = pipelines::point(ruleset, name).array(pipelines::kRange);
      auto end = [range](size_t place)
      {
         return range != nullptr && range->size() > place ? (*range)[place] : json::Value(int64_t{0});
      };
      json::Array made;
      made.add(column == kLowest ? range_end(text) : end(0));
      made.add(column == kHighest ? range_end(text) : end(1));
      panel_.edit_rules("Point range", [&] { pipelines::set_range(ruleset, name, made); });
   }
}

} // namespace jasper::battle_edits::views
