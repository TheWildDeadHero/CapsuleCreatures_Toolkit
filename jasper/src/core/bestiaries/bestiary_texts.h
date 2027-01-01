/// @file
/// A bestiary's values as the texts that fields show and read.
#pragma once

#include <map>
#include <string>
#include <vector>

#include "bestiaries/bestiary.h"
#include "bestiaries/bestiary_views.h"
#include "compilers/fraction.h"
#include "json/value.h"

namespace jasper::bestiary_texts
{

/// @name A value of a parameter; reading throws DocumentError
/// @param declaration  the parameter
///@{
json::Value parse_value(const json::Object& declaration, const std::string& text);
std::string format_value(const json::Object& declaration, const json::Value& value);

/// An entry's value: its own, or the parameter's default in brackets.
std::string shown_value(const Bestiary& bestiary, const std::string& key, const std::string& parameter);
///@}

/// @name A tier's least share of a table, such as "20%"
///@{
json::Value parse_share(const std::string& text);
std::string format_share(const json::Value& value);

/// A share as a percentage with at most one decimal place.
std::string percent(const Fraction& share);
///@}

/// @name A reveal rule's conditions, such as "caught, met>=2"
///@{
json::Value parse_when(const std::string& text);
std::string format_when(const json::Value& when);
///@}

/// The counters of a preview, such as "met=3, won=1".
bestiary_views::CounterValues parse_counters(const std::string& text);

/// @name Lists of numbers, such as "5, 10"
///@{
/// @param what  what a message calls them
json::Array parse_numbers(const std::string& text, const std::string& what);

/// One number, or one for each step.
json::Value parse_points(const std::string& text);
std::string format_numbers(const json::Value& value);
///@}

/// The parts of a list's text; none for "-".
std::vector<std::string> parts_of(const std::string& text, char separator = ',');

} // namespace jasper::bestiary_texts
