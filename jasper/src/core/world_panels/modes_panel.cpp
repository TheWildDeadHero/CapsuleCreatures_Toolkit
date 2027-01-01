/// @file
/// See modes_panel.h.
#include "world_panels/modes_panel.h"

#include <algorithm>

#include "compilers/movement_rules.h"
#include "json/json_text.h"
#include "text.h"
#include "world_edits/level_edits.h"

namespace jasper
{

namespace
{

/// A width in characters and a height in lines.
constexpr float kListWidth = 34;
constexpr float kPassableHeight = 10;

} // namespace

Node ModesPanel::view()
{
   std::vector<mode_edits::Row> rows = mode_edits::rows(data());
   auto found = std::ranges::find(rows, selected_, &mode_edits::Row::name);
   auto index = static_cast<size_t>(found != rows.end() ? found - rows.begin() : 0);
   selected_ = index < rows.size() ? rows[index].name : "";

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

   bool can_move = index > 0;
   std::optional<std::string> problem = level_edits::problem(data());

   Node modes = nodes::column({
      nodes::label("Class 0 is on foot; scripts switch with `vehicle NAME;`.", TextStyle::Muted),
      Node{std::move(list)}.with({.key = kModes, .fills = true}),
      nodes::row({nodes::button("Add...", [this] { add(); }),
                  nodes::button("Rename...", [this] { rename(); }).with({.enabled = !rows.empty()}),
                  nodes::button("Remove", [this] { remove(); }).with({.enabled = can_move})}),
      nodes::row({nodes::button("Up", [this] { move(-1); })
                     .with({.tip = "Lower class number (class 0 stays on foot)", .enabled = index > 1}),
                  nodes::button("Down", [this] { move(1); })
                     .with({.tip = "Higher class number", .enabled = can_move && index + 1 < rows.size()})}),
   });

   Node chosen = nodes::column({
      index < rows.size() ? std::optional(form(rows[index], index == 0)) : std::nullopt,
      problem ? std::optional(nodes::label(*problem, TextStyle::Error)) : std::nullopt,
   });

   return nodes::split(true, {modes.with({.width = kListWidth}), nodes::scroll(chosen).with({.fills = true})})
      .with({.fills = true});
}

Node ModesPanel::speed_choice(const std::string& label, const char* field, int64_t value)
{
   std::vector<std::string> speeds;

   for (int speed : VehicleClass::kSpeeds)
   {
      speeds.push_back(std::to_string(speed));
   }

   return nodes::choice(label, speeds, std::to_string(value), [this, field](const std::string& speed)
   {
      set(field, std::stoi(speed));
   });
}

Node ModesPanel::default_off(const std::string& label, const char* field, bool value)
{
   return nodes::check(label, value, [this, field](bool is_on) { set(field, is_on ? json::Value(true) : nullptr); });
}

Node ModesPanel::form(const mode_edits::Row& mode, bool is_foot)
{
   auto set_number = [this](const char* field)
   {
      return [this, field](int64_t number) { set(field, number == 0 ? json::Value() : json::Value(number)); };
   };

   return nodes::column({
      speed_choice("Walk speed (pixels per frame)", mode_edits::kWalk, mode.walk),
      speed_choice("Run speed (pixels per frame)", mode_edits::kRun, mode.run),
      nodes::check("May run", mode.can_run, [this](bool is_on)
      {
         set(mode_edits::kCanRun, is_on ? json::Value() : json::Value(false));
      }),
      default_off("Steps back onto land on foot (dismount)", mode_edits::kDismount, mode.dismounts)
         .with({.enabled = !is_foot}),
      nodes::number("Turn in place (frames, 0: the field's own)", mode.turn_frames, 0, VehicleClass::kMaxTurnFrames,
                    set_number(mode_edits::kTurnFrames)),
      default_off("Bumps into what blocks it (walks in place)", mode_edits::kBumps, mode.bumps),
      default_off("Keeps moving into another held direction (no turn first)", mode_edits::kKeepsMoving,
                  mode.keeps_moving),
      nodes::number("First animation", mode.first_animation, 0, VehicleClass::kMaxFirstAnimation,
                    set_number(mode_edits::kFirstAnimation))
         .with({.tip = message("The sprite animation its set starts at, a multiple of ",
                               VehicleClass::kAnimationSet)}),
      nodes::check("Enters every behavior that lets it in", !mode.passable, [this, enters = mode.enters](bool is_on)
      {
         set(mode_edits::kPassable, is_on ? json::Value() : json::Value(json::Array::of(enters)));
      }),
      mode.passable ? std::optional(passable_list(*mode.passable)) : std::nullopt,
      nodes::label("Enters: " + (mode.enters.empty() ? "nothing" : join(mode.enters, ", "))),
   });
}

Node ModesPanel::passable_list(const std::vector<std::string>& passable)
{
   ListNode list;

   for (const std::string& name : mode_edits::behaviors(data()))
   {
      list.entries.push_back({.id = name, .text = name, .ticked = contains(passable, name)});
   }

   list.tick = [this, passable](const std::string& changed, bool is_on)
   {
      std::vector<std::string> names = mode_edits::behaviors(data());
      std::erase_if(names, [&](const std::string& name)
      {
         return name == changed ? !is_on : !contains(passable, name);
      });
      set(mode_edits::kPassable, json::Array::of(names));
   };

   return Node{std::move(list)}.with({.key = kPassable, .height = kPassableHeight});
}

// -- changing ---------------------------------------------------------------------------------------------------------

void ModesPanel::set(const char* field, const json::Value& value)
{
   change("Mode", [&](json::Object& data) { mode_edits::set(data, selected_, field, value); });
}

void ModesPanel::add()
{
   ask_text("Add movement mode", "Name:", "", [this](const std::string& name)
   {
      if (change("Add mode", [&](json::Object& data) { mode_edits::add(data, name); }))
      {
         selected_ = name;
         refresh();
      }
   });
}

void ModesPanel::with_scripts(const std::string& name, const std::string& action, std::function<void()> then)
{
   std::vector<std::string> uses = mode_edits::script_uses(world().file().path(), name);

   if (uses.empty())
   {
      then();
      return;
   }

   confirm("Movement mode", message("The game's scripts name ", json::repr(name), ":\n", join(uses, "\n"),
                                    "\n\nThey are not rewritten. Go ahead?"), action, std::move(then));
}

void ModesPanel::rename()
{
   ask_text("Rename movement mode", "New name:", selected_, [this, old = selected_](const std::string& name)
   {
      with_scripts(old, "Rename", [this, old, name]
      {
         if (change("Rename mode", [&](json::Object& data) { mode_edits::rename(data, old, name); }))
         {
            selected_ = name;
            refresh();
         }
      });
   });
}

void ModesPanel::remove()
{
   with_scripts(selected_, "Remove", [this, name = selected_]
   {
      change("Remove mode", [&](json::Object& data) { mode_edits::remove(data, name); });
   });
}

void ModesPanel::move(int delta)
{
   change("Move mode", [&](json::Object& data) { mode_edits::move(data, selected_, delta); });
}

} // namespace jasper
