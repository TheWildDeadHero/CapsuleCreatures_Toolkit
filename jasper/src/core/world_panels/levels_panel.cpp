/// @file
/// See levels_panel.h.
#include "world_panels/levels_panel.h"

#include "compilers/movement_rules.h"
#include "json/json_text.h"
#include "text.h"
#include "world_edits/level_edits.h"
#include "worlds/map_format.h"

namespace jasper
{

namespace
{

/// Widths in characters.
constexpr float kNumberWidth = 4;
constexpr float kNameWidth = 18;
constexpr float kWrittenWidth = 24;
constexpr float kMetWidth = 34;
constexpr float kChoiceWidth = 14;

/// The columns that can be changed, by their place.
enum Column
{
   kName = 1,
   kMeets = 2,
   kOnArrive = 4,
   kPriority = 5,
};

std::string written(const json::Value& value)
{
   return value.text() != nullptr ? *value.text() : json::format_flat(value);
}

} // namespace

Node LevelsPanel::view()
{
   bool is_default = level_edits::are_default(data());
   TextStyle style = is_default ? TextStyle::Muted : TextStyle::Normal;
   std::vector<std::string> priorities;

   for (int priority = 0; priority <= kMaxPriority; priority++)
   {
      priorities.push_back(std::to_string(priority));
   }

   TableNode table;
   table.columns = {{"#", false, {}, kNumberWidth}, {"Name", true, {}, kNameWidth},
                    {"Meets (as written)", true, {}, kWrittenWidth}, {"Meets", false, {}, kMetWidth},
                    {"On arrive", false, {Elevation::kTake, Elevation::kKeep}, kChoiceWidth},
                    {"Sprite priority", false, priorities, kChoiceWidth}};
   table.selected = selected_;

   for (const level_edits::Row& level : level_edits::rows(data()))
   {
      std::vector<std::string> met;

      for (int other : level.met)
      {
         met.push_back(std::to_string(other));
      }

      table.rows.push_back({{to_text(table.rows.size()), style}, {level.name, style}, {written(level.meets), style},
                            {join(met, ", "), style}, {level.on_arrive, style}, {to_text(level.priority), style}});
   }

   table.select = [this](int row)
   {
      selected_ = row;
      refresh();
   };
   table.commit = [this](int row, int column, const std::string& text) { set(row, column, text); };

   std::optional<std::string> problem = level_edits::problem(data());

   return nodes::column({
      nodes::label("A cell's elevation is one of 16 levels. Movers on two levels meet when either level names the "
                   "other (\"all\": every level; \"same\": only itself; or a list such as 1, bridge). Arriving on a "
                   "\"keep\" level keeps the mover's own level (bridges).", TextStyle::Muted),
      nodes::label(is_default ? "The engine's default rule (the world has no levels of its own)."
                              : "The world's own levels."),
      Node{std::move(table)}.with({.key = kTable, .fills = true}),
      nodes::row({
         nodes::button("Engine default", [this]
         {
            change("Default levels", [](json::Object& data) { data.remove(level_edits::kKey); });
         }).with({.tip = "The engine's default rule (0 meets all, 15 meets all and keeps, the rest themselves)",
                  .enabled = !is_default}),
      }),
      problem ? std::optional(nodes::label(*problem, TextStyle::Error)) : std::nullopt,
   }).with({.fills = true});
}

void LevelsPanel::set(int level, int column, const std::string& text)
{
   switch (column)
   {
   case kName:
      change("Rename level", [&](json::Object& data) { level_edits::rename(data, level, text); });
      break;

   case kMeets:
      change("Level", [&](json::Object& data)
      {
         level_edits::set(data, level, "meets", level_edits::typed_meets(text));
      });
      break;

   case kOnArrive:
      change("Level", [&](json::Object& data) { level_edits::set(data, level, "on_arrive", text); });
      break;

   case kPriority:
      change("Level", [&](json::Object& data) { level_edits::set(data, level, "priority", std::stoi(text)); });
      break;

   default:
      break;
   }
}

} // namespace jasper
