/// @file
/// See field_panel.h.
#include "world_panels/field_panel.h"

#include <algorithm>
#include <cstdint>

#include "text.h"
#include "world_edits/field_edits.h"
#include "worlds/direction.h"

namespace jasper
{

namespace
{

/// @name Heights, in lines
///@{
constexpr float kNamesHeight = 7;
constexpr float kTagsHeight = 6;
constexpr float kTableHeight = 9;
///@}

constexpr const char* kAny = "(any)";
constexpr const char* kNoKind = "(none)";

/// What a new darkest level takes off the lit box of the one before it, in pixels.
constexpr int kNewLevelStep = 8;

/// A row of a table of plain texts.
std::vector<TableNode::Cell> row_of(const std::vector<std::string>& texts)
{
   std::vector<TableNode::Cell> row;
   std::ranges::transform(texts, std::back_inserter(row), [](const std::string& text)
   {
      return TableNode::Cell{text};
   });
   return row;
}

/// A list of names with an entry before them.
std::vector<std::string> after(const std::string& first, std::vector<std::string> names)
{
   names.insert(names.begin(), first);
   return names;
}

} // namespace

const std::vector<FieldPanel::NameList> FieldPanel::kNameLists = {
   {field_edits::kObjectKinds, "Object kinds", "object kind"},
   {field_edits::kMapTags, "Map tags", "map tag"},
   {field_edits::kMapKinds, "Map kinds", "map kind"},
};

void FieldPanel::appear(const std::optional<std::string>& map)
{
   map_name_ = map_name_.empty() ? map.value_or("") : map_name_;
}

Node FieldPanel::view()
{
   std::vector<std::string> maps = world().map_names();

   if (!contains(maps, map_name_))
   {
      map_name_ = maps.empty() ? "" : maps.front();
   }

   std::vector<Node> lists;

   for (const NameList& list : kNameLists)
   {
      lists.push_back(names_view(list).with({.fills = true}));
   }

   std::optional<std::string> problem = field_edits::problem(data());

   return nodes::scroll(nodes::column({
      nodes::label("Field actions are used on what the player faces: a behavior (water), or an object of a kind (a "
                   "bush). Menu actions may need the map to carry a tag (a dark cave). A dark map draws a lit box "
                   "around the player. Leaving an escape point (outdoors) for a map that is not one records where "
                   "`escape` returns to. Flight points are the flight menu's places; `flight record NAME` marks one "
                   "visited. A warp's fade is black unless a fade rule matches its maps' kinds.", TextStyle::Muted),
      nodes::row(std::move(lists)),
      nodes::row({map_view().with({.fills = true}), levels_view().with({.fills = true})}),
      nodes::row({flights_view().with({.fills = true}), fades_view().with({.fills = true})}),
      problem ? std::optional(nodes::label(*problem, TextStyle::Error)) : std::nullopt,
   })).with({.fills = true});
}

// -- the lists of names -----------------------------------------------------------------------------------------------

Node FieldPanel::names_view(const NameList& list)
{
   std::vector<std::string> names = field_edits::names(data(), list.key);
   std::string chosen = contains(names, chosen_[list.key]) ? chosen_[list.key] : "";
   bool is_chosen = !chosen.empty();
   ListNode shown;

   for (const std::string& name : names)
   {
      shown.entries.push_back({name, name});
   }

   shown.selected = chosen;
   shown.select = [this, key = list.key](const std::string& name)
   {
      chosen_[key] = name;
      refresh();
   };

   return nodes::group(list.title, nodes::column({
      Node{std::move(shown)}.with({.key = list.key, .height = kNamesHeight}),
      nodes::row({
         nodes::button("Add...", [this, list] { add_name(list); }).with({.key = message("add ", list.what)}),
         nodes::button("Rename...", [this, list, chosen] { rename(list, chosen); })
            .with({.key = message("rename ", list.what),
                   .tip = "What uses it follows: maps and fade rules at once, the battle data's field actions when "
                          "you save",
                   .enabled = is_chosen}),
         nodes::button("Remove", [this, list, chosen] { remove(list, chosen); })
            .with({.key = message("remove ", list.what),
                   .tip = "Only a name that no map, field action or fade rule uses", .enabled = is_chosen}),
      }),
   }));
}

void FieldPanel::add_name(const NameList& list)
{
   std::string title = message("Add ", list.what);

   ask_text(title, "Name (lower case):", "", [this, list, title](const std::string& name)
   {
      if (change(title, [&](json::Object& data) { field_edits::add(data, list.key, name); }))
      {
         chosen_[list.key] = name;
         refresh();
      }
   });
}

void FieldPanel::rename(const NameList& list, const std::string& old_name)
{
   std::string title = message("Rename ", list.what);

   ask_text(title, "New name:", old_name, [this, list, title, old_name](const std::string& name)
   {
      if (edit(title, world().file(), [&] { field_edits::rename(world(), list.key, old_name, name); }))
      {
         chosen_[list.key] = name;
         refresh();
      }
   });
}

void FieldPanel::remove(const NameList& list, const std::string& name)
{
   change(message("Remove ", list.what), [&](json::Object&) { field_edits::remove(world(), list.key, name); });
}

// -- a map ------------------------------------------------------------------------------------------------------------

Document* FieldPanel::map() const
{
   bool can_open = !map_name_.empty() && !world().map_problem(map_name_);
   return can_open ? &world().map(map_name_) : nullptr;
}

void FieldPanel::change_map(const std::string& label, const MapChange& work)
{
   if (Document* document = map())
   {
      change(label, *document, [&](json::Object& map) { work(map, data()); });
   }
}

Node FieldPanel::map_view()
{
   Document* document = map();
   json::Object rules = document != nullptr ? document->data() : json::Object();
   bool has_map = document != nullptr;
   std::vector<std::string> tags = field_edits::tags(rules);
   std::vector<std::string> offered = field_edits::names(data(), field_edits::kMapTags);
   int64_t darkness = field_edits::darkness(rules);
   std::string kind = field_edits::kind(rules);
   ListNode shown;

   for (const std::string& tag : offered)
   {
      shown.entries.push_back({.id = tag, .text = tag, .ticked = contains(tags, tag)});
   }

   shown.select = [](const std::string&) {};
   shown.tick = [this, offered, tags](const std::string& ticked, bool is_ticked)
   {
      std::vector<std::string> kept;
      std::ranges::copy_if(offered, std::back_inserter(kept), [&](const std::string& tag)
      {
         return tag == ticked ? is_ticked : contains(tags, tag);
      });

      change_map("Map tags", [&](json::Object& map, const json::Object& world)
      {
         field_edits::set_tags(map, world, kept);
      });
   };

   auto set_darkness = [this, darkness](int64_t level)
   {
      if (level != darkness)
      {
         change_map("Map darkness", [&](json::Object& map, const json::Object& world)
         {
            field_edits::set_darkness(map, world, level);
         });
      }
   };

   auto set_escape_point = [this](bool is_one)
   {
      change_map("Escape point", [&](json::Object& map, const json::Object& world)
      {
         field_edits::set_escape_point(map, world, is_one);
      });
   };

   auto set_kind = [this](const std::string& chosen)
   {
      change_map("Map kind", [&](json::Object& map, const json::Object& world)
      {
         field_edits::set_kind(map, world, chosen == kNoKind ? "" : chosen);
      });
   };

   auto show_map = [this](const std::string& name)
   {
      map_name_ = name;
      refresh();
   };

   return nodes::group("Map", nodes::column({
      nodes::choice("Map", world().map_names(), map_name_, show_map),
      nodes::number("Darkness (0: lit)", darkness, 0, static_cast<int64_t>(field_edits::levels(data()).size()),
                    set_darkness).with({.key = "darkness", .enabled = has_map}),
      nodes::label("Tags"),
      Node{std::move(shown)}.with({.key = kMapTags, .enabled = has_map, .height = kTagsHeight}),
      nodes::check("Escape point (outdoors: `escape` returns to where the player left it)",
                   field_edits::is_escape_point(rules), set_escape_point)
         .with({.key = "escape point", .enabled = has_map}),
      nodes::choice("Kind", after(kNoKind, field_edits::names(data(), field_edits::kMapKinds)),
                    kind.empty() ? kNoKind : kind, set_kind)
         .with({.tip = "What the fade rules know the map by", .enabled = has_map}),
   }));
}

// -- darkness levels --------------------------------------------------------------------------------------------------

Node FieldPanel::levels_view()
{
   std::vector<DarknessLevel> levels = field_edits::levels(data());
   int count = static_cast<int>(levels.size());
   TableNode table;
   table.columns = {{"Level"}, {"Lit half size (px)", true},
                    {message("Brightness (0-", world_rules::kMaxBrightness, ")"), true}};

   for (const DarknessLevel& level : levels)
   {
      table.rows.push_back(row_of({to_text(table.rows.size() + 1), to_text(level.lit), to_text(level.brightness)}));
   }

   level_ = level_ < count ? level_ : -1;
   table.selected = level_;
   table.select = [this](int row)
   {
      level_ = row;
      refresh();
   };
   table.commit = [this](int row, int column, const std::string& text) { set_level(row, column, text); };

   std::string note = data().contains(field_edits::kLevels)
      ? message(count, " levels: a map's darkness and `darkness N;` go up to ", count, "; a level is kept across a "
                "save until the next map.")
      : "The engine's default levels (the world states none: an edit writes them out).";

   auto remove_darkest = [this]
   {
      change("Remove darkness level", [this](json::Object&) { field_edits::remove_level(world()); });
   };

   return nodes::group("Darkness levels", nodes::column({
      Node{std::move(table)}.with({.key = kLevels, .height = kTableHeight}),
      nodes::label(note, TextStyle::Muted),
      nodes::row({
         nodes::button("Add level", [this] { add_level(); }).with({.tip = "A darker level after the others"}),
         nodes::button("Remove darkest", remove_darkest)
            .with({.tip = "Only when no map is that dark", .enabled = count > 0}),
      }),
   }));
}

void FieldPanel::set_level(int index, int column, const std::string& text)
{
   std::vector<DarknessLevel> levels = field_edits::levels(data());
   std::optional<int64_t> value = written_number(trimmed(text));
   bool is_known = column > 0 && value && *value >= INT32_MIN && *value <= INT32_MAX && index >= 0 &&
                   static_cast<size_t>(index) < levels.size();

   if (!is_known)
   {
      refresh();
      return;
   }

   const DarknessLevel& level = levels[static_cast<size_t>(index)];
   int now = column == 1 ? level.lit : level.brightness;

   if (now == *value)
   {
      refresh();
      return;
   }

   change("Darkness level", [&](json::Object& data)
   {
      const char* field = field_edits::kLevelFields[static_cast<size_t>(column) - 1];
      field_edits::set_level(data, index + 1, field, static_cast<int>(*value));
   });
}

void FieldPanel::add_level()
{
   std::vector<DarknessLevel> levels = field_edits::levels(data());
   DarknessLevel level = levels.empty() ? DarknessLevel{world_rules::kMaxLitHalf, world_rules::kMaxBrightness}
                                        : levels.back();
   level.lit = std::max(0, level.lit - kNewLevelStep);
   change("Add darkness level", [&](json::Object& data) { field_edits::add_level(data, level); });
}

// -- fade rules -------------------------------------------------------------------------------------------------------

Node FieldPanel::fades_view()
{
   std::vector<std::string> kinds = after(kAny, field_edits::names(data(), field_edits::kMapKinds));
   std::vector<std::string> colors(FadeRule::kColors.begin(), FadeRule::kColors.end());
   TableNode table;
   table.columns = {{.title = "From kind", .options = kinds}, {.title = "To kind", .options = kinds},
                    {.title = "Fade out", .options = colors}, {.title = "Fade in", .options = colors}};

   for (const json::Object* rule : field_edits::fades(data()))
   {
      std::vector<std::string> row;

      for (size_t field = 0; field < field_edits::kFadeFields.size(); field++)
      {
         std::string standard = field < field_edits::kFadeSides ? kAny : colors.front();
         row.push_back(rule->text_or(field_edits::kFadeFields[field], standard));
      }

      table.rows.push_back(row_of(row));
   }

   fade_ = fade_ < static_cast<int>(table.rows.size()) ? fade_ : -1;
   bool is_chosen = fade_ >= 0;
   table.selected = fade_;
   table.select = [this](int row)
   {
      fade_ = row;
      refresh();
   };
   table.commit = [this](int row, int column, const std::string& text) { set_fade(row, column, text); };

   auto remove_chosen = [this]
   {
      change("Remove fade rule", [this](json::Object& data) { field_edits::remove_fade(data, fade_); });
   };

   return nodes::group("Fade rules (the first that matches the kinds of a warp's maps)", nodes::column({
      Node{std::move(table)}.with({.key = kFades, .height = kTableHeight}),
      nodes::row({
         nodes::button("Add", [this] { add_fade(); })
            .with({.key = kAddFade, .tip = "Any map to any map, white both ways"}),
         nodes::button("Remove", remove_chosen).with({.key = kRemoveFade, .enabled = is_chosen}),
         nodes::button("Up", [this] { move_fade(-1); })
            .with({.tip = "Try the chosen rule earlier", .enabled = is_chosen}),
         nodes::button("Down", [this] { move_fade(1); })
            .with({.tip = "Try the chosen rule later", .enabled = is_chosen}),
      }),
   }));
}

void FieldPanel::set_fade(int index, int column, const std::string& text)
{
   fade_ = index;
   change("Fade rule", [&](json::Object& data)
   {
      field_edits::set_fade(data, index, field_edits::kFadeFields[static_cast<size_t>(column)],
                            text == kAny ? "" : text);
   });
}

void FieldPanel::add_fade()
{
   if (change("Add fade rule", field_edits::add_fade))
   {
      fade_ = static_cast<int>(field_edits::fades(data()).size()) - 1;
      refresh();
   }
}

void FieldPanel::move_fade(int step)
{
   int place = fade_;
   change("Move fade rule", [&](json::Object& data) { place = field_edits::move_fade(data, fade_, step); });
   fade_ = place;
   refresh();
}

// -- flight points ----------------------------------------------------------------------------------------------------

Node FieldPanel::flights_view()
{
   std::vector<FlightPoint> points = field_edits::flights(data());
   auto chosen = std::ranges::find(points, flight_, &FlightPoint::name);
   chosen = chosen == points.end() ? points.begin() : chosen;
   bool is_chosen = chosen != points.end();
   flight_ = is_chosen ? chosen->name : "";
   ListNode shown;

   for (const FlightPoint& point : points)
   {
      shown.entries.push_back({.id = point.name, .text = point.name, .detail = point.map});
   }

   shown.selected = flight_;
   shown.select = [this](const std::string& name)
   {
      flight_ = name;
      refresh();
   };

   auto remove_chosen = [this]
   {
      change("Remove flight point", [this](json::Object& data) { field_edits::remove_flight(data, flight_); });
   };

   return nodes::group("Flight points", nodes::column({
      Node{std::move(shown)}.with({.key = kFlights, .height = kNamesHeight}),
      nodes::row({
         nodes::button("Add...", [this] { add_flight(); })
            .with({.key = kAddFlight, .tip = "A flight point on the map chosen above",
                   .enabled = !map_name_.empty()}),
         nodes::button("Remove", remove_chosen).with({.key = kRemoveFlight, .enabled = is_chosen}),
      }),
      is_chosen ? std::optional(flight_form(*chosen)) : std::nullopt,
   }));
}

Node FieldPanel::flight_form(const FlightPoint& point)
{
   // Changes a field to another value than it has.
   auto set = [this, name = point.name](const char* field, const json::Value& value, const json::Value& now)
   {
      if (!(value == now))
      {
         change("Flight point", [&](json::Object& data) { field_edits::set_flight(data, name, field, value); });
      }
   };

   // A field that takes a text or a number, with what it has now.
   auto text_setter = [set](const char* field, const std::string& now)
   {
      return [set, field, now](const std::string& text) { set(field, text, now); };
   };

   auto number_setter = [set](const char* field, int now)
   {
      return [set, field, now](int64_t number) { set(field, number, now); };
   };

   std::vector<std::string> directions = direction::names();
   std::string facing = directions.at(static_cast<size_t>(point.facing));

   return nodes::column({
      nodes::text("Label", point.label, text_setter("label", point.label))
         .with({.tip = "What the flight menu shows"}),
      nodes::choice("Lands on", world().map_names(), point.map, text_setter("map", point.map)),
      nodes::row({
         nodes::number("x", point.cell.x, INT16_MIN, INT16_MAX, number_setter("x", point.cell.x)),
         nodes::number("y", point.cell.y, INT16_MIN, INT16_MAX, number_setter("y", point.cell.y)),
      }),
      nodes::choice("Facing", directions, facing, text_setter("facing", facing)),
   });
}

void FieldPanel::add_flight()
{
   ask_text("Add flight point", "Name (lower case):", "", [this](const std::string& name)
   {
      if (change("Add flight point", [&](json::Object& data)
                 { field_edits::add_flight(data, name, map_name_, Cell{0, 0}); }))
      {
         flight_ = name;
         refresh();
      }
   });
}

} // namespace jasper
