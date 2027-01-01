/// @file
/// Turns what the core gives into the plain JSON the comparisons expect.
#pragma once

#include <cstdint>

#include "json/value.h"

namespace jasper::probe
{

/// An object a request holds, or an empty one.
inline const json::Object& child(const json::Object& from, const char* key)
{
   static const json::Object kNothing;
   const json::Object* found = from.child(key);
   return found != nullptr ? *found : kNothing;
}

/// Numbers as an array.
template <typename Numbers>
json::Array row(const Numbers& numbers)
{
   json::Array made;

   for (auto number : numbers)
   {
      made.add(static_cast<int64_t>(number));
   }

   return made;
}

/// Things as an array, each through a function.
template <typename Things, typename Convert>
json::Array rows(const Things& things, const Convert& convert)
{
   json::Array made;

   for (const auto& thing : things)
   {
      made.add(convert(thing));
   }

   return made;
}

} // namespace jasper::probe
