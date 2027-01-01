/// @file
/// The values a bestiary gives its entries.
#pragma once

#include <string>
#include <vector>

#include "compilers/bestiaries/bestiary_parameter.h"
#include "compilers/bestiaries/bestiary_parts.h"
#include "compilers/species.h"
#include "game_text/code_page.h"

namespace jasper::bestiaries
{

/// What an entry changes about the habitat that is computed for it.
struct HabitatOverride
{
   std::vector<int> added;      ///< Areas.
   std::vector<int> removed;
   bool is_hidden;
};

/// Reads values; everything throws ManifestError.
class ValueReader
{
public:
   /// @param battle  the battle's species, or null without a battle; all must outlive this
   ValueReader(const Species* battle, const std::vector<Area>& areas, const CodePage& page);

   int species(const json::Value& name, const std::string& where) const;

   /// A parameter's value: a number, a list's numbers, or a text's codes.
   json::Value read(const Parameter& parameter, const json::Value& value, const std::string& where) const;

   /// The value of entries that give none.
   json::Value default_of(const Parameter& parameter, const std::string& where) const;

   HabitatOverride read_override(const json::Value& value, const std::string& where) const;

private:
   std::vector<int> named_areas(const json::Object& given, const std::string& key, const std::string& where) const;
   int area(const json::Value& name, const std::string& where) const;
   int64_t item(const Parameter& parameter, const json::Value& value, const std::string& where) const;
   static int64_t mask(const Parameter& parameter, const json::Value& value, const std::string& where);
   json::Value text(const Parameter& parameter, const json::Value& value, const std::string& where) const;

   const Species* battle_;
   std::vector<std::string> areas_;
   const CodePage& page_;
};

} // namespace jasper::bestiaries
