/// @file
/// Edits a move route as text, one step per line, and checks it while it is typed. What is typed is kept here until it
/// is applied.
#pragma once

#include <functional>
#include <optional>
#include <string>
#include <vector>

#include "json/value.h"
#include "panels/node.h"
#include "world_edits/object_edits.h"

namespace jasper
{

class RouteBox
{
public:
   /// @param key      the text's key in the panel
   /// @param refresh  shows the panel again
   RouteBox(const std::string& key, std::function<void()> refresh);

   /// The box for a route.
   /// @param place  whose route it is
   /// @param flags  the flags its steps may name, or nothing when those aren't known
   /// @param apply  stores the route
   Node view(const json::Value& route, const std::string& place, const std::optional<std::vector<std::string>>& flags,
             std::function<void(const object_edits::Route&)> apply);

private:
   /// Shows another route: what was typed is gone.
   void take(const json::Value& route);

   std::string key_;
   std::function<void()> refresh_;

   /// What the box shows the route of, and that route as it is stored: another one replaces what was typed.
   std::string place_;
   json::Value stored_;

   std::string text_;
   bool repeats_ = true;
   bool skips_ = false;
};

} // namespace jasper
