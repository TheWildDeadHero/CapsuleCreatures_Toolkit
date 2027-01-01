/// @file
/// See events_panel.h.
#include "world_panels/events_panel.h"

#include <algorithm>
#include <cctype>

#include "compilers/world_tree.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"
#include "world_edits/door_edits.h"
#include "worlds/direction.h"

namespace jasper
{

namespace
{

/// @name Sizes, in characters and lines
///@{
constexpr float kWorldWidth = 40;
constexpr float kEventWidth = 12;
constexpr float kCellWidth = 10;
constexpr float kHooksHeight = 6;
constexpr float kFormHeight = 18;
///@}

constexpr const char* kOwnArea = "its own area";
constexpr const char* kWorldDefault = "(world default)";
constexpr const char* kNewPeriod = "16";

std::string capitalized(std::string word)
{
   word.front() = static_cast<char>(std::toupper(static_cast<unsigned char>(word.front())));
   return word;
}

template <typename Names>
std::vector<std::string> texts_of(const Names& names)
{
   return {names.begin(), names.end()};
}

/// Names with an entry before them.
std::vector<std::string> with_first(const std::string& first, std::vector<std::string> names)
{
   names.insert(names.begin(), first);
   return names;
}

} // namespace

EventsPanel::EventsPanel(World& world, WorldScripts& scripts, EventSelection& selection, EventCheck& check)
   : MapPanel(world),
     scripts_(scripts),
     selection_(selection),
     check_(check)
{
}

Node EventsPanel::view()
{
   settle_map();
   Document* shown = map();
   std::optional<Row> chosen = shown != nullptr ? selection_.find(map_name(), shown->data()) : std::nullopt;
   cell_ = chosen ? event_edits::cell_of(chosen->event).value_or(cell_) : cell_;

   Node events = nodes::column({map_row(), list(chosen), buttons(chosen)});
   Node details = nodes::column({
      chosen ? form(*chosen) : nodes::label("No event is chosen.", TextStyle::Muted),
      problems_view(),
   });
   Node map_pane = nodes::split(false, {events.with({.fills = true}),
                                        nodes::scroll(details).with({.height = kFormHeight})});

   return nodes::split(true, {map_pane.with({.fills = true}),
                              nodes::scroll(world_view()).with({.width = kWorldWidth})}).with({.fills = true});
}

Node EventsPanel::problems_view()
{
   std::vector<std::string> shown = map_name().empty() ? std::vector<std::string>() : std::vector{map_name()};
   return problem_list(event_edits::problems(world(), check_.error(), scripts_.names().waiting, shown),
                       "No event problems.");
}

// -- the map ----------------------------------------------------------------------------------------------------------

Node EventsPanel::map_row()
{
   Document* shown = map();
   bool has_map = shown != nullptr;
   std::string name = map_name();
   std::string area = has_map ? event_edits::area(shown->data(), name) : name;
   std::vector<std::string> others = world().map_names();
   std::erase(others, name);
   const bool* is_lenient = has_map ? shown->data().get(event_edits::kUnpainted).flag() : nullptr;

   return nodes::row({
      map_choice(),
      follow_check(),
      nodes::choice("Area", with_first(kOwnArea, others), area == name ? kOwnArea : area,
                    [this, name](const std::string& picked)
      {
         change_map("Set area", [&](json::Object& map)
         {
            event_edits::set_area(map, name, picked == kOwnArea ? std::nullopt : std::optional(picked));
         });
      }).with({.tip = "The outdoor map whose area this map is in: leaving the area clears its area flags and "
                      "variables. Interiors name their town; outdoor maps are their own area.", .enabled = has_map}),
      nodes::check("Events on unpainted cells", is_lenient != nullptr && *is_lenient, [this](bool is_on)
      {
         change_map("Unpainted events", [&](json::Object& map) { event_edits::set_unpainted(map, is_on); });
      }).with({.tip = "Lets this map's warps, triggers and objects stand on unpainted cells, and warps land on them "
                      "(for imported maps; the walker never steps onto such a cell by itself)", .enabled = has_map}),
   });
}

Node EventsPanel::list(const std::optional<Row>& chosen)
{
   Document* shown = map();
   std::vector<Row> rows = shown != nullptr ? event_edits::rows(shown->data()) : std::vector<Row>();

   TableNode table;
   table.columns = {{.title = "Event", .width = kEventWidth}, {.title = "Cell", .width = kCellWidth}, {"What"}};

   for (size_t i = 0; i < rows.size(); i++)
   {
      const Row& row = rows[i];
      std::optional<Cell> cell = event_edits::cell_of(row.event);
      table.rows.push_back({{message(event_edits::word(row.kind), " ", row.index)},
                            {cell ? message(cell->x, ",", cell->y) : "?"},
                            {event_edits::describe(row.kind, row.event)}});

      if (chosen && row.kind == chosen->kind && row.index == chosen->index)
      {
         table.selected = static_cast<int>(i);
      }
   }

   table.select = [this, rows](int index)
   {
      if (index >= 0)
      {
         const Row& row = rows.at(static_cast<size_t>(index));
         choose(row.kind, row.index, event_edits::cell_of(row.event));
      }
   };

   return Node{std::move(table)}.with({.key = kEvents, .fills = true});
}

void EventsPanel::choose(EventKind kind, int index, std::optional<Cell> cell)
{
   selection_.choose(map_name(), kind, index, cell);
   refresh();
}

Node EventsPanel::buttons(const std::optional<Row>& chosen)
{
   std::vector<Node> buttons;

   for (EventKind kind : event_edits::kKinds)
   {
      std::string word = event_edits::word(kind);
      buttons.push_back(nodes::button("Add " + word, [this, kind] { add(kind); })
                           .with({.tip = message("A new ", word, " at the chosen event's cell (the Events tool of the "
                                                 "Map tab places one where you click)"),
                                  .enabled = map() != nullptr}));
   }

   buttons.push_back(nodes::button("Remove", [this, chosen] { remove(*chosen); })
                        .with({.key = kRemove,
                               .tip = "The warps after a removed one get new numbers, also where this map's warps name "
                                      "them",
                               .enabled = chosen.has_value()}));
   return nodes::row(std::move(buttons));
}

void EventsPanel::add(EventKind kind)
{
   Cell place = cell_;
   int index = 0;

   if (change_map("Add " + event_edits::word(kind), [&](json::Object& map)
   {
      index = event_edits::add(map, kind, place);
   }))
   {
      choose(kind, index, place);
   }
}

void EventsPanel::remove(const Row& chosen)
{
   change_map("Remove " + event_edits::word(chosen.kind), [&](json::Object&)
   {
      event_edits::remove(world(), map_name(), chosen.kind, chosen.index);
   });
}

// -- the form ---------------------------------------------------------------------------------------------------------

void EventsPanel::set(const Row& row, const json::Object& fields)
{
   bool is_other = std::ranges::any_of(fields, [&](const json::Object::Entry& field)
   {
      // An event without a level is on any.
      json::Value missing = field.first == "elevation" ? json::Value(0) : json::Value();
      return row.event.get(field.first, missing) != field.second;
   });

   if (is_other)
   {
      change_map("Change " + event_edits::word(row.kind), [&](json::Object& map)
      {
         event_edits::set(map, row.kind, row.index, fields);
      });
   }
}

void EventsPanel::move(const Row& row, Cell cell)
{
   if (cell == cell_)
   {
      return;
   }

   if (change_map("Move " + event_edits::word(row.kind), [&](json::Object& map)
   {
      event_edits::move(map, row.kind, row.index, cell);
   }))
   {
      choose(row.kind, row.index, cell);
   }
}

Node EventsPanel::name_field(const Row& row, const std::string& label, const char* key,
                             const std::vector<std::string>& offered)
{
   return nodes::text_or_pick(label, row.event.text_or(key, ""), offered, [this, row, key](const std::string& text)
   {
      std::string name = trimmed(text);
      set(row, {{key, name.empty() ? json::Value() : json::Value(name)}});
   });
}

Node EventsPanel::choice_field(const Row& row, const std::string& label, const char* key,
                               std::vector<std::string> options)
{
   std::string none = options.front();
   return nodes::choice(label, options, row.event.text_or(key, none), [this, row, key, none](const std::string& picked)
   {
      set(row, {{key, picked == none ? json::Value() : json::Value(picked)}});
   });
}

Node EventsPanel::form(const Row& chosen)
{
   auto move_x = [this, chosen](int64_t x) { move(chosen, {static_cast<int>(x), cell_.y}); };
   auto move_y = [this, chosen](int64_t y) { move(chosen, {cell_.x, static_cast<int>(y)}); };

   std::vector<Node> fields = {
      nodes::row({nodes::number("x", cell_.x, event_format::kLeastCell, event_format::kMostCell, move_x),
                  nodes::number("y", cell_.y, event_format::kLeastCell, event_format::kMostCell, move_y)}),
      nodes::number("Level (0: any)", chosen.event.integer("elevation", 0), 0, event_format::kMaxElevation,
                    [this, chosen](int64_t level) { set(chosen, {{"elevation", level}}); }),
   };

   std::vector<Node> own = chosen.kind == EventKind::Warp      ? warp_fields(chosen)
                           : chosen.kind == EventKind::Trigger ? trigger_fields(chosen)
                                                               : sign_fields(chosen);
   fields.insert(fields.end(), own.begin(), own.end());
   return nodes::group(message(capitalized(event_edits::word(chosen.kind)), " ", chosen.index),
                       nodes::column(std::move(fields)));
}

std::vector<Node> EventsPanel::warp_fields(const Row& row)
{
   std::string trigger = event_edits::trigger_of(row.event);
   std::string way = row.event.text_or("direction", direction::kNames.front());
   std::vector<std::string> places = world().map_names();
   places.emplace_back(event_format::kDynamic);

   auto fire_on = [this, row, way](const std::string& name)
   {
      set(row, {{"trigger", name == event_format::kStep ? json::Value() : json::Value(name)},
                {"direction", event_edits::is_directed(name) ? json::Value(way) : json::Value()}});
   };

   return {
      nodes::choice("To map", places, row.event.text_or("to", ""), [this, row](const std::string& map)
      {
         set(row, {{"to", map}});
      }).with({.tip = message("The map it lands on; ", event_format::kDynamic, ": the game decides when the warp fires "
                              "(the exit of a shared interior back to where the player came from)")}),
      nodes::number("Its warp", row.event.integer("warp", 0), 0, event_format::kMaxWarps - 1, [this, row](int64_t warp)
      {
         set(row, {{"warp", warp}});
      }),
      nodes::choice("Fires on", texts_of(event_format::kWarpTriggers), trigger, fire_on)
         .with({.tip = "step: arriving on the cell; press: pressing the direction while standing on it; arrow: the "
                       "same, facing that way already (arrows at a map's edge); door: pressing the direction from the "
                       "cell before it (the game opens the door); none: never (a landing other warps name)"}),
      nodes::choice("Direction", direction::names(), way, [this, row](const std::string& name)
      {
         set(row, {{"direction", name}});
      }).with({.enabled = event_edits::is_directed(trigger)}),
      choice_field(row, "Transition", "transition", with_first(kWorldDefault, texts_of(kTransitions)))
         .with({.tip = "How the screen changes on this warp (the Locations tab sets the world's default)"}),
      name_field(row, "Door", "door", door_edits::door_keys(world()))
         .with({.tip = "The door asset this warp's cell plays when the warp opens it; it wins over a binding by "
                       "metatile (the Doors tab). Empty: none"}),
   };
}

std::vector<Node> EventsPanel::trigger_fields(const Row& row)
{
   const WorldScripts::Names& names = scripts_.names();
   int64_t value = row.event.integer("value", 0);

   auto set_variable = [this, row, value](const std::string& text)
   {
      std::string name = trimmed(text);
      set(row, {{"var", name.empty() ? json::Value() : json::Value(name)},
                {"value", name.empty() ? json::Value() : json::Value(value)}});
   };

   std::vector<Node> fields = {
      name_field(row, "Script", "script", names.scripts),
      nodes::text_or_pick("While variable", row.event.text_or("var", ""), names.variable_names(), set_variable)
         .with({.tip = "Empty: always"}),
      nodes::number("Holds", value, event_format::kLeastValue, event_format::kMostValue, [this, row](int64_t number)
      {
         set(row, {{"value", number}});
      }).with({.enabled = row.event.contains("var")}),
      choice_field(row, "Runs", "run", texts_of(event_edits::kRuns))
         .with({.tip = "step: the walker stops and the script runs; immediate: the script runs to its end at once "
                       "while the walker keeps walking, and the cell's next events are still checked (it may not "
                       "wait)"}),
   };

   if (std::optional<std::string> problem = event_edits::immediate_problem(row.event, names.waiting))
   {
      fields.push_back(nodes::label(*problem, TextStyle::Error));
   }

   return fields;
}

std::vector<Node> EventsPanel::sign_fields(const Row& row)
{
   const WorldScripts::Names& names = scripts_.names();

   return {
      name_field(row, "Script", "script", names.scripts),
      choice_field(row, "Read facing", "facing", with_first(event_format::kAnyFacing, direction::names())),
      name_field(row, "Gone once", "flag", names.flags)
         .with({.tip = "Once this flag is set the sign is gone (hidden items: the script sets it). Empty: never"}),
   };
}

// -- the world --------------------------------------------------------------------------------------------------------

Node EventsPanel::world_view()
{
   const WorldScripts::Names& names = scripts_.names();
   std::string found = names.problem.value_or(message(names.scripts.size(), " scripts, ", names.flags.size(),
                                                      " flags, ", names.variables.size(), " variables"));
   std::string game_file = names.file ? names.file->filename().string()
                                      : "none (events that run scripts need one)";
   ListNode list;

   for (const json::Object* hook : event_edits::hooks(data()))
   {
      list.entries.push_back({.id = hook->text_or("name", ""), .text = event_edits::describe_hook(*hook)});
   }

   if (std::ranges::find(list.entries, hook_, &ListEntry::id) == list.entries.end())
   {
      hook_.clear();
   }

   list.selected = hook_;
   list.select = [this](const std::string& name)
   {
      hook_ = name;
      refresh();
   };

   return nodes::group("World", nodes::column({
      nodes::label("Scripts: " + data().text_or(event_edits::kScripts, game_file)),
      names.file ? std::optional(nodes::label(found, names.problem ? TextStyle::Error : TextStyle::Muted))
                 : std::nullopt,
      nodes::button("Scripts manifest...", [this] { choose_scripts(); })
         .with({.tip = "The manifest events take scripts, flags and variables from; the game's project.json must name "
                       "the same file"}),
      nodes::label("Step hooks (game code that runs every so many steps)"),
      Node{std::move(list)}.with({.key = kHooks, .height = kHooksHeight}),
      nodes::row({
         nodes::button("Add...", [this] { add_hook(); }).with({.key = kAddHook}),
         nodes::button("Remove", [this] { remove_hook(); })
            .with({.key = kRemoveHook, .tip = "The numbers of the hooks after it change", .enabled = !hook_.empty()}),
      }),
   }));
}

void EventsPanel::choose_scripts()
{
   std::filesystem::path folder = world().file().path().parent_path();

   open_file({.title = "Scripts manifest", .extensions = {"json"}, .folder = folder},
             [this, folder](const std::filesystem::path& file)
   {
      change("Set scripts manifest", [&](json::Object& data)
      {
         data.set(event_edits::kScripts, relative_path(file, folder));
      });
   });
}

void EventsPanel::add_hook()
{
   ask_text("Step hook", "Name (an identifier, such as step_counter):", "", [this](const std::string& name)
   {
      if (name.empty())
      {
         return;
      }

      ask_text("Step hook", "Every how many steps (a power of two)?", kNewPeriod, [this, name](const std::string& text)
      {
         // What isn't a number is no power of two either, so it is refused with the same words.
         int64_t period = written_number(text).value_or(0);

         if (change("Add step hook", [&](json::Object& data) { event_edits::add_hook(data, name, period); }))
         {
            hook_ = name;
            refresh();
         }
      });
   });
}

void EventsPanel::remove_hook()
{
   change("Remove step hook", [&](json::Object& data) { event_edits::remove_hook(data, hook_); });
}

} // namespace jasper
