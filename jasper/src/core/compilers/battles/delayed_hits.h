/// @file
/// The hits that come turns after their move.
#pragma once

#include <string>
#include <vector>

#include "json/value.h"

namespace jasper::battles
{

/// A kind of hit that comes later.
struct DelayedHit
{
   std::string name;
   int at_use;                  ///< What is taken from the turn it was used, a bit each.
   int flags;
   int accuracy;                ///< 0: it always hits.
   int missed;                  ///< The number of the message of a miss.
   std::string miss_message;
};

namespace delayed_hits
{

inline constexpr const char* kDefaultMissMessage = "missed";

const std::vector<std::string>& at_use();
const std::vector<std::string>& hit_flags();

/// Checks the section; throws ManifestError.
std::vector<DelayedHit> compile(const json::Value& value, const std::string& where,
                                const std::vector<std::string>& messages);

std::vector<std::string> write(const std::vector<DelayedHit>& hits);

} // namespace delayed_hits

} // namespace jasper::battles
