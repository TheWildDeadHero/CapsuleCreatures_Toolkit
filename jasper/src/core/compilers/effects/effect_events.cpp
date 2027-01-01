/// @file
/// See effect_events.h.
#include "compilers/effects/effect_events.h"

#include <algorithm>

namespace jasper::effects
{

namespace
{

using Count = std::optional<int>;

/// Nothing added to anything is nothing.
Count sum(Count a, Count b)
{
   return a && b ? Count(*a + *b) : std::nullopt;
}

/// The larger one; nothing is below every number.
Count most(Count a, Count b)
{
   return std::max(a, b);
}

} // namespace

EventCount EventCount::pause()
{
   return {.through = std::nullopt, .first = 0, .inner = std::nullopt, .last = 0};
}

int EventCount::worst() const
{
   return std::max({through, first, inner, last, Count(0)}).value_or(0);
}

EventCount EventCount::then(const EventCount& other) const
{
   return {.through = sum(through, other.through),
           .first = most(first, sum(through, other.first)),
           .inner = most(most(inner, other.inner), sum(last, other.first)),
           .last = most(other.last, sum(last, other.through))};
}

EventCount EventCount::either(const EventCount& other) const
{
   return {.through = most(through, other.through),
           .first = most(first, other.first),
           .inner = most(inner, other.inner),
           .last = most(last, other.last)};
}

EventCount EventCount::times(int count) const
{
   EventCount all;

   for (int i = 0; i < count; i++)
   {
      all = all.then(*this);
   }

   return EventCount{}.either(all);
}

} // namespace jasper::effects
