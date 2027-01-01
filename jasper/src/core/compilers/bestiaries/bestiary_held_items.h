/// @file
/// The items a bestiary's entries can hold, from the battle's species.
#pragma once

#include <string>
#include <vector>

#include "compilers/bestiaries/bestiary_parts.h"
#include "compilers/fraction.h"
#include "compilers/species.h"

namespace jasper::bestiaries
{

struct EntryItem
{
   std::string item;
   int number;          ///< The item's, from 1.
   int share;           ///< Of the draw's outcomes.
   Fraction chance;
};

struct HeldItems
{
   static HeldItems read(const Species& battle, const std::vector<Entry>& entries, const std::string& where);

   int out_of;
   std::vector<std::vector<EntryItem>> entries;
};

} // namespace jasper::bestiaries
