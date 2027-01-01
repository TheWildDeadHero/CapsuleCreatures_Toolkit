/// @file
/// The items that creatures without an owner can hold.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <vector>

#include "compilers/battles/content_info.h"
#include "compilers/battles/source_lines.h"
#include "compilers/fraction.h"
#include "json/value.h"

namespace jasper::battles
{

struct ItemFields;

struct UnownedItem
{
   int item;
   int share;               ///< Of the draw's outcomes.
   Fraction chance;
};

struct UnownedItems
{
   static constexpr int kMaxItems = 4;
   static constexpr const char* kKey = "unowned_items";
   static constexpr const char* kRollKey = "unowned_item_roll";

   /// @return where in the draw the outcomes without an item are
   static const std::vector<std::string>& empty_places();

   /// @return the items of a battle's species, or nothing when none has any
   static std::optional<UnownedItems> read(const json::Object& battle, const std::string& where,
                                           const std::string& structure_where);

   void check_items(const std::vector<std::optional<ItemFields>>& fields, const std::vector<std::string>& item_names,
                    const std::string& where) const;

   Lines write(const std::vector<SpeciesInfo>& species) const;

   int out_of = 0;
   bool empty_first = false;
   std::vector<std::pair<std::string, std::vector<UnownedItem>>> by_species;
};

} // namespace jasper::battles
