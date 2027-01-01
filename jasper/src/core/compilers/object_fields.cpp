/// @file
/// See object_fields.h.
#include "compilers/object_fields.h"

#include <algorithm>

#include "json/json_text.h"
#include "text.h"
#include "worlds/direction.h"

namespace jasper
{

using manifests::refuse;

namespace object_format
{

const std::vector<std::string>& movements()
{
   static const std::vector<std::string> kMovements = {
      "static", "look_around", "wander", "pace_vertical", "pace_horizontal", kSchedule, "approach", kCustom, "turn",
      "roam", "rotate", "patrol", "circuit", "mirror", "in_place", "invisible"};
   return kMovements;
}

const std::vector<std::string>& triggers()
{
   static const std::vector<std::string> kTriggers = {"action", "player_touch", "event_touch", "autorun", "parallel"};
   return kTriggers;
}

const std::map<std::string, manifests::Keys>& movement_settings()
{
   static const std::map<std::string, manifests::Keys> kSettings = {
      {"static", {"keep_facing"}}, {"turn", {"choices", "delays", "watch_runner"}}, {"roam", {"choices", "delays"}},
      {"rotate", {"clockwise", "watch_runner"}}, {"patrol", {}}, {"circuit", {"legs"}},
      {"mirror", {"facing", "keep_to"}}, {"in_place", {"pace"}}, {"invisible", {}}};
   return kSettings;
}

const std::vector<std::string>& delays()
{
   static const std::vector<std::string> kDelays = {"medium", "short"};
   return kDelays;
}

const std::vector<std::string>& paces()
{
   static const std::vector<std::string> kPaces = {"slow", "walk", "jog", "run"};
   return kPaces;
}

const std::vector<std::string>& self_switches()
{
   static const std::vector<std::string> kSwitches = {"A", "B", "C", "D"};
   return kSwitches;
}

} // namespace object_format

namespace
{

using namespace object_format;

constexpr std::string_view kSpritePrefix = "sprite:";
constexpr size_t kMaxRoutes = 0xFFFE;
const manifests::Keys kRouteKeys = {"steps", "repeat", "skip"};

/// @name How a movement's settings are packed
///@{
constexpr int kTwoChoicesFlag = 1;
constexpr int kClockwiseFlag = 1;
constexpr int kWatchRunnerFlag = 0x40;
constexpr int kKeepFacingFlag = 0x80;
constexpr int kDelaysShift = 4;
constexpr int kLegShift = 2;
constexpr int kMirrorClassShift = 2;
///@}

/// The last vehicle class a mirror can keep to.
constexpr int kMaxMirrorClass = 6;

/// A list of directions in one number.
int packed_directions(const json::Value& value, const std::vector<size_t>& counts, const std::string& problem)
{
   const json::Array* listed = value.array();

   if (listed == nullptr || std::ranges::find(counts, listed->size()) == counts.end())
   {
      refuse(problem);
   }

   int packed = 0;
   int shift = 0;

   for (const json::Value& entry : *listed)
   {
      std::optional<int> direction = direction::read(entry);

      if (!direction)
      {
         refuse(problem);
      }

      packed |= *direction << shift;
      shift += kLegShift;
   }

   return packed;
}

int movement_type(const json::Value& value, const std::string& where)
{
   if (value.is(kSchedule))
   {
      refuse(where, ": movement 'schedule' needs the world clock (C-05), which is not built yet");
   }

   int index = manifests::place_in(movements(), value);

   if (index < 0)
   {
      std::vector<std::string> known = movements();
      std::erase(known, kSchedule);
      refuse(where, ": movement must be one of ", join(known, ", "), ", got ", json::repr(value));
   }

   return index;
}

int read_range(const json::Value& value, const std::string& where)
{
   const json::Array* sides = value.array();

   if (sides == nullptr || sides->size() != kPairSize)
   {
      refuse(where, ": range must be [x, y]");
   }

   int x = manifests::integer((*sides)[0], 0, kMaxRange, where + " range");
   int y = manifests::integer((*sides)[1], 0, kMaxRange, where + " range");
   return x | y << kRangeRowShift;
}

} // namespace

ObjectFields::ObjectFields(const WorldNames& names, const std::vector<std::string>& vehicles, Routes& routes)
   : names_(names), vehicles_(vehicles), routes_(routes)
{
}

uint32_t ObjectFields::sprite(const json::Value& value, const std::string& where)
{
   if (value.text() == nullptr || !value.text()->starts_with(kSpritePrefix))
   {
      refuse(where, ": sprite must be a sprite asset reference, 'sprite:NAME'");
   }

   return manifests::asset_key("sprite", value.text()->substr(kSpritePrefix.size()), where + " sprite");
}

int ObjectFields::facing(const json::Value& value, const std::string& where)
{
   std::optional<int> facing = direction::read(value);

   if (!facing)
   {
      refuse(where, ": facing must be one of ", direction::kListed, ", got ", json::repr(value));
   }

   return *facing;
}

int ObjectFields::trigger(const json::Value& value, const std::string& where)
{
   int index = manifests::place_in(triggers(), value);

   if (index < 0)
   {
      refuse(where, ": trigger must be one of ", join(triggers(), ", "), ", got ", json::repr(value));
   }

   return index;
}

int ObjectFields::options(const json::Value& value, const std::string& where)
{
   if (value.object() == nullptr)
   {
      refuse(where, ": options must be an object");
   }

   const auto& known = route_compiler::kOptions;
   int bits = route_compiler::kDefaultOptions;

   for (const auto& [key, setting] : *value.object())
   {
      auto option = std::ranges::find_if(known, [&key = key](const auto& entry) { return key == entry.first; });

      if (option == known.end())
      {
         std::vector<std::string> names;
         std::ranges::transform(known, std::back_inserter(names), [](const auto& entry) { return entry.first; });
         refuse(where, " options: unknown option ", json::repr(key), " (", join(names, ", "), ")");
      }

      if (setting.flag() == nullptr)
      {
         refuse(where, " options: ", key, " must be true or false");
      }

      bits = *setting.flag() ? bits | option->second : bits & ~option->second;
   }

   return bits;
}

int ObjectFields::motion(const json::Object& fields, const std::string& where)
{
   int speed = manifests::integer(fields.get("speed", kDefaultSpeed), 1, route_compiler::kMaxSpeed, where + " speed");
   int frequency = manifests::integer(fields.get("frequency", kDefaultFrequency), 1, route_compiler::kMaxFrequency,
                                      where + " frequency");
   return speed | frequency << kFrequencyShift;
}

ObjectMovement ObjectFields::movement(const json::Object& fields, const std::string& where, const ObjectMovement& base)
{
   ObjectMovement found = base;
   found.route = kNoRoute;

   if (fields.contains("movement"))
   {
      found.movement = movement_type(fields.get("movement"), where + " movement");
   }

   if (fields.contains("range"))
   {
      found.range = read_range(fields.get("range"), where);
   }

   bool is_custom = movements()[static_cast<size_t>(found.movement)] == kCustom;

   if (fields.contains("route"))
   {
      if (!is_custom)
      {
         refuse(where, ": a route needs movement 'custom'");
      }

      found.route = add_route(fields.get("route"), where);
   }
   else if (is_custom)
   {
      if (base.route == kNoRoute)
      {
         refuse(where, ": movement 'custom' needs a route");
      }

      found.route = base.route;
   }

   if (fields.contains("movement") || fields.contains("movement_args"))
   {
      read_settings(fields.get("movement_args"), where, found);
   }

   return found;
}

int ObjectFields::add_route(const json::Value& value, const std::string& where)
{
   std::string place = where + " route";
   const json::Object& fields = manifests::check_keys(value, kRouteKeys, place);
   const json::Array* steps = fields.array("steps");

   if (steps == nullptr || steps->empty())
   {
      refuse(place, ": steps must be a non-empty list");
   }

   bool repeats = manifests::flag(fields, "repeat", place, true);
   bool skips = manifests::flag(fields, "skip", place);

   // The messages of names say where they are already; those of the route itself do not.
   struct NameError : StudioError
   {
      using StudioError::StudioError;
   };

   auto named = [](auto look_up)
   {
      try
      {
         return look_up();
      }
      catch (const ManifestError& e)
      {
         throw NameError(e.what());
      }
   };

   route_compiler::Lookup lookup;
   lookup.flag = [&](const std::string& name) { return named([&] { return names_.flag(name, place); }); };
   lookup.sprite = [&](const std::string& name) { return named([&] { return sprite(name, place); }); };
   std::vector<uint8_t> code;

   try
   {
      std::vector<std::vector<std::string>> words;
      std::ranges::transform(*steps, std::back_inserter(words), route_compiler::words);
      code = route_compiler::compile(words, repeats, skips, lookup);
   }
   catch (const ManifestError& e)
   {
      refuse(place, ": ", e.what());
   }
   catch (const NameError& e)
   {
      refuse(e.what());
   }

   std::string bytes(code.begin(), code.end());
   auto known = route_index_.find(bytes);

   if (known != route_index_.end())
   {
      return known->second;
   }

   if (routes_.size() >= kMaxRoutes)
   {
      refuse("more than ", kMaxRoutes, " move routes in one map");
   }

   int index = static_cast<int>(routes_.size());
   route_index_.emplace(bytes, index);
   routes_.push_back(std::move(code));
   return index;
}

void ObjectFields::read_settings(const json::Value& value, const std::string& where, ObjectMovement& found) const
{
   const std::string& movement = movements()[static_cast<size_t>(found.movement)];

   if (value.object() == nullptr && !value.is_null())
   {
      refuse(where, ": movement_args must be an object");
   }

   const json::Object given = value.is_null() ? json::Object() : *value.object();
   std::string place = where + " movement_args";
   auto allowed = movement_settings().find(movement);

   if (!given.empty() && allowed == movement_settings().end())
   {
      refuse(where, ": movement ", json::repr(movement), " takes no movement_args");
   }

   std::vector<std::string> unknown = given.keys();
   std::erase_if(unknown, [&](const std::string& key) { return allowed->second.contains(key); });
   std::ranges::sort(unknown);

   if (!unknown.empty())
   {
      const manifests::Keys& known = allowed->second;
      std::string takes = known.empty() ? "nothing" : join({known.begin(), known.end()}, ", ");
      refuse(place, ": ", movement, " takes ", takes, ", not ", join(unknown, ", "));
   }

   bool watches = manifests::flag(given, "watch_runner", place);
   bool is_clockwise = manifests::flag(given, "clockwise", place);
   bool keeps_facing = manifests::flag(given, "keep_facing", place);
   found.argument = 0;
   found.flags = (watches ? kWatchRunnerFlag : 0) | (is_clockwise ? kClockwiseFlag : 0) |
                 (keeps_facing ? kKeepFacingFlag : 0);

   if (movement == "turn" || movement == "roam")
   {
      json::Value choices = given.get("choices", json::Array::of({direction::kNames.begin(), direction::kNames.end()}));
      found.argument = packed_directions(choices, {kTwoChoices, kLegs},
                                         message(place, ": choices lists 2 or 4 directions (", direction::kListed,
                                                 ")"));
      int delay = manifests::place_in(delays(), given.get("delays", delays()[0]));

      if (delay < 0)
      {
         refuse(place, ": delays must be one of ", join(delays(), ", "));
      }

      found.flags |= delay << kDelaysShift | (choices.array()->size() == kTwoChoices ? kTwoChoicesFlag : 0);
   }
   else if (movement == "circuit")
   {
      found.argument = packed_directions(given.get("legs"), {kLegs},
                                         place + ": a circuit needs legs: four directions");
   }
   else if (movement == "mirror")
   {
      found.argument = mirror(given, place);
   }
   else if (movement == "in_place")
   {
      found.argument = manifests::place_in(paces(), given.get("pace", "walk"));

      if (found.argument < 0)
      {
         refuse(place, ": pace must be one of ", join(paces(), ", "));
      }
   }
}

int ObjectFields::mirror(const json::Object& given, const std::string& place) const
{
   std::optional<int> facing = direction::read(given.get("facing", "up"));

   if (!facing)
   {
      refuse(place, ": facing must be one of ", direction::kListed);
   }

   if (!given.contains("keep_to"))
   {
      return *facing;
   }

   int index = manifests::place_in(vehicles_, given.get("keep_to"));

   if (index < 0 || index > kMaxMirrorClass)
   {
      refuse(place, ": keep_to must name one of the world's first ", kMaxMirrorClass + 1, " vehicle classes (",
             join(vehicles_, ", "), ")");
   }

   return *facing | (index + 1) << kMirrorClassShift;
}

} // namespace jasper
