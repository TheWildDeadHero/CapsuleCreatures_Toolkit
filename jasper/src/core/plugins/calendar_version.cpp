/// @file
/// See calendar_version.h.
#include "plugins/calendar_version.h"

#include <array>
#include <compare>
#include <regex>

#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::calendar_version
{

namespace
{

/// The groups of a version's pattern.
enum Part
{
   kYear = 1,
   kMonth,
   kDay,
   kMinutes,
};

/// The groups of a clause's pattern.
enum ClausePart
{
   kOperator = 1,
   kVersion,
};

constexpr int kMinutesPerDay = 24 * 60;

bool is_met(std::string_view comparison, std::strong_ordering order)
{
   if (comparison == ">=")
   {
      return order >= 0;
   }

   if (comparison == "<=")
   {
      return order <= 0;
   }

   if (comparison == "==")
   {
      return order == 0;
   }

   return comparison == ">" ? order > 0 : order < 0;
}

} // namespace

Minute parse(const json::Value& text)
{
   static const std::regex pattern(R"(([0-9]{4})\.([0-9]{2})\.([0-9]{2})\.([0-9]{4}))");
   const std::string* version = text.text();
   std::smatch found;

   if (version == nullptr || !std::regex_match(*version, found, pattern))
   {
      throw DocumentError(message("version ", json::repr(text),
                                  " must be zero-padded YYYY.MM.DD.MMMM (UTC date, minutes since 00:00)"));
   }

   std::chrono::year year(std::stoi(found[kYear]));
   std::chrono::month month(static_cast<unsigned>(std::stoi(found[kMonth])));
   std::chrono::day day(static_cast<unsigned>(std::stoi(found[kDay])));
   std::chrono::year_month_day date(year, month, day);
   int minutes = std::stoi(found[kMinutes]);

   // Python's calendar starts with the year 1.
   if (!date.ok() || year < std::chrono::year(1) || minutes >= kMinutesPerDay)
   {
      throw DocumentError(message("version ", json::repr(text), " is not a real UTC date and minute"));
   }

   return std::chrono::sys_days(date) + std::chrono::minutes(minutes);
}

bool satisfies(const std::string& version, const std::string& requirement)
{
   static const std::regex clause(R"(\s*(>=|<=|==|>|<)\s*(\S+)\s*)");
   Minute given = parse(version);

   for (const std::string& part : split(requirement, ','))
   {
      std::smatch found;

      if (!std::regex_match(part, found, clause))
      {
         throw DocumentError(message("requirement ", json::repr(requirement),
                                     ": each clause is an operator and a version"));
      }

      if (!is_met(found[kOperator].str(), given <=> parse(found[kVersion].str())))
      {
         return false;
      }
   }

   return true;
}

} // namespace jasper::calendar_version
