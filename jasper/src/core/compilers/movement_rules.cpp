/// @file
/// See movement_rules.h.
#include "compilers/movement_rules.h"

#include <algorithm>

#include "compilers/manifests.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "worlds/direction.h"
#include "worlds/map_format.h"

namespace jasper
{

namespace
{

const manifests::Keys kVehicleKeys = {"name", "speeds", "can_run", "first_animation", "passable", "dismount",
                                      "turn_frames", "bumps", "keeps_moving"};
const manifests::Keys kSpeedKeys = {"walk", "run"};
const manifests::Keys kBehaviorKeys = {"name", "solid", "passable", "slide", "ledge", "push", "walls", "counter"};
const manifests::Keys kElevationKeys = {"name", "meets", "on_arrive", "priority"};

constexpr int kMeetsAll = (1 << Elevation::kCount) - 1;

/// True or false.
bool flag(const json::Object& fields, std::string_view key, bool missing, const std::string& where)
{
   json::Value value = fields.get(key, missing);

   if (value.flag() == nullptr)
   {
      throw ManifestError(message(where, ": ", key, " must be true or false"));
   }

   return *value.flag();
}

int speed(const json::Object& speeds, std::string_view key, int missing, const std::string& where)
{
   std::optional<int64_t> found = speeds.get(key, missing).whole();

   if (!found || std::ranges::find(VehicleClass::kSpeeds, *found) == VehicleClass::kSpeeds.end())
   {
      throw ManifestError(message(where, ": speeds ", key, " is pixels per frame, one of 1, 2, 4, 8"));
   }

   return static_cast<int>(*found);
}

VehicleClass read_vehicle(const json::Value& value, const std::string& name, bool is_foot, const std::string& where)
{
   const json::Object& fields = manifests::check_keys(value, kVehicleKeys, where);
   json::Value given_speeds = fields.get("speeds", json::Object());
   std::string where_speeds = where + " speeds";
   const json::Object& speeds = manifests::check_keys(given_speeds, kSpeedKeys, where_speeds);

   VehicleClass made;
   made.name = name;
   made.walk = speed(speeds, "walk", VehicleClass::kDefaultWalk, where);
   made.run = speed(speeds, "run", VehicleClass::kDefaultRun, where);
   made.can_run = flag(fields, "can_run", true, where);
   made.first_animation = manifests::integer(fields.get("first_animation", 0), 0, VehicleClass::kMaxFirstAnimation,
                                             where + " first_animation");

   if (made.first_animation % VehicleClass::kAnimationSet != 0)
   {
      throw ManifestError(message(where, ": first_animation must be a multiple of ", VehicleClass::kAnimationSet,
                                  " (sets go down, up, left, right)"));
   }

   if (const json::Value& passable = fields.get("passable"); !passable.is_null())
   {
      const json::Array* behaviors = passable.array();

      if (behaviors == nullptr || behaviors->texts().size() != behaviors->size())
      {
         throw ManifestError(where + ": passable lists behavior names");
      }

      made.passable = behaviors->texts();
   }

   json::Value dismount = fields.get("dismount", false);

   if (dismount.flag() == nullptr || (*dismount.flag() && is_foot))
   {
      throw ManifestError(where + ": dismount must be true or false (and class 0, on foot, has nothing to leave)");
   }

   made.dismounts = *dismount.flag();
   made.turn_frames = manifests::integer(fields.get("turn_frames", 0), 0, VehicleClass::kMaxTurnFrames,
                                         where + " turn_frames");
   made.bumps = flag(fields, "bumps", false, where);
   made.keeps_moving = flag(fields, "keeps_moving", false, where);
   return made;
}

Behavior read_behavior(const json::Object& fields, const std::string& name, const std::vector<std::string>& vehicles,
                       const std::string& where)
{
   Behavior made{name, 0, 0, 0, 0};
   int kinds = 0;

   for (size_t kind = 1; kind < Behavior::kKinds.size(); kind++)
   {
      if (fields.get(Behavior::kKinds[kind]).is_truthy())
      {
         made.kind = made.kind == 0 ? static_cast<int>(kind) : made.kind;
         kinds++;
      }
   }

   if (kinds > 1)
   {
      throw ManifestError(where + ": slide, ledge, push and counter exclude each other");
   }

   std::optional<int> passable = name_mask(fields.get("passable", json::Array::of(vehicles)), vehicles);

   if (!passable)
   {
      throw ManifestError(message(where, ": passable lists vehicle classes (", join(vehicles, ", "), ")"));
   }

   made.classes = fields.get("solid").is_truthy() ? 0 : *passable;
   std::string_view word = Behavior::kKinds[static_cast<size_t>(made.kind)];

   if (Behavior::is_directed(word))
   {
      std::optional<int> way = direction::read(fields.get(word));

      if (!way)
      {
         throw ManifestError(message(where, ": ", word, " needs a direction (", direction::kListed, ")"));
      }

      made.direction = *way;
   }

   json::Value sides = fields.get("walls", json::Array());
   bool are_sides = sides.array() != nullptr;

   for (size_t i = 0; are_sides && i < sides.array()->size(); i++)
   {
      std::optional<int> side = direction::read((*sides.array())[i]);
      are_sides = side && (made.walls & 1 << *side) == 0;
      made.walls |= side ? 1 << *side : 0;
   }

   if (!are_sides)
   {
      throw ManifestError(message(where, ": walls lists directions (", direction::kListed, "), each once"));
   }

   return made;
}

/// The default levels with the sprite priorities older worlds give.
json::Array levels_from_priorities(const json::Object& world)
{
   json::Value given = world.get("elevation_priority", json::Array::repeat(Elevation::kDefaultPriority,
                                                                           Elevation::kCount));

   if (given.array() == nullptr || given.array()->size() != static_cast<size_t>(Elevation::kCount))
   {
      throw ManifestError("world: elevation_priority needs 16 sprite priorities (0-3)");
   }

   std::vector<int> priorities;

   for (const json::Value& value : *given.array())
   {
      priorities.push_back(manifests::integer(value, 0, kMaxPriority, "world elevation_priority"));
   }

   return Elevation::defaults(priorities);
}

/// The levels a level meets, a bit each.
int read_meets(const json::Object& fields, int level, const std::vector<std::string>& names, const std::string& where)
{
   json::Value given = fields.get("meets", Elevation::kSame);

   if (given.is(Elevation::kAll))
   {
      return kMeetsAll;
   }

   // A level always meets itself.
   int mask = 1 << level;

   if (given.is(Elevation::kSame))
   {
      return mask;
   }

   if (given.array() == nullptr)
   {
      throw ManifestError(where + ": meets is \"all\", \"same\" or a list of levels");
   }

   for (const json::Value& value : *given.array())
   {
      int64_t other = value.text() != nullptr ? index_of(names, *value.text())
                                              : value.integer() != nullptr ? *value.integer() : -1;

      if (other < 0 || other >= Elevation::kCount)
      {
         throw ManifestError(message(where, ": meets lists levels 0-", Elevation::kCount - 1, " or level names, got ",
                                     json::repr(value)));
      }

      mask |= 1 << other;
   }

   return mask;
}

} // namespace

std::optional<int> name_mask(const json::Value& value, const std::vector<std::string>& known)
{
   if (value.array() == nullptr)
   {
      return std::nullopt;
   }

   int mask = 0;

   for (const json::Value& name : *value.array())
   {
      int index = name.text() != nullptr ? index_of(known, *name.text()) : -1;

      if (index < 0)
      {
         return std::nullopt;
      }

      // A repeated name adds its bit again, as the engine's tools do.
      mask += 1 << index;
   }

   return mask;
}

// -- movement modes ---------------------------------------------------------------------------------------------------

std::vector<std::string> VehicleClass::names(const json::Object& world)
{
   json::Value listed = world.get("vehicle_classes", json::Array{kOnFoot});
   std::vector<std::string> found;

   if (listed.array() != nullptr)
   {
      for (const json::Value& value : *listed.array())
      {
         const json::Value& name = value.object() != nullptr ? value.object()->get("name") : value;
         found.push_back(name.text() != nullptr ? *name.text() : "");
      }
   }

   return found;
}

std::vector<VehicleClass> VehicleClass::read(const json::Object& world)
{
   json::Value listed = world.get("vehicle_classes", json::Array{kOnFoot});
   std::vector<std::string> all = names(world);

   if (all.empty() || all.size() > static_cast<size_t>(kMaxClasses) || contains(all, "") ||
       distinct(all).size() != all.size())
   {
      throw ManifestError(message("world: vehicle_classes needs 1-", kMaxClasses,
                                  " distinct names (class 0 is on foot)"));
   }

   std::vector<VehicleClass> classes;

   for (size_t i = 0; i < all.size(); i++)
   {
      const json::Value& value = (*listed.array())[i];
      json::Value fields = value.text() == nullptr ? value : json::Value(json::Object{{"name", value}});
      classes.push_back(read_vehicle(fields, all[i], i == 0, message("world vehicle class ", i, " (", all[i], ")")));
   }

   return classes;
}

// -- behaviors --------------------------------------------------------------------------------------------------------

bool Behavior::is_directed(std::string_view kind)
{
   return kind == "ledge" || kind == "push";
}

std::vector<Behavior> Behavior::read(const json::Object& world, const std::vector<VehicleClass>& vehicles)
{
   json::Value given = world.get("behaviors", json::Array{json::Object{{"name", kDefaultBehavior}}});
   const json::Array* listed = given.array();

   if (listed == nullptr || listed->empty() || listed->size() > static_cast<size_t>(kMaxBehaviors))
   {
      throw ManifestError(message("world: behaviors needs 1-", kMaxBehaviors, " entries"));
   }

   std::vector<std::string> classes;
   std::ranges::transform(vehicles, std::back_inserter(classes), &VehicleClass::name);
   std::vector<Behavior> behaviors;
   std::vector<std::string> names;

   for (const json::Value& value : *listed)
   {
      std::string where = message("world behavior ", behaviors.size());
      const json::Object& fields = manifests::check_keys(value, kBehaviorKeys, where);
      std::string name = fields.text_or("name", "");

      if (name.empty() || contains(names, name))
      {
         throw ManifestError(where + ": needs a unique name");
      }

      if (names.empty() && name != kDefaultBehavior)
      {
         throw ManifestError(message("world: behavior 0 must be \"", kDefaultBehavior,
                                     "\" (cells without a behavior use it)"));
      }

      names.push_back(name);
      behaviors.push_back(read_behavior(fields, name, classes, where));
   }

   // A class with its own list enters only those behaviors, and only where they let it.
   for (size_t k = 0; k < vehicles.size(); k++)
   {
      if (!vehicles[k].passable)
      {
         continue;
      }

      const std::vector<std::string>& passable = *vehicles[k].passable;

      for (const std::string& name : passable)
      {
         if (!contains(names, name))
         {
            throw ManifestError(message("world vehicle class ", k, " (", vehicles[k].name,
                                        "): passable: unknown behavior ", json::repr(name)));
         }
      }

      for (Behavior& behavior : behaviors)
      {
         if (!contains(passable, behavior.name))
         {
            behavior.classes &= ~(1 << k);
         }
      }
   }

   return behaviors;
}

// -- levels -----------------------------------------------------------------------------------------------------------

json::Array Elevation::defaults(const std::vector<int>& priorities)
{
   json::Array levels;

   for (int level = 0; level < kCount; level++)
   {
      bool is_any = level == 0;
      bool is_bridge = level == kCount - 1;
      std::string name = is_any ? "any" : is_bridge ? "bridge" : message("level ", level);
      int priority = priorities.empty() ? kDefaultPriority : priorities[static_cast<size_t>(level)];
      levels.add(json::Object{{"name", name}, {"meets", is_any || is_bridge ? kAll : kSame},
                              {"on_arrive", is_bridge ? kKeep : kTake}, {"priority", priority}});
   }

   return levels;
}

std::vector<Elevation> Elevation::read(const json::Object& world)
{
   bool is_given = !world.get("elevations").is_null();
   json::Value given = is_given ? world.get("elevations") : json::Value(levels_from_priorities(world));

   if (is_given && world.contains("elevation_priority"))
   {
      throw ManifestError("world: elevations holds the sprite priorities; leave out elevation_priority");
   }

   const json::Array* listed = given.array();

   if (listed == nullptr || listed->size() != static_cast<size_t>(kCount))
   {
      throw ManifestError(message("world: elevations needs ", kCount, " levels (a cell's 4 elevation bits)"));
   }

   std::vector<std::string> names;

   for (const json::Value& value : *listed)
   {
      std::string where = message("world elevation ", names.size());
      const json::Object& fields = manifests::check_keys(value, kElevationKeys, where);
      std::string name = fields.text_or("name", "");

      if (trimmed(name).empty() || contains(names, name) || name == kAll || name == kSame)
      {
         throw ManifestError(where + ": needs a unique name (not 'all' or 'same')");
      }

      names.push_back(name);
   }

   std::vector<Elevation> levels;

   for (int level = 0; level < kCount; level++)
   {
      const std::string& name = names[static_cast<size_t>(level)];
      const json::Object& fields = *(*listed)[static_cast<size_t>(level)].object();
      std::string where = message("world elevation ", level, " (", name, ")");
      int meets = read_meets(fields, level, names, where);
      json::Value arrive = fields.get("on_arrive", kTake);

      if (!arrive.is(kTake) && !arrive.is(kKeep))
      {
         throw ManifestError(where + ": on_arrive is \"take\" or \"keep\"");
      }

      levels.push_back({name, meets, arrive.is(kKeep),
                        manifests::integer(fields.get("priority", kDefaultPriority), 0, kMaxPriority,
                                           where + " priority")});
   }

   return levels;
}

} // namespace jasper
