/// @file
/// See direction.h.
#include "worlds/direction.h"

#include <algorithm>

namespace jasper::direction
{

std::vector<std::string> names()
{
   return {kNames.begin(), kNames.end()};
}

std::optional<int> number(std::string_view name)
{
   auto found = std::ranges::find(kNames, name);
   return found != kNames.end() ? std::optional(static_cast<int>(found - kNames.begin())) : std::nullopt;
}

std::optional<int> read(const json::Value& value)
{
   return value.text() != nullptr ? number(*value.text()) : std::nullopt;
}

Cell step(int number)
{
   constexpr std::array<Cell, 4> kSteps = {{{0, 1}, {0, -1}, {-1, 0}, {1, 0}}};
   return kSteps.at(static_cast<size_t>(number));
}

} // namespace jasper::direction
