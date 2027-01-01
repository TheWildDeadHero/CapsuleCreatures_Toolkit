/// @file
/// See world_clock.h.
#include "compilers/world_clock.h"

#include <algorithm>
#include <charconv>
#include <limits>

#include "compilers/manifests.h"
#include "text.h"

namespace jasper
{

using manifests::refuse;

namespace
{

constexpr int kHours = 24;
constexpr int kWeekdays = 7;
constexpr int kMaxPeriods = 8;
constexpr int kMaxSeasons = 12;
constexpr int kMaxWait = kHours * kWeekdays - 1;
constexpr int kMaxSeasonDays = 0xFFFF;
constexpr int64_t kMaxCooldown = 0xFFFFFFFF;

constexpr int kDefaultStartHour = 10;
constexpr const char* kDefaultCooldown = "30m";
constexpr int kDefaultWait = 23;
constexpr int kDefaultSeasonDays = 7;

const manifests::Keys kKeys = {"periods", "start", "wait", "seasons"};
const manifests::Keys kStartKeys = {"hour", "weekday"};
const manifests::Keys kWaitKeys = {"cooldown", "max_hours_per_use"};
const manifests::Keys kSeasonKeys = {"names", "mode", "length_days"};

/// A unit of a duration, and its seconds.
struct Unit
{
   char letter;
   int64_t seconds;
};

constexpr std::array<Unit, 4> kUnits = {{{'s', 1}, {'m', 60}, {'h', 3600}, {'d', 86400}}};

std::vector<int> read_periods(const json::Value& given, const std::string& where)
{
   std::vector<int> hours;
   bool are_hours = given.array() != nullptr;

   for (size_t i = 0; are_hours && i < given.array()->size(); i++)
   {
      const int64_t* hour = (*given.array())[i].integer();
      are_hours = hour != nullptr && *hour >= 0 && *hour < kHours && (hours.empty() || *hour > hours.back());

      if (are_hours)
      {
         hours.push_back(static_cast<int>(*hour));
      }
   }

   if (!are_hours || hours.empty() || hours.size() > static_cast<size_t>(kMaxPeriods))
   {
      refuse(where, ": periods are 1-", kMaxPeriods, " start hours (0-", kHours - 1, "), ascending, each once");
   }

   return hours;
}

std::vector<std::string> read_seasons(const json::Value& given, const std::string& where)
{
   std::vector<std::string> names = given.array() != nullptr ? distinct(given.array()->texts())
                                                             : std::vector<std::string>();
   std::erase(names, "");

   if (names.empty() || names.size() > static_cast<size_t>(kMaxSeasons) || names.size() != given.array()->size())
   {
      refuse(where, ": seasons names are 1-", kMaxSeasons, " distinct names");
   }

   return names;
}

} // namespace

std::optional<WorldClock> WorldClock::read(const json::Object& world)
{
   if (!world.contains("clock"))
   {
      return std::nullopt;
   }

   const std::string where = "world clock";

   if (world.child("clock") == nullptr)
   {
      refuse(where, ": an object");
   }

   const json::Object& clock = manifests::check_keys(world.get("clock"), kKeys, where);

   auto part = [&](const char* key, const manifests::Keys& keys)
   {
      return manifests::check_keys(clock.get(key, json::Object()), keys, message(where, " ", key));
   };

   WorldClock made{};
   made.periods = read_periods(clock.get("periods", json::Array{0}), where);

   json::Object start = part("start", kStartKeys);
   made.start_hour = manifests::integer(start.get("hour", kDefaultStartHour), 0, kHours - 1, where + " start hour");
   made.start_weekday = manifests::integer(start.get("weekday", 0), 0, kWeekdays - 1, where + " start weekday");

   json::Object wait = part("wait", kWaitKeys);
   made.cooldown = seconds(wait.get("cooldown", kDefaultCooldown), where + " wait cooldown");
   made.max_wait = manifests::integer(wait.get("max_hours_per_use", kDefaultWait), 1, kMaxWait,
                                      where + " wait max_hours_per_use");

   json::Object seasons = part("seasons", kSeasonKeys);
   made.seasons = read_seasons(seasons.get("names", json::Array{"season"}), where);
   std::vector<std::string> modes(kSeasonModes.begin(), kSeasonModes.end());
   made.mode = manifests::place_in(modes, seasons.get("mode", modes[0]));

   if (made.mode < 0)
   {
      refuse(where, ": seasons mode must be one of ", join(modes, ", "));
   }

   made.length_days = manifests::integer(seasons.get("length_days", kDefaultSeasonDays), 1, kMaxSeasonDays,
                                         where + " seasons length_days");
   return made;
}

int64_t WorldClock::seconds(const json::Value& value, const std::string& where)
{
   std::optional<int64_t> found = value.integer() != nullptr ? std::optional(*value.integer()) : std::nullopt;

   if (const std::string* text = value.text(); text != nullptr && !text->empty())
   {
      auto unit = std::ranges::find(kUnits, text->back(), &Unit::letter);
      std::string digits = text->substr(0, text->size() - 1);
      bool is_number = !digits.empty() && digits.find_first_not_of("0123456789") == std::string::npos;

      if (unit != kUnits.end() && is_number)
      {
         int64_t count = 0;
         auto read = std::from_chars(digits.data(), digits.data() + digits.size(), count);

         // One more than the most stands for every number that is too large.
         bool is_small = read.ec == std::errc() && count <= kMaxCooldown;
         found = is_small ? count * unit->seconds : kMaxCooldown + 1;
      }
   }

   if (!found)
   {
      refuse(where, ": a duration is whole seconds or a number with s, m, h or d (\"30m\")");
   }

   if (*found < 0 || *found > kMaxCooldown)
   {
      refuse(where, ": at most ", kMaxCooldown, " seconds");
   }

   return *found;
}

} // namespace jasper
