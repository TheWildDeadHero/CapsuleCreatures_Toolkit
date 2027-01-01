/// @file
/// The parameters a bestiary gives its entries.
#pragma once

#include <cstdint>
#include <string>
#include <vector>

#include "json/value.h"

namespace jasper::bestiaries
{

struct Parameter
{
   /// Reads a bestiary's parameters; throws ManifestError.
   static std::vector<Parameter> read(const json::Value& value, const std::string& where);

   /// Whether it counts something during play.
   bool is_counter() const;

   std::string name;
   std::string kind;                         ///< A list's: its items' kind.
   bool is_list = false;
   bool is_saved = false;
   int bytes = sizeof(uint16_t);             ///< Of a value, or of a list's item.
   bool is_signed = false;
   int64_t lowest = 0;
   int64_t highest = 0;
   std::vector<std::string> choices = {};
   std::vector<std::string> flags = {};
   int most_items = 0;                       ///< Of a list.
   int most_characters = 0;                  ///< Of a text.
   json::Value given_default = {};           ///< Null when none is given.
   uint32_t save_key = 0;
};

/// The place of a counter by its name, or -1.
int counter_number(const std::vector<Parameter>& parameters, const json::Value& name);
std::vector<std::string> counter_names(const std::vector<Parameter>& parameters);

} // namespace jasper::bestiaries
