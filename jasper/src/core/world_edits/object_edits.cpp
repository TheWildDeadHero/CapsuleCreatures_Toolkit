/// @file
/// See object_edits.h.
#include "world_edits/object_edits.h"

#include <algorithm>
#include <set>

#include "compilers/compiled_map.h"
#include "compilers/object_compiler.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"
#include "world_edits/event_edits.h"
#include "world_edits/object_checks.h"
#include "worlds/direction.h"

namespace jasper::object_edits
{

namespace
{

constexpr const char* kObjects = "objects";
constexpr const char* kPages = "pages";
constexpr const char* kSpotter = "spotter";
constexpr size_t kMaxPages = 255;

/// @name Keys of the fields the changes look at
///@{
constexpr const char* kName = "name";
constexpr const char* kAt = "at";
constexpr const char* kSprite = "sprite";
constexpr const char* kMovement = "movement";
constexpr const char* kSettings = "movement_args";
constexpr const char* kRange = "range";
constexpr const char* kRoute = "route";
constexpr const char* kOptions = "options";
constexpr const char* kSight = "sight";
constexpr const char* kUntil = "until";
constexpr const char* kHidden = "hidden";
constexpr const char* kWhen = "when";
constexpr const char* kFlag = "flag";
constexpr const char* kVariable = "var";
constexpr const char* kValue = "value";
constexpr const char* kEqual = "equal";
constexpr const char* kSelf = "self";
///@}

/// @name What a new object is called and looks like
///@{
constexpr const char* kNewName = "npc";
constexpr const char* kNewSprite = "sprite:NPC";
///@}

const std::vector<std::string> kFields = {
   "elevation", kSprite,   "facing", kMovement,       kRange, kRoute, "speed", "frequency", kOptions,
   "script",    "trigger", kFlag,    "self_switches", kSight, kUntil, "kind",  kSettings,
};
const std::vector<std::string> kPageFields = {
   kSprite, "facing", kMovement, kRange, kRoute, "speed", "frequency", kOptions, "script", "trigger", kHidden,
   kSettings,
};
const std::vector<std::string> kConditions = {kFlag, kVariable, kValue, kEqual, kSelf};

/// What fields are when an object leaves them out.
const json::Object& defaults()
{
   static const json::Object kDefaults = {
      {kMovement, object_checks::kStanding}, {"facing", direction::kNames.front()}, {"elevation", 0},
      {"speed", object_format::kDefaultSpeed}, {"frequency", object_format::kDefaultFrequency},
      {"trigger", object_checks::kAction}, {"self_switches", false},
   };
   return kDefaults;
}

bool is_spotter_field(const std::string& key)
{
   return key == kSight || key == kUntil;
}

json::Object new_route()
{
   return {{"steps", json::Array::of(new_steps())}};
}

/// Sets a key, or takes it away with null.
void put(json::Object& into, const std::string& key, const json::Value& value)
{
   if (value.is_null())
   {
      into.remove(key);
   }
   else
   {
      into.set(key, value);
   }
}

json::Object& edit_object(json::Object& map, int index)
{
   json::Array* list = map.edit_array(kObjects);
   bool is_there = list != nullptr && index >= 0 && static_cast<size_t>(index) < list->size();
   json::Object* object = is_there ? list->edit(static_cast<size_t>(index)).edit_object() : nullptr;

   if (object == nullptr)
   {
      throw DocumentError(message("no object ", index));
   }

   return *object;
}

[[noreturn]] void refuse_page(int index, int page)
{
   throw DocumentError(message("object ", index, " has no page ", page));
}

/// An object's list of pages, which has the page asked for.
json::Array& edit_page_list(json::Object& map, int index, int page)
{
   json::Array* list = edit_object(map, index).edit_array(kPages);

   if (list == nullptr || page < 0 || static_cast<size_t>(page) >= list->size())
   {
      refuse_page(index, page);
   }

   return *list;
}

/// An object, or one of its pages.
json::Object& edit_target(json::Object& map, int index, Page page)
{
   if (!page)
   {
      return edit_object(map, index);
   }

   json::Object* found = edit_page_list(map, index, *page).edit(static_cast<size_t>(*page)).edit_object();

   if (found == nullptr)
   {
      refuse_page(index, *page);
   }

   return *found;
}

// -- keeping records tidy ---------------------------------------------------------------------------------------------

/// Removes keys of an object for which a test holds.
template <typename Test>
void remove_keys(json::Object& from, Test test)
{
   for (const std::string& key : from.keys())
   {
      if (test(key))
      {
         from.remove(key);
      }
   }
}

/// Removes a child object that is empty.
void drop_empty(json::Object& from, const char* key)
{
   const json::Object* child = from.child(key);

   if (child != nullptr && child->empty())
   {
      from.remove(key);
   }
}

/// Keeps the settings a movement takes. Without a movement, a page's settings belong to the object's.
void tidy_settings(json::Object& of, const std::string* movement)
{
   if (json::Object* given = of.edit_child(kSettings); given != nullptr && movement != nullptr)
   {
      const auto& allowed = object_checks::settings_of(*movement);
      remove_keys(*given, [&](const std::string& key) { return !allowed.contains(key); });
   }

   drop_empty(of, kSettings);
}

/// Drops what means nothing beside the other fields, and what is the default.
void tidy(json::Object& object)
{
   std::string movement = json::words(object.get(kMovement, object_checks::kStanding));

   if (!object_checks::is_ranged(movement))
   {
      object.remove(kRange);
   }

   if (movement != object_format::kCustom)
   {
      object.remove(kRoute);
   }

   tidy_settings(object, &movement);

   for (const auto& [key, normal] : defaults())
   {
      if (object.get(key) == normal)
      {
         object.remove(key);
      }
   }

   if (json::Object* options = object.edit_child(kOptions))
   {
      for (const object_checks::Option& option : object_checks::options())
      {
         if (options->get(option.name) == json::Value(option.is_normal))
         {
            options->remove(option.name);
         }
      }
   }

   drop_empty(object, kOptions);

   if (is_spotter(object) && !object.child(kSpotter)->get(kSight).is_truthy())
   {
      object.remove(kSpotter);
   }
}

/// A hidden page holds nothing else, and a page keeps no range or route its own movement doesn't use.
void tidy_page(json::Object& page)
{
   if (page.get(kHidden).is_truthy())
   {
      remove_keys(page, [](const std::string& key) { return key != kWhen && key != kHidden; });
      return;
   }

   page.remove(kHidden);
   bool is_custom = page.get(kMovement).is(object_format::kCustom);

   if (page.contains(kMovement) && !object_checks::is_ranged(json::words(page.get(kMovement))))
   {
      page.remove(kRange);
   }

   if (page.contains(kMovement) && !is_custom)
   {
      page.remove(kRoute);
   }

   tidy_settings(page, page.text(kMovement));

   if (is_custom && !page.contains(kRoute))
   {
      page.set(kRoute, new_route());
   }
}

void tidy_target(json::Object& changed, bool is_page)
{
   if (is_page)
   {
      tidy_page(changed);
   }
   else
   {
      tidy(changed);
   }
}

/// A route given alone makes the movement custom; one taken away alone ends a custom movement.
void follow_route(json::Object& changed, const json::Object& fields)
{
   if (!fields.contains(kRoute) || fields.contains(kMovement))
   {
      return;
   }

   if (!fields.get(kRoute).is_null())
   {
      changed.set(kMovement, object_format::kCustom);
   }
   else if (changed.get(kMovement).is(object_format::kCustom))
   {
      changed.remove(kMovement);
   }
}

// -- names ------------------------------------------------------------------------------------------------------------

/// Refuses a name that is none, or another object's.
/// @param except  the object that gets it (-1: a new one)
void check_name(const json::Object& map, const std::string& name, int except = -1)
{
   if (!is_plain_identifier(name))
   {
      throw DocumentError(json::repr(name) +
                          " is not an identifier (letters, digits and _, not starting with a digit)");
   }

   std::vector<Row> all = rows(map);

   if (std::ranges::any_of(all, [&](const Row& row) { return row.index != except && row.object.get(kName).is(name); }))
   {
      throw DocumentError("another object is named " + json::repr(name));
   }
}

std::string free_name(const json::Object& map)
{
   std::set<std::string> taken;

   for (const Row& row : rows(map))
   {
      taken.insert(row.object.text_or(kName, ""));
   }

   int number = 1;

   while (taken.contains(message(kNewName, "_", number)))
   {
      number++;
   }

   return message(kNewName, "_", number);
}

// -- conditions of pages ----------------------------------------------------------------------------------------------

/// Self switches as they are stored: one alone, or a list in their own order.
json::Value checked_switches(const json::Value& value)
{
   std::vector<std::string> names;
   size_t count = 1;

   if (value.text() != nullptr)
   {
      names = {*value.text()};
   }
   else if (value.array() != nullptr)
   {
      names = value.array()->texts();
      count = value.array()->size();
   }

   const std::vector<std::string>& known = object_format::self_switches();
   std::erase_if(names, [&](const std::string& name) { return !contains(known, name); });

   if (names.size() != count)
   {
      throw DocumentError("a page's self switches are A, B, C or D (or a list of them)");
   }

   std::vector<std::string> sorted = known;
   std::erase_if(sorted, [&](const std::string& name) { return !contains(names, name); });
   return sorted.size() == 1 ? json::Value(sorted.front()) : json::Value(json::Array::of(sorted));
}

/// Checks a condition that is not empty.
/// @return its value as it is stored
json::Value checked_condition(const std::string& key, const json::Value& value)
{
   if (key == kSelf)
   {
      return checked_switches(value);
   }

   if (key == kValue)
   {
      object_checks::check_number(value, event_format::kLeastValue, event_format::kMostValue, "a page's value");
   }
   else if (key == kEqual && value != json::Value(true))
   {
      throw DocumentError("a page's equal is true or false");
   }
   else if (key != kEqual && (value.text() == nullptr || value.text()->empty()))
   {
      throw DocumentError(message("a page's ", key, " is a name from the scripts manifest"));
   }

   return value;
}

/// Changes the conditions of a page; null takes one away.
void set_conditions(json::Object& page, const json::Object& given)
{
   std::vector<std::string> unknown = given.keys();
   std::erase_if(unknown, [](const std::string& key) { return contains(kConditions, key); });
   std::ranges::sort(unknown);

   if (!unknown.empty())
   {
      throw DocumentError(message("page conditions have no ", join(unknown, ", "), " (known: ",
                                  join(kConditions, ", "), ")"));
   }

   json::Object when = page.child(kWhen) != nullptr ? *page.child(kWhen) : json::Object();

   for (const auto& [key, value] : given)
   {
      bool is_empty = value.is_null() || (key == kEqual && value == json::Value(false)) ||
                      (key == kSelf && (value.is("") || value == json::Value(json::Array())));
      put(when, key, is_empty ? json::Value() : checked_condition(key, value));
   }

   if (!when.contains(kVariable))
   {
      when.remove(kValue);
      when.remove(kEqual);
   }
   else if (!when.contains(kValue))
   {
      when.set(kValue, 1);
   }

   if (!when.contains(kFlag) && !when.contains(kVariable) && !when.contains(kSelf))
   {
      throw DocumentError("a page needs a condition: a flag, a variable or self switches");
   }

   page.set(kWhen, when);
}

void set_page_fields(json::Object& page, const json::Object& fields)
{
   object_checks::check_keys(fields, kPageFields, "a page has no field(s)");

   for (const auto& [key, value] : fields)
   {
      if (value.is_null() || (key == kHidden && value == json::Value(false)))
      {
         page.remove(key);
         continue;
      }

      page.set(key, object_checks::checked(key, value));

      // A page that replaces something shows the object.
      if (key != kHidden)
      {
         page.remove(kHidden);
      }
   }

   follow_route(page, fields);
   tidy_page(page);
}

} // namespace

const std::vector<std::string>& new_steps()
{
   static const std::vector<std::string> kSteps = {"turn random", "wait 60"};
   return kSteps;
}

// -- reading ----------------------------------------------------------------------------------------------------------

std::string Row::name() const
{
   return json::words(object.get(kName));
}

std::vector<Row> rows(const json::Object& map)
{
   std::vector<Row> found;
   const json::Array* list = map.array(kObjects);
   size_t count = list != nullptr ? list->size() : 0;

   for (size_t i = 0; i < count; i++)
   {
      if (const json::Object* object = (*list)[i].object())
      {
         found.push_back({static_cast<int>(i), *object});
      }
   }

   return found;
}

std::vector<Row> rows_at(const json::Object& map, Cell cell)
{
   std::vector<Row> found = rows(map);
   std::erase_if(found, [&](const Row& row) { return event_edits::cell_of(row.object) != cell; });
   return found;
}

std::optional<Row> find(const json::Object& map, int index)
{
   std::vector<Row> all = rows(map);
   auto found = std::ranges::find(all, index, &Row::index);
   return found != all.end() ? std::optional(*found) : std::nullopt;
}

json::Array pages(const json::Object& object)
{
   const json::Array* pages = object.array(kPages);
   return pages != nullptr ? *pages : json::Array();
}

json::Value value(const json::Object& object, const std::string& key)
{
   if (is_spotter_field(key))
   {
      return is_spotter(object) ? object.child(kSpotter)->get(key) : json::Value();
   }

   return object.get(key, defaults().get(key));
}

bool is_spotter(const json::Object& object)
{
   return object.child(kSpotter) != nullptr;
}

int facing(const json::Object& object)
{
   return direction::read(object.get("facing")).value_or(0);
}

std::vector<Cell> sight_cells(const json::Object& object)
{
   std::vector<Cell> cells;
   std::optional<Cell> cell = event_edits::cell_of(object);
   int64_t sight = is_spotter(object) ? object.child(kSpotter)->integer(kSight, 0) : 0;
   Cell step = direction::step(facing(object));

   for (int i = 1; cell && i <= sight; i++)
   {
      cells.push_back({cell->x + step.x * i, cell->y + step.y * i});
   }

   return cells;
}

// -- objects ----------------------------------------------------------------------------------------------------------

int add(json::Object& map, Cell cell, const std::optional<std::string>& name, const json::Object& fields)
{
   if (map.contains(kObjects) && map.array(kObjects) == nullptr)
   {
      throw DocumentError("\"objects\" must be a list; fix the map file by hand");
   }

   bool has_view = !map.get(kView).is_null();
   int most = has_view ? object_format::kMaxViewObjects : object_format::kMaxObjects;
   size_t count = map.contains(kObjects) ? map.array(kObjects)->size() : 0;

   if (count >= static_cast<size_t>(most))
   {
      throw DocumentError(message("this map has at most ", most, " objects (sprite slots 1-15; the walker has slot 0)",
                                  has_view ? "" : "; an object view allows more"));
   }

   std::string own_name = name.value_or(free_name(map));
   check_name(map, own_name);
   map.array_or_new(kObjects).add(json::Object{{kName, own_name}, {kAt, json::Array{cell.x, cell.y}},
                                               {kSprite, kNewSprite}});
   int index = static_cast<int>(count);

   if (!fields.empty())
   {
      set(map, index, fields);
   }

   return index;
}

void set(json::Object& map, int index, const json::Object& fields)
{
   json::Object& object = edit_object(map, index);
   object_checks::check_keys(fields, kFields, "an object has no field(s)");

   for (const auto& [key, given] : fields)
   {
      if (key == kSprite && given.is_null())
      {
         throw DocumentError("an object needs a sprite");
      }

      json::Value value = given.is_null() ? given : object_checks::checked(key, given);

      if (is_spotter_field(key))
      {
         json::Object spotter = is_spotter(object) ? *object.child(kSpotter) : json::Object();
         put(spotter, key, value);
         put(object, kSpotter, spotter.get(kSight).is_truthy() ? json::Value(spotter) : json::Value());
      }
      else
      {
         put(object, key, value);
      }
   }

   follow_route(object, fields);

   if (object.get(kMovement).is(object_format::kCustom) && !object.contains(kRoute))
   {
      object.set(kRoute, new_route());
   }

   tidy(object);
}

void rename(json::Object& map, int index, const std::string& name)
{
   edit_object(map, index);
   check_name(map, name, index);
   edit_object(map, index).set(kName, name);
}

void move(json::Object& map, int index, Cell cell)
{
   edit_object(map, index).set(kAt, json::Array{cell.x, cell.y});
}

std::vector<std::string> remove(json::Object& map, int index)
{
   edit_object(map, index);
   std::vector<std::string> shifted;

   for (const Row& row : rows(map))
   {
      if (row.index > index)
      {
         shifted.push_back(row.name());
      }
   }

   json::Array& list = *map.edit_array(kObjects);
   list.remove_at(static_cast<size_t>(index));

   if (list.empty())
   {
      map.remove(kObjects);
   }

   return shifted;
}

void set_route(json::Object& map, int index, Page page, const std::optional<Route>& route)
{
   json::Object& changed = edit_target(map, index, page);

   if (!route)
   {
      changed.remove(kRoute);

      if (changed.get(kMovement).is(object_format::kCustom))
      {
         changed.remove(kMovement);
      }

      if (!page)
      {
         tidy(changed);
      }

      return;
   }

   json::Object old = changed.child(kRoute) != nullptr ? *changed.child(kRoute) : json::Object();
   json::Object made = {
      {"steps", json::Array::of(route->steps)},
      {"repeat", route->repeats ? json::Value(*route->repeats) : old.get("repeat", true)},
      {"skip", route->skips ? json::Value(*route->skips) : old.get("skip", false)},
   };
   changed.set(kRoute, object_checks::checked(kRoute, made));
   changed.set(kMovement, object_format::kCustom);
   tidy_target(changed, page.has_value());
}

void set_option(json::Object& map, int index, Page page, const std::string& option, std::optional<bool> is_on)
{
   object_checks::check_option(option);
   json::Object& changed = edit_target(map, index, page);
   put(changed.child_or_new(kOptions), option, is_on ? json::Value(*is_on) : json::Value());

   if (!page)
   {
      tidy(changed);
   }
}

// -- pages ------------------------------------------------------------------------------------------------------------

int add_page(json::Object& map, int index, const json::Object& when, const json::Object& fields)
{
   json::Object& object = edit_object(map, index);

   if (pages(object).size() >= kMaxPages)
   {
      throw DocumentError(message("an object has at most ", kMaxPages, " pages"));
   }

   json::Object page;
   set_conditions(page, when);
   set_page_fields(page, fields);
   json::Array& list = object.array_or_new(kPages);
   list.add(page);
   return static_cast<int>(list.size()) - 1;
}

void set_page(json::Object& map, int index, int page, const std::optional<json::Object>& when,
              const json::Object& fields)
{
   json::Object& changed = edit_target(map, index, page);

   if (when)
   {
      set_conditions(changed, *when);
   }

   set_page_fields(changed, fields);
}

void move_page(json::Object& map, int index, int page, int place)
{
   std::vector<json::Value>& all = edit_page_list(map, index, page).edit_all();

   if (place < 0 || static_cast<size_t>(place) >= all.size())
   {
      throw DocumentError(message("a page index is 0-", all.size() - 1));
   }

   json::Value moved = all[static_cast<size_t>(page)];
   all.erase(all.begin() + page);
   all.insert(all.begin() + place, std::move(moved));
}

void remove_page(json::Object& map, int index, int page)
{
   json::Array& list = edit_page_list(map, index, page);
   list.remove_at(static_cast<size_t>(page));

   if (list.empty())
   {
      edit_object(map, index).remove(kPages);
   }
}

// -- the map ----------------------------------------------------------------------------------------------------------

void set_view(json::Object& map, const std::optional<std::vector<int64_t>>& view)
{
   if (!view)
   {
      size_t count = map.array(kObjects) != nullptr ? map.array(kObjects)->size() : 0;

      if (count > static_cast<size_t>(object_format::kMaxObjects))
      {
         throw DocumentError(message("the map lists ", count, " objects; without an object view at most ",
                                     object_format::kMaxObjects, " (remove some first)"));
      }

      map.remove(kView);
      return;
   }

   auto is_allowed = [](int64_t cells)
   {
      return cells >= 0 && cells <= CompiledMap::kMaxViewCells;
   };
   bool is_fine = view->size() == kViewSides.size() &&
                  std::ranges::all_of(*view, is_allowed) &&
                  std::ranges::any_of(*view, [](int64_t cells) { return cells > 0; });

   if (!is_fine)
   {
      throw DocumentError(message("an object view is [left, right, up, down], each 0-", CompiledMap::kMaxViewCells,
                                  ", one at least above 0"));
   }

   json::Array sides;
   std::ranges::for_each(*view, [&](int64_t cells) { sides.add(cells); });
   map.set(kView, sides);
}

void set_stacked(json::Object& map, bool is_allowed)
{
   put(map, kStacked, is_allowed ? json::Value(true) : json::Value());
}

} // namespace jasper::object_edits
