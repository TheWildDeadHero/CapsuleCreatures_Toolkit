/// @file
/// Marks what a game's code page lacks in a text being edited.
#pragma once

#include <string>
#include <vector>

#include "game_text/code_page.h"
#include "panels/node.h"

namespace jasper::text_colors
{

/// The characters of a text the page has no code for.
std::vector<CodeNode::Span> unmapped(const CodePage& page, const std::string& text);

} // namespace jasper::text_colors
