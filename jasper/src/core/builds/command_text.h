/// @file
/// Command lines as a person types them in a shell.
#pragma once

#include <string>
#include <string_view>
#include <vector>

namespace jasper::command_text
{

/// A command as one line; words with spaces and signs are quoted.
std::string join(const std::vector<std::string>& words);

/// The words of a line. Quotes keep spaces in a word; a backslash takes the next sign as it is.
std::vector<std::string> split(std::string_view line);

} // namespace jasper::command_text
