/// @file
/// The steps of move routes as the editors offer and explain them.
#pragma once

#include <string>
#include <vector>

#include "panels/node.h"

namespace jasper::route_words
{

/// A step word: what may follow it, how it is written and what it does.
struct Step
{
   std::string word;
   std::vector<std::string> arguments;
   std::string help;
};

/// Every step, in the order they are offered.
const std::vector<Step>& steps();

/// The step words.
std::vector<std::string> words();

/// The step of a word, or null.
const Step* find(const std::string& word);

/// The words that may come next on a line: a step at its start, else what the step takes.
/// @param flags  the flags of the scripts
std::vector<std::string> next_words(const std::string& line_start, const std::vector<std::string>& flags);

/// Colors the step words and the remarks.
std::vector<CodeNode::Span> colors(const std::string& text);

} // namespace jasper::route_words
