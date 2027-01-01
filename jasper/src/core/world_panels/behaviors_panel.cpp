/// @file
/// See behaviors_panel.h.
#include "world_panels/behaviors_panel.h"

#include <algorithm>

#include "compilers/movement_rules.h"
#include "text.h"
#include "world_edits/mode_edits.h"
#include "worlds/direction.h"

namespace jasper
{

namespace
{

/// A width in characters and a height in lines.
constexpr float kListWidth = 34;
constexpr float kPassableHeight = 10;

} // namespace

Node BehaviorsPanel::view()
{
   std::vector<behavior_edits::Row> rows = behavior_edits::rows(data());
   auto behavior = std::ranges::find(rows, selected_, &behavior_edits::Row::name);

   if (behavior == rows.end())
   {
      behavior = rows.begin();
   }

   bool is_any = behavior != rows.end();
   selected_ = is_any ? behavior->name : "";

   ListNode list;
   list.selected = selected_;
   list.select = [this](const std::string& id)
   {
      selected_ = id;
      refresh();
   };

   for (size_t i = 0; i < rows.size(); i++)
   {
      list.entries.push_back({.id = rows[i].name, .text = message(i, " ", rows[i].name)});
   }

   Node behaviors = nodes::column({
      nodes::label("Behaviors (index: the cells' behavior)"),
      Node{std::move(list)}.with({.key = kBehaviors, .fills = true}),
      nodes::row({nodes::button("Add...", [this] { add(); })
                     .with({.tip = "A new behavior, entered by every mode"})}),
   });

   Node chosen = nodes::column({
      is_any ? std::optional(form(*behavior)) : std::nullopt,
      nodes::label("Maps name behaviors in their behavior dictionaries.", TextStyle::Muted),
   });

   return nodes::split(true, {behaviors.with({.width = kListWidth}), nodes::scroll(chosen).with({.fills = true})})
      .with({.fills = true});
}

Node BehaviorsPanel::wall_checks(const behavior_edits::Row& behavior)
{
   std::vector<Node> checks = {nodes::label("Walls")};

   for (const std::string& side : direction::names())
   {
      auto set_wall = [this, name = behavior.name, walls = behavior.walls, side](bool is_on)
      {
         std::vector<std::string> sides = direction::names();
         std::erase_if(sides, [&](const std::string& one) { return one == side ? !is_on : !contains(walls, one); });
         change("Behavior walls", [&](json::Object& data) { behavior_edits::set_walls(data, name, sides); });
      };

      checks.push_back(nodes::check(side, contains(behavior.walls, side), set_wall)
                          .with({.key = "wall " + side,
                                 .tip = message("A step leaving the cell ", side, ", or entering it from ", side,
                                                ", is blocked")}));
   }

   return nodes::row(std::move(checks));
}

Node BehaviorsPanel::form(const behavior_edits::Row& behavior)
{
   std::vector<std::string> directions = direction::names();
   std::vector<std::string> kinds(Behavior::kKinds.begin(), Behavior::kKinds.end());
   std::string direction = behavior.direction.value_or(directions.front());

   return nodes::column({
      nodes::check("Solid (nothing enters)", behavior.is_solid, [this](bool is_on)
      {
         change("Behavior", [&](json::Object& data) { behavior_edits::set_solid(data, selected_, is_on); });
      }),
      nodes::choice("Does", kinds, behavior.kind, [this, direction](const std::string& kind)
      {
         set_kind(kind, direction);
      }).with({.tip = "slide: keeps the walker going until blocked; ledge: jumped over moving its direction (whatever "
                      "the cell's own collision), a wall otherwise; push: a forced step; counter: A facing it talks to "
                      "the object beyond"}),
      nodes::choice("Direction", directions, direction, [this, kind = behavior.kind](const std::string& chosen)
      {
         set_kind(kind, chosen);
      }).with({.enabled = behavior.direction.has_value()}),
      wall_checks(behavior),
      nodes::check("Entered by every movement mode", !behavior.passable, [this](bool is_on)
      {
         set_passable(is_on ? std::nullopt : std::optional(mode_edits::names(data())));
      }),
      behavior.passable ? std::optional(passable_list(*behavior.passable)) : std::nullopt,
   });
}

Node BehaviorsPanel::passable_list(const std::vector<std::string>& passable)
{
   ListNode list;

   for (const std::string& mode : mode_edits::names(data()))
   {
      list.entries.push_back({.id = mode, .text = mode, .ticked = contains(passable, mode)});
   }

   list.tick = [this, passable](const std::string& changed, bool is_on)
   {
      std::vector<std::string> modes = mode_edits::names(data());
      std::erase_if(modes, [&](const std::string& mode)
      {
         return mode == changed ? !is_on : !contains(passable, mode);
      });
      set_passable(modes);
   };

   return Node{std::move(list)}.with({.key = kPassable, .height = kPassableHeight});
}

void BehaviorsPanel::set_kind(const std::string& kind, const std::string& direction)
{
   change("Behavior", [&](json::Object& data) { behavior_edits::set_kind(data, selected_, kind, direction); });
}

void BehaviorsPanel::set_passable(const std::optional<std::vector<std::string>>& modes)
{
   change("Behavior", [&](json::Object& data) { behavior_edits::set_passable(data, selected_, modes); });
}

void BehaviorsPanel::add()
{
   ask_text("Add behavior", "Name:", "", [this](const std::string& name)
   {
      if (!name.empty() && change("Add behavior", [&](json::Object& data) { behavior_edits::add(data, name); }))
      {
         selected_ = name;
         refresh();
      }
   });
}

} // namespace jasper
