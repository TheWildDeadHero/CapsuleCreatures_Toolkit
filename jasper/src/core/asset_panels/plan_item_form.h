/// @file
/// Names the items of a screen plan and shows their fields.
#pragma once

#include <functional>
#include <string>

#include "assets/screens/plans/screen_plan.h"
#include "documents/document.h"
#include "panels/node.h"

namespace jasper::plan_item_form
{

/// Takes the new value of a field.
using SetField = std::function<void(const std::string& name, const json::Value& value)>;

/// The title of a section.
std::string title_of(const std::string& section);

/// An item in one line.
std::string label_of(const ScreenPlan& plan, const std::string& section, const json::Object& item);

/// An item's fields.
/// @param manifest  the assets offered, or null when they cannot be read
Node view(const PlanWords& words, const std::string& section, const json::Object& item, const Document* manifest,
          const SetField& set);

} // namespace jasper::plan_item_form
