/// @file
/// The sections of a test save as the engine reads them.
#pragma once

#include <map>
#include <string>
#include <vector>

#include "battles/test_saves/save_nursery.h"
#include "bytes.h"
#include "compilers/battles/battle_info.h"
#include "scripts/save_shapes.h"

namespace jasper::battle_edits
{

/// An item in the bag.
struct BagSlot
{
   int item;      ///< Its number, from 1.
   int count;
};

/// Makes sections; each throws DocumentError for what doesn't fit, and is empty when the battle has no such thing.
class SaveSections
{
public:
   /// @param battle  must outlive this
   explicit SaveSections(const battles::BattleInfo& battle);

   /// @param slots  by the pocket's number
   Bytes bag(const std::map<int, std::vector<BagSlot>>& slots) const;

   /// A party without members.
   Bytes party() const;

   Bytes boxes(const std::map<int64_t, Bytes>& records, int64_t current) const;
   Bytes nurseries(const std::map<int, NurseryRecords>& held) const;

   /// Contact lists without contacts.
   Bytes contacts() const;

   /// @param values  variables that aren't 0
   static Bytes scripts(const std::vector<SaveShape>& shapes, const std::map<std::string, int64_t>& values);

private:
   /// A pocket's slots in the order its rule gives.
   std::vector<BagSlot> sorted(const battles::PocketInfo& pocket, std::vector<BagSlot> slots) const;

   const battles::BattleInfo& battle_;
};

} // namespace jasper::battle_edits
