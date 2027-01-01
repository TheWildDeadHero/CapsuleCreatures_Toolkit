/// @file
/// Compiles the tables that pair two creatures' groups with a third.
#pragma once

#include <string>
#include <vector>

#include "compilers/battles/combine_info.h"
#include "compilers/battles/content_info.h"

namespace jasper::battles
{

/// The values of species fields and types, by name.
class GroupValues
{
public:
   static constexpr const char* kType = "type";

   GroupValues(std::vector<SpeciesField> fields, std::vector<std::string> types);

   std::vector<std::string> names() const;
   bool has_field(const json::Value& name) const;

   /// @return a field's number, or kNone8 for the type
   int number_of(const std::string& key) const;

   /// @return the number of a value; throws ManifestError when it isn't one
   int value(const json::Value& value, const std::string& key, const std::string& where) const;

private:
   std::vector<SpeciesField> fields_;
   std::vector<std::string> types_;
};

namespace combine_tables
{

inline constexpr int kMaxTables = 8;
inline constexpr int kMaxCells = 1024;

std::vector<CombineTable> compile(const json::Value& value, const MethodRecord& method, const GroupValues& groups,
                                  const std::string& where);

} // namespace combine_tables

} // namespace jasper::battles
