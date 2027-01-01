/// @file
/// The names of a battle's lists, as effect logic and the battle's other sections look them up.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "json/value.h"

namespace jasper::battles
{

class BattleNames
{
public:
   BattleNames() = default;

   /// @param messages  the battle's messages by number, an empty name for one it doesn't give
   explicit BattleNames(std::vector<std::string> messages);

   const std::vector<std::string>& messages() const;

   /// The names of a list; none when there is no such list.
   std::vector<std::string> operator[](const std::string& key) const;

   void set(const std::string& key, const std::vector<std::string>& names);

   /// Whether a list was given.
   bool has(const std::string& key) const;

   /// Gives the places a combination has, each with the number of its input or nothing.
   void set_slots(const std::string& key, const std::vector<std::pair<std::string, std::optional<int>>>& slots);

   /// The lists point handlers can use, for an effect catalog.
   json::Object point_lists(const std::vector<std::string>& stages) const;

   /// Some of the lists, for an effect catalog.
   json::Object chosen(const std::vector<std::string>& keys, const std::vector<std::string>& stages) const;

private:
   std::vector<std::string> messages_;
   std::map<std::string, json::Array> lists_;
};

} // namespace jasper::battles
