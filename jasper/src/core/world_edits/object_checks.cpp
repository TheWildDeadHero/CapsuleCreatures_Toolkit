/// @file
/// See object_checks.h.
#include "world_edits/object_checks.h"

#include <algorithm>
#include <array>

#include "compilers/object_compiler.h"
#include "compilers/route_compiler.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"
#include "worlds/direction.h"

namespace jasper::object_checks
{

namespace
{

/// The settings of movements that are on or off.
constexpr std::array<std::string_view, 3> kSwitched = {"watch_runner", "clockwise", "keep_facing"};

std::vector<std::string> option_names()
{
   std::vector<std::string> names;
   std::ranges::transform(options(), std::back_inserter(names), &Option::name);
   return names;
}

void refuse_unless(bool is_fine, const std::string& problem)
{
   if (!is_fine)
   {
      throw DocumentError(problem);
   }
}

bool is_flag(const json::Value& value)
{
   return value.flag() != nullptr;
}

/// Whether a value is a text with something in it.
bool is_name(const json::Value& value)
{
   return value.text() != nullptr && !value.text()->empty();
}

void check_name(const json::Value& value, const std::vector<std::string>& names, const std::string& what,
                const std::string& remark = "")
{
   bool is_known = value.text() != nullptr && contains(names, *value.text());
   refuse_unless(is_known, message(what, " is one of ", join(names, ", "), remark));
}

/// Whether a value lists directions, as many as one of some counts.
bool is_directions(const json::Value& value, std::initializer_list<size_t> counts)
{
   const json::Array* list = value.array();
   return list != nullptr && std::ranges::find(counts, list->size()) != counts.end() &&
          std::ranges::all_of(*list, [](const json::Value& one) { return direction::read(one).has_value(); });
}

void check_options(const json::Value& value)
{
   const json::Object* given = value.object();
   refuse_unless(given != nullptr, message("options is an object of ", join(option_names(), ", "), ": true / false"));

   for (const auto& [name, setting] : *given)
   {
      check_option(name);
      refuse_unless(is_flag(setting), message("option ", name, " is true or false"));
   }
}

/// Every setting some movement takes, sorted.
std::vector<std::string> all_settings()
{
   std::set<std::string> all;

   for (const auto& [movement, settings] : object_format::movement_settings())
   {
      all.insert(settings.begin(), settings.end());
   }

   return {all.begin(), all.end()};
}

void check_setting(const std::string& key, const json::Value& value)
{
   if (std::ranges::find(kSwitched, key) != kSwitched.end())
   {
      refuse_unless(is_flag(value), key + " is true or false");
   }
   else if (key == "choices")
   {
      refuse_unless(is_directions(value, {object_format::kTwoChoices, object_format::kLegs}),
                    message("choices lists 2 or 4 directions (", direction::kListed, ")"));
   }
   else if (key == "legs")
   {
      refuse_unless(is_directions(value, {object_format::kLegs}), "legs lists four directions");
   }
   else if (key == "facing")
   {
      check_name(value, direction::names(), key);
   }
   else if (key == "delays")
   {
      check_name(value, object_format::delays(), key);
   }
   else if (key == "pace")
   {
      check_name(value, object_format::paces(), key);
   }
   else
   {
      refuse_unless(is_name(value), "keep_to names a vehicle class of the world");
   }
}

/// Checks the settings of a movement; which ones it takes is seen to when the object is tidied.
void check_settings(const json::Value& value)
{
   const json::Object* given = value.object();
   refuse_unless(given != nullptr, "movement_args is an object of a movement's settings");
   std::vector<std::string> known = all_settings();

   for (const auto& [key, setting] : *given)
   {
      refuse_unless(contains(known, key), message("no movement setting ", json::repr(key), " (settings: ",
                                                  join(known, ", "), ")"));
      check_setting(key, setting);
   }
}

void check_range(const json::Value& value)
{
   constexpr size_t kAxes = 2;
   const json::Array* sides = value.array();
   bool is_fine = sides != nullptr && sides->size() == kAxes && std::ranges::all_of(*sides, [](const json::Value& side)
   {
      return side.integer() != nullptr && *side.integer() >= 0 && *side.integer() <= object_format::kMaxRange;
   });
   refuse_unless(is_fine, message("range is [x, y], each 0-", object_format::kMaxRange));
}

/// A route's steps, given as a text or a list.
std::vector<std::string> given_steps(const json::Object& route)
{
   if (const std::string* text = route.text("steps"))
   {
      return steps(*text);
   }

   std::vector<std::string> found;
   const json::Array* list = route.array("steps");

   if (list != nullptr)
   {
      for (const json::Value& step : *list)
      {
         refuse_unless(step.text() != nullptr, "a route step is text, got " + json::repr(step));

         if (std::string line = single_spaced(*step.text()); !line.empty() && !line.starts_with('#'))
         {
            found.push_back(line);
         }
      }
   }

   return found;
}

json::Value checked_route(const json::Value& value)
{
   const json::Object* given = value.object();
   refuse_unless(given != nullptr,
                 "a route is {\"steps\": [...], \"repeat\": true / false, \"skip\": true / false}");
   check_keys(*given, {"steps", "repeat", "skip"}, "a route has no field(s)");

   std::vector<std::string> found = given_steps(*given);
   json::Value repeats = given->get("repeat", true);
   json::Value skips = given->get("skip", false);
   refuse_unless(is_flag(repeats) && is_flag(skips), "a route's repeat and skip are true or false");

   if (std::optional<std::string> problem = route_error(found, *repeats.flag(), *skips.flag()))
   {
      throw DocumentError("route: " + *problem);
   }

   json::Object route = {{"steps", json::Array::of(found)}};

   if (!*repeats.flag())
   {
      route.set("repeat", false);
   }

   if (*skips.flag())
   {
      route.set("skip", true);
   }

   return route;
}

bool is_sprite(const json::Value& value)
{
   std::string_view prefix = kSpritePrefix;
   return value.text() != nullptr && value.text()->starts_with(prefix) && value.text()->size() > prefix.size();
}

} // namespace

const std::vector<Option>& options()
{
   static const std::vector<Option> kOptions = []
   {
      std::vector<Option> made;

      for (const auto& [name, bit] : route_compiler::kOptions)
      {
         made.push_back({name, (route_compiler::kDefaultOptions & bit) != 0});
      }

      return made;
   }();
   return kOptions;
}

const std::vector<std::string>& movements()
{
   static const std::vector<std::string> kMovements = []
   {
      std::vector<std::string> made = object_format::movements();
      std::erase(made, object_format::kSchedule);
      return made;
   }();
   return kMovements;
}

bool is_ranged(std::string_view movement)
{
   constexpr std::array<std::string_view, 7> kRanged = {
      "wander", "pace_vertical", "pace_horizontal", "roam", "patrol", "circuit", "mirror",
   };
   return std::ranges::find(kRanged, movement) != kRanged.end();
}

const std::set<std::string, std::less<>>& settings_of(const std::string& movement)
{
   static const std::set<std::string, std::less<>> kNone;
   auto found = object_format::movement_settings().find(movement);
   return found != object_format::movement_settings().end() ? found->second : kNone;
}

std::vector<std::string> steps(const std::string& text)
{
   std::vector<std::string> found;

   for (const std::string& line : split(text, '\n'))
   {
      if (std::string step = single_spaced(line); !step.empty() && !step.starts_with('#'))
      {
         found.push_back(step);
      }
   }

   return found;
}

std::optional<std::string> route_error(const std::vector<std::string>& steps, bool repeats, bool skips,
                                       const std::vector<std::string>* flags)
{
   if (steps.empty())
   {
      return "a route needs at least one step";
   }

   auto find_flag = [&](const std::string& name)
   {
      if (flags != nullptr && !contains(*flags, name))
      {
         throw route_compiler::RouteError("unknown flag " + json::repr(name));
      }

      return 0;
   };

   try
   {
      std::vector<std::vector<std::string>> words;
      std::ranges::transform(steps, std::back_inserter(words), [](const std::string& step)
      {
         return route_compiler::words(step);
      });
      route_compiler::compile(words, repeats, skips, {find_flag, [](const std::string&) { return uint32_t{0}; }});
   }
   catch (const StudioError& e)
   {
      return e.what();
   }

   return std::nullopt;
}

void check_number(const json::Value& value, int64_t least, int64_t most, const std::string& what)
{
   const int64_t* number = value.integer();
   refuse_unless(number != nullptr && *number >= least && *number <= most, message(what, " is ", least, "-", most));
}

void check_option(const std::string& name)
{
   std::vector<std::string> known = option_names();
   refuse_unless(contains(known, name), message("no option ", json::repr(name), " (options: ", join(known, ", "), ")"));
}

void check_keys(const json::Object& fields, const std::vector<std::string>& known, const std::string& problem)
{
   std::vector<std::string> unknown = fields.keys();
   std::erase_if(unknown, [&](const std::string& key) { return contains(known, key); });
   std::ranges::sort(unknown);
   refuse_unless(unknown.empty(), message(problem, " ", join(unknown, ", "), " (known: ", join(known, ", "), ")"));
}

json::Value checked(const std::string& key, const json::Value& value)
{
   if (key == "elevation")
   {
      check_number(value, 0, event_format::kMaxElevation, "elevation (0: any level)");
   }
   else if (key == "sprite")
   {
      refuse_unless(is_sprite(value), "sprite is a sprite asset reference, 'sprite:NAME'");
   }
   else if (key == "facing")
   {
      check_name(value, direction::names(), key);
   }
   else if (key == "movement")
   {
      check_name(value, movements(), key,
                 value.is(object_format::kSchedule) ? " (schedule needs the world clock, C-05)" : "");
   }
   else if (key == "movement_args")
   {
      check_settings(value);
   }
   else if (key == "range")
   {
      check_range(value);
   }
   else if (key == "route")
   {
      return checked_route(value);
   }
   else if (key == "speed")
   {
      check_number(value, 1, route_compiler::kMaxSpeed, key);
   }
   else if (key == "frequency")
   {
      check_number(value, 1, route_compiler::kMaxFrequency, key);
   }
   else if (key == "options")
   {
      check_options(value);
   }
   else if (key == "trigger")
   {
      check_name(value, object_format::triggers(), key);
   }
   else if (key == "self_switches" || key == "hidden")
   {
      refuse_unless(is_flag(value), key + " is true or false");
   }
   else if (key == "sight")
   {
      check_number(value, 0, object_format::kMaxSight, "sight (0: not a spotter)");
   }
   else if (key == "script" || key == "flag" || key == "until")
   {
      refuse_unless(is_name(value), key + " is a name from the scripts manifest");
   }
   else if (key == "kind")
   {
      refuse_unless(is_name(value), "kind is one of the world's object kinds (core.map_field)");
   }

   return value;
}

} // namespace jasper::object_checks
