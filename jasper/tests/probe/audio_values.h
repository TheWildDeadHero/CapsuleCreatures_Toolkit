/// @file
/// Forms the calls about audio share.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "bytes.h"
#include "json/value.h"

namespace jasper::probe
{

std::string hex(const Bytes& data);
Bytes unhex(const std::string& text);
std::vector<int> numbers_in(const json::Array& values);

template <typename List>
json::Array array_of(const List& list)
{
   json::Array values;

   for (const auto& one : list)
   {
      values.add(one);
   }

   return values;
}

template <typename T>
json::Value or_null(const std::optional<T>& value)
{
   return value ? json::Value(*value) : json::Value();
}

} // namespace jasper::probe
