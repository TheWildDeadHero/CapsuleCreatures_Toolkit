/// @file
/// See event_edits.h.
#include "world_edits/event_edits.h"

#include <algorithm>
#include <bit>

#include "compilers/step_hooks.h"
#include "compilers/world_bindings.h"
#include "compilers/world_tree.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"
#include "worlds/direction.h"
#include "worlds/map_cells.h"
#include "worlds/world.h"

namespace jasper::event_edits
{

namespace
{

constexpr const char* kEvents = "events";
constexpr const char* kAt = "at";
constexpr const char* kArea = "area";
constexpr const char* kHooks = "step_hooks";

/// @name Keys of an event's fields
///@{
constexpr const char* kElevation = "elevation";
constexpr const char* kTo = "to";
constexpr const char* kWarp = "warp";
constexpr const char* kTrigger = "trigger";
constexpr const char* kDirection = "direction";
constexpr const char* kTransition = "transition";
constexpr const char* kDoorField = "door";
constexpr const char* kScript = "script";
constexpr const char* kVariable = "var";
constexpr const char* kValue = "value";
constexpr const char* kRun = "run";
constexpr const char* kFacing = "facing";
constexpr const char* kFlag = "flag";
///@}

/// What there is to know of a kind of events.
struct KindInfo
{
   const char* word;
   const char* key;                   ///< Its list in the map's "events".
   std::vector<std::string> fields;   ///< The fields one may have besides its cell.
};

const KindInfo& info(EventKind kind)
{
   static const std::array<KindInfo, kKinds.size()> kInfos = {{
      {"warp", "warps", {kElevation, kTo, kWarp, kTrigger, kDirection, kTransition, kDoorField}},
      {"trigger", "triggers", {kElevation, kScript, kVariable, kValue, kRun}},
      {"sign", "signs", {kElevation, kScript, kFacing, kFlag}},
   }};
   return kInfos[static_cast<size_t>(kind)];
}

/// A field as descriptions show it.
std::string shown(const json::Object& event, const char* key)
{
   return event.get(key).is_null() ? "None" : json::words(event.get(key));
}

std::string describe_warp(const json::Object& warp)
{
   std::string trigger = trigger_of(warp);
   std::string number = json::words(warp.get(kWarp, 0));
   std::string text = warp.get(kTo).is(event_format::kDynamic)
                         ? message("warp to a destination the game decides (warp ", number, ")")
                         : message("warp to ", shown(warp, kTo), " #", number);

   if (is_directed(trigger))
   {
      text += message(", ", trigger, " ", shown(warp, kDirection));
   }
   else if (trigger == kLanding)
   {
      text += ", a landing only";
   }

   text += warp.contains(kTransition) ? ", " + shown(warp, kTransition) : "";
   return text + (warp.contains(kDoorField) ? ", door " + shown(warp, kDoorField) : "");
}

std::string describe_trigger(const json::Object& trigger)
{
   std::string run = json::words(trigger.get(kRun, event_format::kStep));
   std::string condition = trigger.contains(kVariable) ? message(" while ", shown(trigger, kVariable), " == ",
                                                                  json::words(trigger.get(kValue, 0)))
                                                       : "";
   return message("trigger: ", shown(trigger, kScript), condition,
                  run == event_format::kStep ? "" : message(", runs at once (", run, ")"));
}

std::string describe_sign(const json::Object& sign)
{
   std::string facing = json::words(sign.get(kFacing, event_format::kAnyFacing));
   return message("sign: ", shown(sign, kScript), facing == event_format::kAnyFacing ? "" : ", facing " + facing,
                  sign.contains(kFlag) ? ", until " + shown(sign, kFlag) : "");
}

/// Refuses a value that is none of some names.
template <typename Names>
void check_name(const json::Object& fields, const char* key, const Names& names, const char* remark = "")
{
   const json::Value& value = fields.get(key);

   if (!value.is_null() && std::ranges::none_of(names, [&](std::string_view name) { return value.is(name); }))
   {
      std::vector<std::string> listed(names.begin(), names.end());
      throw DocumentError(message(key, " is one of ", join(listed, ", "), remark));
   }
}

/// Checks fields.
/// @return them with null where one is the default, for null takes a field away
json::Object checked(EventKind kind, const json::Object& fields)
{
   const KindInfo& known = info(kind);
   std::vector<std::string> unknown = fields.keys();
   std::erase_if(unknown, [&](const std::string& key) { return contains(known.fields, key); });
   std::ranges::sort(unknown);

   if (!unknown.empty())
   {
      throw DocumentError(message("a ", known.word, " has no field(s) ", join(unknown, ", "), " (known: ",
                                  join(known.fields, ", "), ")"));
   }

   const json::Value& elevation = fields.get(kElevation);
   const int64_t* level = elevation.integer();

   if (!elevation.is_null() && (level == nullptr || *level < 0 || *level > event_format::kMaxElevation))
   {
      throw DocumentError(message("elevation is 0 (any level) to ", event_format::kMaxElevation));
   }

   check_name(fields, kTransition, kTransitions, " (none given: the world's default)");
   check_name(fields, kTrigger, event_format::kWarpTriggers);
   check_name(fields, kDirection, direction::kNames);
   check_name(fields, kRun, kRuns);

   const json::Value& door = fields.get(kDoorField);

   if (!door.is_null() && DoorRule::reference(door) == nullptr)
   {
      throw DocumentError(message("a warp's door names a door asset (", DoorRule::kNameSpace, ":NAME)"));
   }

   json::Object made = fields;

   for (const auto& [key, value] : fields)
   {
      bool is_default = (key == kElevation && value == json::Value(0)) ||
                        (key == kRun && value.is(event_format::kStep));

      if (is_default)
      {
         made.set(key, nullptr);
      }
   }

   return made;
}

/// The list of events of a kind, for changing it, or null.
json::Array* edit_list(json::Object& map, EventKind kind)
{
   json::Object* events = map.edit_child(kEvents);
   return events != nullptr ? events->edit_array(info(kind).key) : nullptr;
}

/// An event, for changing it.
json::Object& edit_event(json::Object& map, EventKind kind, int index)
{
   json::Array* list = edit_list(map, kind);
   bool is_there = list != nullptr && index >= 0 && static_cast<size_t>(index) < list->size();
   json::Object* event = is_there ? list->edit(static_cast<size_t>(index)).edit_object() : nullptr;

   if (event == nullptr)
   {
      throw DocumentError(message("no ", word(kind), " ", index));
   }

   return *event;
}

/// The number of the warp another warp lands on, when it is one of a map's.
std::optional<int64_t> landing(const json::Object& warp, const std::string& map)
{
   json::Value number = warp.get(kWarp, 0);
   return warp.get(kTo).is(map) && number.integer() != nullptr ? std::optional(*number.integer()) : std::nullopt;
}

/// A warp that lands on one of a map's.
struct Lander
{
   std::string map;
   int number;
   int64_t lands_on;
};

std::vector<Lander> landers(World& world, const std::string& map_name)
{
   std::vector<Lander> found;

   for (const std::string& name : world.map_names())
   {
      std::vector<json::Object> warps;

      try
      {
         warps = events(world.map(name).data(), EventKind::Warp);
      }
      catch (const StudioError&)
      {
         // A map that can't be read has no warps to keep.
      }

      for (size_t i = 0; i < warps.size(); i++)
      {
         if (std::optional<int64_t> number = landing(warps[i], map_name))
         {
            found.push_back({name, static_cast<int>(i), *number});
         }
      }
   }

   return found;
}

std::string listed(const std::vector<Lander>& landers)
{
   std::vector<std::string> names;

   for (const Lander& one : landers)
   {
      names.push_back(message(one.map, " warp ", one.number));
   }

   return join(names, ", ");
}

/// Refuses to remove a warp others need.
void check_landings(World& world, const std::string& map_name, int index)
{
   std::vector<Lander> all = landers(world, map_name);
   std::vector<Lander> users;
   std::vector<Lander> later;

   std::ranges::copy_if(all, std::back_inserter(users), [&](const Lander& one)
   {
      bool is_itself = one.map == map_name && one.number == index;
      return one.lands_on == index && !is_itself;
   });
   std::ranges::copy_if(all, std::back_inserter(later), [&](const Lander& one)
   {
      return one.map != map_name && one.lands_on > index;
   });

   if (!users.empty())
   {
      throw DocumentError(message(map_name, " warp ", index, " is where ", listed(users),
                                  " land(s); point them elsewhere first"));
   }

   if (!later.empty())
   {
      throw DocumentError(message(listed(later), " land(s) on later warps of ", map_name, ", whose numbers would "
                                  "change; remove the map's last warps first, or point them elsewhere"));
   }
}

/// Lets a map's own warps that land after a removed one follow it.
void renumber(json::Object& map, const std::string& map_name, int removed)
{
   std::vector<json::Object> warps = events(map, EventKind::Warp);

   for (size_t i = 0; i < warps.size(); i++)
   {
      std::optional<int64_t> number = landing(warps[i], map_name);

      if (number && *number > removed)
      {
         edit_event(map, EventKind::Warp, static_cast<int>(i)).set(kWarp, *number - 1);
      }
   }
}

/// Whether a cell has collision; nothing on an unpainted one.
std::optional<bool> is_blocked(const json::Object& map, Cell cell)
{
   std::optional<int64_t> found = map_cells::get_attribute(map, cell);
   return found ? std::optional(attribute_cell::get(*found, AttributeField::Collision) != 0) : std::nullopt;
}

/// The problems of one event that is walked on.
std::vector<std::string> walked_problems(const json::Object& map, const Row& row, const std::set<std::string>& waiting)
{
   std::vector<std::string> found;
   std::optional<Cell> cell = cell_of(row.event);

   if (!cell)
   {
      return found;
   }

   std::string trigger = row.kind == EventKind::Warp ? trigger_of(row.event) : "";

   // A door is opened from the cell before it, and a landing is never fired: both may be blocked.
   bool is_walked_on = trigger != kDoor && trigger != kLanding;

   if (is_walked_on && is_blocked(map, *cell).value_or(false))
   {
      found.push_back(message("warning: ", word(row.kind), " ", row.index,
                              " is on a cell with collision; the walker can never arrive there"));
   }

   if (row.kind == EventKind::Trigger)
   {
      if (std::optional<std::string> problem = immediate_problem(row.event, waiting))
      {
         found.push_back(message("error: trigger ", row.index, ": ", *problem));
      }
   }

   std::optional<int> way = direction::read(row.event.get(kDirection));

   if (trigger == kDoor && way)
   {
      Cell step = direction::step(*way);
      Cell front = {cell->x - step.x, cell->y - step.y};

      if (is_blocked(map, front).value_or(true))
      {
         found.push_back(message("warning: door warp ", row.index, " is opened from ", front.x, ", ", front.y,
                                 ", which the walker cannot stand on"));
      }
   }

   return found;
}

} // namespace

// -- reading ----------------------------------------------------------------------------------------------------------

std::string word(EventKind kind)
{
   return info(kind).word;
}

std::vector<json::Object> events(const json::Object& map, EventKind kind)
{
   const json::Object* all = map.child(kEvents);
   const json::Array* list = all != nullptr ? all->array(info(kind).key) : nullptr;
   std::vector<json::Object> found;

   if (list != nullptr)
   {
      std::ranges::transform(*list, std::back_inserter(found), [](const json::Value& entry)
      {
         return entry.object() != nullptr ? *entry.object() : json::Object();
      });
   }

   return found;
}

std::vector<Row> rows(const json::Object& map)
{
   std::vector<Row> found;

   for (EventKind kind : kKinds)
   {
      std::vector<json::Object> listed = events(map, kind);

      for (size_t i = 0; i < listed.size(); i++)
      {
         found.push_back({kind, static_cast<int>(i), std::move(listed[i])});
      }
   }

   return found;
}

std::vector<Row> rows_at(const json::Object& map, Cell cell)
{
   std::vector<Row> found = rows(map);
   std::erase_if(found, [&](const Row& row) { return cell_of(row.event) != cell; });
   return found;
}

std::optional<Cell> cell_of(const json::Object& entry)
{
   constexpr size_t kNumbers = 2;
   const json::Array* at = entry.array(kAt);

   if (at == nullptr || at->size() != kNumbers || (*at)[0].integer() == nullptr || (*at)[1].integer() == nullptr)
   {
      return std::nullopt;
   }

   return Cell{static_cast<int>(*(*at)[0].integer()), static_cast<int>(*(*at)[1].integer())};
}

std::string trigger_of(const json::Object& warp)
{
   return json::words(warp.get(kTrigger, event_format::kStep));
}

bool is_directed(std::string_view trigger)
{
   return trigger == "press" || trigger == kArrow || trigger == kDoor;
}

std::string describe(EventKind kind, const json::Object& event)
{
   std::string level = event.get(kElevation).is_truthy() ? message(" (level ", shown(event, kElevation), ")") : "";

   switch (kind)
   {
   case EventKind::Warp:
      return describe_warp(event) + level;

   case EventKind::Trigger:
      return describe_trigger(event) + level;

   case EventKind::Sign:
      break;
   }

   return describe_sign(event) + level;
}

std::optional<std::string> immediate_problem(const json::Object& trigger, const std::set<std::string>& waiting)
{
   const std::string* script = trigger.text(kScript);

   if (!trigger.get(kRun).is(event_format::kImmediate) || script == nullptr || !waiting.contains(*script))
   {
      return std::nullopt;
   }

   return *script + " may wait (a message, a delay, a walk...); an immediate trigger runs its script to its end at "
                    "once: run it on step, or move the waiting part to a script it starts";
}

// -- events -----------------------------------------------------------------------------------------------------------

int add(json::Object& map, EventKind kind, Cell cell, const json::Object& fields)
{
   json::Object event = {{kAt, json::Array{cell.x, cell.y}}};

   for (const auto& [key, value] : checked(kind, fields))
   {
      if (!value.is_null())
      {
         event.set(key, value);
      }
   }

   if (map.contains(kEvents) && map.child(kEvents) == nullptr)
   {
      throw DocumentError("\"events\" must be an object; fix the map file by hand");
   }

   json::Array& list = map.child_or_new(kEvents).array_or_new(info(kind).key);
   list.add(event);
   return static_cast<int>(list.size()) - 1;
}

void set(json::Object& map, EventKind kind, int index, const json::Object& fields)
{
   json::Object& event = edit_event(map, kind, index);

   for (const auto& [key, value] : checked(kind, fields))
   {
      if (value.is_null())
      {
         event.remove(key);
      }
      else
      {
         event.set(key, value);
      }
   }

   if (kind == EventKind::Warp && !is_directed(trigger_of(event)))
   {
      event.remove(kDirection);

      if (trigger_of(event) == event_format::kStep)
      {
         event.remove(kTrigger);
      }
   }

   if (kind == EventKind::Trigger && !event.contains(kVariable))
   {
      event.remove(kValue);
   }
}

void move(json::Object& map, EventKind kind, int index, Cell cell)
{
   edit_event(map, kind, index).set(kAt, json::Array{cell.x, cell.y});
}

void remove(World& world, const std::string& map_name, EventKind kind, int index)
{
   Document& document = world.map(map_name);

   if (index < 0 || static_cast<size_t>(index) >= events(document.data(), kind).size())
   {
      throw DocumentError(message("no ", word(kind), " ", index));
   }

   if (kind == EventKind::Warp)
   {
      check_landings(world, map_name, index);
   }

   json::Object& map = document.edit_data();
   edit_list(map, kind)->remove_at(static_cast<size_t>(index));

   if (kind == EventKind::Warp)
   {
      renumber(map, map_name, index);
   }

   if (rows(map).empty())
   {
      map.remove(kEvents);
   }
}

// -- the map ----------------------------------------------------------------------------------------------------------

std::string area(const json::Object& map, const std::string& name)
{
   return map.text_or(kArea, name);
}

void set_area(json::Object& map, const std::string& name, const std::optional<std::string>& root)
{
   if (root && *root != name)
   {
      map.set(kArea, *root);
   }
   else
   {
      map.remove(kArea);
   }
}

void set_unpainted(json::Object& map, bool is_allowed)
{
   if (is_allowed)
   {
      map.set(kUnpainted, true);
   }
   else
   {
      map.remove(kUnpainted);
   }
}

// -- the world --------------------------------------------------------------------------------------------------------

std::vector<const json::Object*> hooks(const json::Object& world)
{
   return world.objects(kHooks);
}

std::string describe_hook(const json::Object& hook)
{
   return message(json::words(hook.get("name")), ": every ", json::words(hook.get("period")), " steps",
                  hook.contains("phase") ? ", phase " + json::words(hook.get("phase")) : "");
}

void add_hook(json::Object& world, const std::string& name, int64_t period)
{
   if (!is_identifier(name))
   {
      throw DocumentError(json::repr(name) + " is not an identifier");
   }

   std::vector<const json::Object*> known = hooks(world);

   if (std::ranges::any_of(known, [&](const json::Object* hook) { return hook->get("name").is(name); }))
   {
      throw DocumentError(message("step hook ", json::repr(name), " exists already"));
   }

   if (period < 1 || period > StepHook::kMaxPeriod || !std::has_single_bit(static_cast<uint64_t>(period)))
   {
      throw DocumentError(message("period must be a power of two, 1-", StepHook::kMaxPeriod));
   }

   world.array_or_new(kHooks).add(json::Object{{"name", name}, {"period", period}});
}

void remove_hook(json::Object& world, const std::string& name)
{
   json::Array* list = world.edit_array(kHooks);
   size_t count = list != nullptr ? list->size() : 0;

   for (size_t i = 0; i < count; i++)
   {
      const json::Object* hook = (*list)[i].object();

      if (hook != nullptr && hook->get("name").is(name))
      {
         list->remove_at(i);

         if (list->empty())
         {
            world.remove(kHooks);
         }

         return;
      }
   }

   throw DocumentError("no step hook " + json::repr(name));
}

// -- problems ---------------------------------------------------------------------------------------------------------

std::vector<std::string> problems(World& world, const std::optional<std::string>& error,
                                  const std::set<std::string>& waiting, const std::vector<std::string>& maps)
{
   std::vector<std::string> found;

   if (error)
   {
      found.push_back("error: " + *error);
   }

   for (const std::string& name : maps)
   {
      if (world.map_problem(name))
      {
         continue;
      }

      const json::Object& map = world.map(name).data();

      for (const Row& row : rows(map))
      {
         if (row.kind == EventKind::Sign)
         {
            continue;
         }

         for (const std::string& problem : walked_problems(map, row, waiting))
         {
            auto [level, words] = split_once(problem, ' ');
            found.push_back(message(level, " map ", name, ": ", words));
         }
      }
   }

   return found;
}

} // namespace jasper::event_edits
