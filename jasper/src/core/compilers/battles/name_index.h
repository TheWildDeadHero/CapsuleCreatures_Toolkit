/// @file
/// Finds the numbers of one kind of named entry.
#pragma once

#include <map>
#include <string>
#include <vector>

#include "json/value.h"

namespace jasper::battles
{

class NameIndex
{
public:
   NameIndex() = default;

   /// Numbers objects with a "name".
   /// @param kind   what they are, for messages
   /// @param where  where they stand
   /// @param first  the first one's number
   NameIndex(std::string kind, const json::Array& entries, const std::string& where, int first = 0);

   /// Numbers some names.
   NameIndex(std::string kind, const std::vector<std::string>& names, const std::string& where);

   /// The names, in order.
   const std::vector<std::string>& names() const;

   /// A name's number; throws ManifestError when there is none.
   int of(const json::Value& name, const std::string& where) const;

private:
   void add(const std::string& name, const std::string& where);

   std::string kind_;
   int first_ = 0;
   std::vector<std::string> names_;
   std::map<std::string, int> numbers_;
};

} // namespace jasper::battles
