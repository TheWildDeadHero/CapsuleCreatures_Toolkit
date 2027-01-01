/// @file
/// Which icon a button, a map tool and a page show. The panels name their buttons with words only, as the Python editor
/// does; the icon follows from the words, so that the same action has the same icon everywhere.
#pragma once

#include <string_view>
#include <vector>

namespace jasper
{

/// Name of the icon for a button's label, or an empty one for a button that shows its words only.
///
/// The first words of the label decide, without regard to capitals: "Add layer" and "Add..." both add.
std::string_view icon_of_button(std::string_view label);

/// Name of the icon for a page's title, or an empty one.
std::string_view icon_of_page(std::string_view title);

/// Every name the two can give, some of them more than once.
std::vector<std::string_view> icons_in_use();

} // namespace jasper
