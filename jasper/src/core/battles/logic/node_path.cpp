/// @file
/// See node_path.h.
#include "battles/logic/node_path.h"

#include <algorithm>

#include "collections.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::battle_edits
{

namespace
{

constexpr char kStroke = '/';
constexpr int kDecimal = 10;

/// A step that reads as a whole number is a place.
PathStep step_of(const std::string& text)
{
   std::optional<int64_t> number = whole_number(text, kDecimal);
   bool fits = number && *number >= INT32_MIN && *number <= INT32_MAX;
   return fits ? PathStep(static_cast<int>(*number)) : PathStep(text);
}

} // namespace

NodePath::NodePath(std::initializer_list<PathStep> steps) :
   steps_(steps)
{
}

NodePath::NodePath(std::vector<PathStep> steps) :
   steps_(std::move(steps))
{
}

NodePath NodePath::of(const std::string& text)
{
   return text.empty() ? NodePath() : NodePath(mapped(split(text, kStroke), step_of));
}

std::string NodePath::text() const
{
   return join(mapped(steps_, [](const PathStep& step)
   {
      const int* place = std::get_if<int>(&step);
      return place != nullptr ? std::to_string(*place) : std::get<std::string>(step);
   }), std::string(1, kStroke));
}

std::string NodePath::shown() const
{
   return "[" + join(mapped(steps_, shown_step), ", ") + "]";
}

const std::vector<PathStep>& NodePath::steps() const
{
   return steps_;
}

size_t NodePath::count() const
{
   return steps_.size();
}

bool NodePath::empty() const
{
   return steps_.empty();
}

const PathStep& NodePath::last() const
{
   return steps_.back();
}

const int* NodePath::place() const
{
   return empty() ? nullptr : std::get_if<int>(&last());
}

NodePath NodePath::parent() const
{
   return first(empty() ? 0 : count() - 1);
}

NodePath NodePath::first(size_t number) const
{
   size_t kept = std::min(number, count());
   return NodePath(std::vector<PathStep>(steps_.begin(), steps_.begin() + static_cast<std::ptrdiff_t>(kept)));
}

NodePath NodePath::then(const PathStep& step) const
{
   NodePath longer = *this;
   longer.steps_.push_back(step);
   return longer;
}

NodePath NodePath::then(const NodePath& more) const
{
   NodePath longer = *this;
   longer.steps_.insert(longer.steps_.end(), more.steps_.begin(), more.steps_.end());
   return longer;
}

bool NodePath::is_in(const NodePath& other) const
{
   return count() >= other.count() && std::equal(other.steps_.begin(), other.steps_.end(), steps_.begin());
}

std::string shown_step(const PathStep& step)
{
   const int* place = std::get_if<int>(&step);
   return place != nullptr ? std::to_string(*place) : json::repr(std::get<std::string>(step));
}

} // namespace jasper::battle_edits
