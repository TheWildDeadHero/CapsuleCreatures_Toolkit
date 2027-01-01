/// @file
/// See objects_panel.h.
#include "world_panels/objects_panel.h"

#include <algorithm>
#include <cctype>
#include <set>

#include "compilers/compiled_map.h"
#include "compilers/movement_rules.h"
#include "compilers/object_compiler.h"
#include "compilers/route_compiler.h"
#include "json/json_text.h"
#include "text.h"
#include "world_edits/event_edits.h"
#include "world_edits/field_edits.h"
#include "world_edits/object_checks.h"
#include "world_edits/object_words.h"
#include "world_panels/movement_settings.h"
#include "worlds/direction.h"

namespace jasper
{

namespace
{

/// @name Sizes, in characters
///@{
constexpr float kFormWidth = 60;
constexpr float kIdWidth = 5;
constexpr float kNameWidth = 15;
constexpr float kCellWidth = 9;
///@}

constexpr const char* kNone = "none";
constexpr size_t kOptionsInARow = 3;

/// The view the reference games use, for a map that gets one: cells left, right, up and down.
const std::vector<int64_t> kNewView = {9, 10, 7, 9};

/// The movement options as they are shown, and what they do.
struct OptionWords
{
   const char* option;
   const char* label;
   const char* tip;
};

constexpr std::array<OptionWords, route_compiler::kOptions.size()> kOptionWords = {{
   {"walk_anim", "Walk animation", "Its legs move while it walks"},
   {"step_anim", "Step animation", "Its legs move while it stands"},
   {"direction_fix", "Fixed facing", "It keeps its facing while it moves"},
   {"through", "Through", "It walks through everything and is walked through"},
   {"on_top", "On top", "It is drawn over everything"},
}};

constexpr const char* kMovementTip =
   "static: stands; look_around: turns now and then; wander: random steps in its range; pace_...: walks to and fro in "
   "its range; approach: steps towards the player; custom: follows its move route. The reference games' own: turn, "
   "roam, rotate, patrol, circuit, mirror (copies the player), in_place, invisible";
constexpr const char* kTriggerTip =
   "action: the player faces it and presses A; player_touch: the player walks into it; event_touch: it walks into the "
   "player, or the player into it; autorun: again and again while the player waits; parallel: alongside play";

/// A text as a value; an empty one takes the field away.
json::Value name_or_null(const std::string& text)
{
   std::string name = trimmed(text);
   return name.empty() ? json::Value() : json::Value(name);
}

} // namespace

ObjectsPanel::ObjectsPanel(World& world, WorldScripts& scripts, ObjectSelection& selection, EventCheck& check)
   : MapPanel(world),
     scripts_(scripts),
     selection_(selection),
     check_(check),
     route_box_(kRoute, [this] { refresh(); }),
     page_route_box_(kPageRoute, [this] { refresh(); })
{
}

Node ObjectsPanel::view()
{
   settle_map();
   Document* shown = map();
   std::optional<Row> chosen = shown != nullptr ? selection_.find(map_name(), shown->data()) : std::nullopt;
   cell_ = chosen ? event_edits::cell_of(chosen->object).value_or(cell_) : cell_;

   std::optional<std::set<std::string>> known = object_words::sprites(world());
   std::vector<std::string> sprites = known ? std::vector<std::string>(known->begin(), known->end())
                                            : std::vector<std::string>();
   std::vector<std::string> maps = map_name().empty() ? std::vector<std::string>() : std::vector{map_name()};
   std::vector<std::string> found = object_words::problems(world(), check_.error(), known, maps);

   Node objects = nodes::column({
      nodes::row({map_choice(), follow_check()}),
      view_row(),
      list(chosen),
      buttons(chosen),
      problem_list(found, "No object problems."),
   });
   Node details = chosen ? nodes::column({form(*chosen, sprites), pages_view(*chosen, sprites)})
                         : nodes::label("No object is chosen.", TextStyle::Muted);

   return nodes::split(true, {objects.with({.fills = true}), nodes::scroll(details).with({.width = kFormWidth})})
      .with({.fills = true});
}

// -- the map ----------------------------------------------------------------------------------------------------------

Node ObjectsPanel::view_row()
{
   Document* shown = map();
   bool has_map = shown != nullptr;
   json::Object data = has_map ? shown->data() : json::Object();
   bool has_view = !data.get(object_edits::kView).is_null();
   std::vector<int64_t> view(object_edits::kViewSides.size(), 0);

   if (const json::Array* given = data.array(object_edits::kView))
   {
      for (size_t i = 0; i < std::min(given->size(), view.size()); i++)
      {
         const int64_t* cells = (*given)[i].integer();
         view[i] = cells != nullptr ? *cells : 0;
      }
   }

   std::vector<Node> sides;

   for (size_t i = 0; i < view.size(); i++)
   {
      std::string label = object_edits::kViewSides[i];
      label.front() = static_cast<char>(std::toupper(static_cast<unsigned char>(label.front())));
      sides.push_back(nodes::number(label, view[i], 0, CompiledMap::kMaxViewCells, [this, view, i](int64_t cells)
      {
         std::vector<int64_t> changed = view;
         changed[i] = cells;
         change_map("Object view", [&](json::Object& map) { object_edits::set_view(map, changed); });
      }));
   }

   return nodes::column({
      nodes::row({
         nodes::check("Object view", has_view, [this](bool is_on)
         {
            change_map("Object view", [&](json::Object& map)
            {
               object_edits::set_view(map, is_on ? std::optional(kNewView) : std::nullopt);
            });
         }).with({.tip = message("Objects appear when the player comes this close (in cells) and go when they and "
                                 "their start are both outside. A map with a view may have ",
                                 object_format::kMaxViewObjects, " objects, one without ", object_format::kMaxObjects),
                  .enabled = has_map}),
         nodes::check("Stacked objects", data.get(object_edits::kStacked) == json::Value(true), [this](bool is_on)
         {
            change_map("Stacked objects", [&](json::Object& map) { object_edits::set_stacked(map, is_on); });
         }).with({.tip = "Objects may share a cell, for data whose flags keep one of them there at a time",
                  .enabled = has_map}),
      }),
      has_view ? std::optional(nodes::row(std::move(sides))) : std::nullopt,
   });
}

Node ObjectsPanel::list(const std::optional<Row>& chosen)
{
   Document* shown = map();
   std::vector<Row> rows = shown != nullptr ? object_edits::rows(shown->data()) : std::vector<Row>();
   std::vector<int> numbers;

   TableNode table;
   table.columns = {{.title = "ID", .width = kIdWidth}, {.title = "Name", .width = kNameWidth},
                    {.title = "Cell", .width = kCellWidth}, {"What"}};

   for (const Row& row : rows)
   {
      std::optional<Cell> cell = event_edits::cell_of(row.object);

      if (chosen && row.index == chosen->index)
      {
         table.selected = static_cast<int>(numbers.size());
      }

      numbers.push_back(row.index);
      table.rows.push_back({{to_text(row.index)}, {row.name()}, {cell ? message(cell->x, ",", cell->y) : "?"},
                            {object_words::describe(row.object)}});
   }

   table.select = [this, numbers](int row)
   {
      if (row >= 0)
      {
         choose(numbers.at(static_cast<size_t>(row)));
      }
   };

   return Node{std::move(table)}.with({.key = kObjects, .fills = true});
}

void ObjectsPanel::choose(int index)
{
   Document* shown = map();
   std::optional<Row> row = shown != nullptr ? object_edits::find(shown->data(), index) : std::nullopt;

   if (row)
   {
      selection_.choose(map_name(), *row);
      page_ = 0;
      refresh();
   }
}

Node ObjectsPanel::buttons(const std::optional<Row>& chosen)
{
   return nodes::row({
      nodes::button("Add object", [this] { add(); })
         .with({.tip = "A new object at the chosen one's cell (the Objects tool of the Map tab places one where you "
                       "click)", .enabled = map() != nullptr}),
      nodes::button("Remove", [this, chosen] { remove(*chosen); })
         .with({.key = kRemove, .tip = "The objects after it get new numbers", .enabled = chosen.has_value()}),
   });
}

void ObjectsPanel::add()
{
   int index = 0;

   if (change_map("Add object", [&](json::Object& map) { index = object_edits::add(map, cell_); }))
   {
      choose(index);
   }
}

void ObjectsPanel::remove(const Row& chosen)
{
   std::vector<std::string> after;

   if (change_map("Remove object", [&](json::Object& map) { after = object_edits::remove(map, chosen.index); }))
   {
      if (std::optional<std::string> told = ObjectTool::shifted(after))
      {
         say(*told);
      }
   }
}

// -- the form ---------------------------------------------------------------------------------------------------------

void ObjectsPanel::set(const Row& row, const json::Object& fields)
{
   bool is_other = std::ranges::any_of(fields, [&](const json::Object::Entry& field)
   {
      json::Value now = object_edits::value(row.object, field.first);
      bool is_nothing_new = field.second.is_null() && now == json::Value(0);
      return now != field.second && !is_nothing_new;
   });

   if (is_other)
   {
      change_map("Change object", [&](json::Object& map) { object_edits::set(map, row.index, fields); });
   }
}

void ObjectsPanel::move(const Row& row, Cell cell)
{
   if (cell != cell_)
   {
      change_map("Move object", [&](json::Object& map) { object_edits::move(map, row.index, cell); });
   }
}

void ObjectsPanel::rename(const Row& row, const std::string& name)
{
   if (name == row.name())
   {
      return;
   }

   if (change_map("Rename object", [&](json::Object& map) { object_edits::rename(map, row.index, name); }))
   {
      choose(row.index);
   }
}

std::optional<std::vector<std::string>> ObjectsPanel::route_flags()
{
   const Names& names = scripts_.names();
   return names.problem ? std::nullopt : std::optional(names.flags);
}

Node ObjectsPanel::optional_name(const Row& row, const std::string& label, const char* key,
                                 const std::vector<std::string>& offered)
{
   json::Value now = object_edits::value(row.object, key);
   return nodes::text_or_pick(label, now.text() != nullptr ? *now.text() : "", offered,
                              [this, row, key](const std::string& text) { set(row, {{key, name_or_null(text)}}); });
}

Node ObjectsPanel::number_field(const Row& row, const std::string& label, const char* key, int64_t least, int64_t most)
{
   json::Value now = object_edits::value(row.object, key);
   return nodes::number(label, now.integer() != nullptr ? *now.integer() : least, least, most,
                        [this, row, key](int64_t number) { set(row, {{key, number}}); });
}

Node ObjectsPanel::choice_field(const Row& row, const std::string& label, const char* key,
                                const std::vector<std::string>& offered)
{
   return nodes::choice(label, offered, json::words(object_edits::value(row.object, key)),
                        [this, row, key](const std::string& picked) { set(row, {{key, picked}}); });
}

Node ObjectsPanel::form(const Row& row, const std::vector<std::string>& sprites)
{
   std::vector<Node> fields = basic_fields(row, sprites);
   std::vector<Node> moves = movement_fields(row);
   std::vector<Node> acts = action_fields(row);
   fields.insert(fields.end(), moves.begin(), moves.end());
   fields.insert(fields.end(), acts.begin(), acts.end());
   return nodes::group(message("Object ", row.index), nodes::column(std::move(fields)));
}

std::vector<Node> ObjectsPanel::basic_fields(const Row& row, const std::vector<std::string>& sprites)
{
   auto move_x = [this, row](int64_t x) { move(row, {static_cast<int>(x), cell_.y}); };
   auto move_y = [this, row](int64_t y) { move(row, {cell_.x, static_cast<int>(y)}); };

   auto set_sprite = [this, row](const std::string& text)
   {
      if (std::string name = trimmed(text); !name.empty())
      {
         set(row, {{"sprite", name}});
      }
   };

   return {
      nodes::text("Name", row.name(), [this, row](const std::string& text) { rename(row, trimmed(text)); })
         .with({.tip = "Scripts know the object by this name (OBJ_ with the map's and this name)"}),
      nodes::row({nodes::number("x", cell_.x, event_format::kLeastCell, event_format::kMostCell, move_x),
                  nodes::number("y", cell_.y, event_format::kLeastCell, event_format::kMostCell, move_y),
                  number_field(row, "Level (0: any)", "elevation", 0, event_format::kMaxElevation)}),
      nodes::text_or_pick("Sprite", row.object.text_or("sprite", ""), sprites, set_sprite)
         .with({.tip = "The sprite asset (sprite:NAME); one the game's assets lack is invisible in the game"}),
      choice_field(row, "Facing", "facing", direction::names()),
   };
}

std::vector<Node> ObjectsPanel::movement_fields(const Row& row)
{
   std::string movement = json::words(object_edits::value(row.object, "movement"));

   auto set_movement = [this, row, movement](const std::string& picked)
   {
      json::Object fields = {{"movement", picked}};

      if (json::Value settings = movement_settings::initial(picked); picked != movement && !settings.is_null())
      {
         fields.set("movement_args", settings);
      }

      set(row, fields);
   };

   std::vector<Node> fields = {
      nodes::choice("Movement", object_checks::movements(), movement, set_movement).with({.tip = kMovementTip}),
   };
   std::vector<Node> settings = movement_settings::view(row.object, VehicleClass::names(data()),
                                                        [this, row](const json::Value& value)
   {
      set(row, {{"movement_args", value}});
   });
   fields.insert(fields.end(), settings.begin(), settings.end());

   if (object_checks::is_ranged(movement))
   {
      fields.push_back(range_fields(row.object.get("range"), "", [this, row](const json::Value& value)
      {
         set(row, {{"range", value}});
      }));
   }

   fields.push_back(nodes::row({number_field(row, "Speed (2: walking)", "speed", 1, route_compiler::kMaxSpeed),
                                number_field(row, "Frequency", "frequency", 1, route_compiler::kMaxFrequency)}));

   const json::Object* options = row.object.child("options");
   fields.push_back(option_boxes(options != nullptr ? *options : json::Object(), "",
                                 [this, row](const std::string& option, std::optional<bool> is_on)
   {
      change_map("Change option", [&](json::Object& map)
      {
         object_edits::set_option(map, row.index, std::nullopt, option, is_on);
      });
   }));

   if (movement == object_format::kCustom)
   {
      std::string place = message(map_name(), " ", row.name());
      fields.push_back(nodes::group("Move route", route_box_.view(row.object.get("route"), place, route_flags(),
                                                                  [this, row](const object_edits::Route& route)
      {
         change_map("Set route", [&](json::Object& map)
         {
            object_edits::set_route(map, row.index, std::nullopt, route);
         });
      })));
   }

   return fields;
}

std::vector<Node> ObjectsPanel::action_fields(const Row& row)
{
   const Names& names = scripts_.names();
   std::vector<std::string> kinds = field_edits::names(data(), field_edits::kObjectKinds);
   kinds.insert(kinds.begin(), kNone);

   auto set_kind = [this, row](const std::string& picked)
   {
      set(row, {{"kind", picked == kNone ? json::Value() : json::Value(picked)}});
   };

   return {
      optional_name(row, "Script", "script", names.scripts),
      choice_field(row, "Trigger", "trigger", object_format::triggers()).with({.tip = kTriggerTip}),
      nodes::choice("Kind", kinds, row.object.text_or("kind", kNone), set_kind)
         .with({.tip = "One of the world's object kinds (a bush, a boulder; see the Field tab): the battle data's "
                       "field actions on that kind are offered when the player faces it and it has no script"}),
      optional_name(row, "Hidden while", "flag", names.flags)
         .with({.tip = "It is hidden while this flag is set (items picked up, people who left). Empty: never"}),
      nodes::check("Give it self switches A to D", object_edits::value(row.object, "self_switches").is_truthy(),
                   [this, row](bool is_on) { set(row, {{"self_switches", is_on}}); })
         .with({.tip = "Objects whose pages or scripts use self switches get them anyway"}),
      number_field(row, "Spotter sight (0: none)", "sight", 0, object_format::kMaxSight)
         .with({.tip = "A spotter that faces the player within this many cells walks up and runs its script"}),
      optional_name(row, "Sight off once", "until", names.flags)
         .with({.tip = "Once this flag is set, the spotter no longer spots the player. Empty: never",
                .enabled = object_edits::is_spotter(row.object)}),
   };
}

// -- what the form and the pages share --------------------------------------------------------------------------------

Node ObjectsPanel::range_fields(const json::Value& value, const std::string& prefix, const SetValue& set)
{
   constexpr size_t kAxes = 2;
   const json::Array* sides = value.array();
   bool is_range = sides != nullptr && sides->size() == kAxes && (*sides)[0].integer() != nullptr &&
                   (*sides)[1].integer() != nullptr;
   int64_t x = is_range ? *(*sides)[0].integer() : 1;
   int64_t y = is_range ? *(*sides)[1].integer() : 1;

   return nodes::row({
      nodes::number("Range x", x, 0, object_format::kMaxRange, [set, y](int64_t cells) { set(json::Array{cells, y}); })
         .with({.key = prefix + "Range x"}),
      nodes::number("Range y", y, 0, object_format::kMaxRange, [set, x](int64_t cells) { set(json::Array{x, cells}); })
         .with({.key = prefix + "Range y"}),
   });
}

Node ObjectsPanel::option_boxes(const json::Object& given, const std::string& prefix, const SetOption& set)
{
   std::vector<Node> first;
   std::vector<Node> second;

   for (const auto& [name, is_normal] : object_checks::options())
   {
      auto words = std::ranges::find_if(kOptionWords, [&](const OptionWords& one) { return name == one.option; });
      std::vector<Node>& boxes = first.size() < kOptionsInARow ? first : second;

      boxes.push_back(nodes::check(words->label, given.get(name, is_normal) == json::Value(true),
                                   [set, name, is_normal](bool is_on)
      {
         set(name, is_on == is_normal ? std::nullopt : std::optional(is_on));
      }).with({.key = prefix + words->label, .tip = words->tip}));
   }

   return nodes::column({nodes::row(std::move(first)), nodes::row(std::move(second))});
}

} // namespace jasper
