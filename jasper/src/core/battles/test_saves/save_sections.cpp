/// @file
/// See save_sections.h.
#include "battles/test_saves/save_sections.h"

#include <algorithm>

#include "battles/entry_tools.h"
#include "collections.h"
#include "compilers/battles/inventory_compiler.h"

namespace jasper::battle_edits
{

namespace
{

using bytes::kBitsPerByte;

void add_byte(Bytes& to, int64_t value)
{
   to.push_back(static_cast<uint8_t>(value));
}

void add_half(Bytes& to, int64_t value)
{
   bytes::add(to, static_cast<uint16_t>(value));
}

/// Adds a record at a fixed size.
void add_sized(Bytes& to, Bytes record, int size)
{
   record.resize(static_cast<size_t>(size));
   bytes::add_all(to, record);
}

/// Writes a variable's value where its entry says it is.
void put_variable(Bytes& data, const json::Array& entry, int64_t value)
{
   enum : size_t
   {
      kOffset = 1,
      kWidth = 2,
      kLowest = 4,
      kHighest = 5,
   };

   auto offset = static_cast<size_t>(*entry[kOffset].integer());
   auto width = static_cast<size_t>(*entry[kWidth].integer());
   auto [low, high] = save_shapes::usual_range(static_cast<int>(width));

   if (entry.size() > kHighest)
   {
      low = *entry[kLowest].integer();
      high = *entry[kHighest].integer();
   }

   bytes::put(std::span(data).subspan(offset, width), static_cast<uint64_t>(std::clamp(value, low, high)));
}

} // namespace

SaveSections::SaveSections(const battles::BattleInfo& battle) : battle_(battle)
{
}

Bytes SaveSections::bag(const std::map<int, std::vector<BagSlot>>& slots) const
{
   const battles::InventoryInfo& inventory = battle_.inventory;
   Bytes made;
   add_byte(made, count_of(inventory.pockets));

   for (int i = 0; i < count_of(inventory.pockets); i++)
   {
      auto given = slots.find(i);
      std::vector<BagSlot> in_pocket =
         sorted(at(inventory.pockets, i), given != slots.end() ? given->second : std::vector<BagSlot>());
      add_half(made, count_of(in_pocket));

      for (const BagSlot& slot : in_pocket)
      {
         bytes::add(made, at(inventory.items, slot.item)->save_key);
         add_half(made, slot.count);
      }
   }

   return made;
}

Bytes SaveSections::party() const
{
   Bytes made;
   bytes::add(made, battle_.layout.record_hash);
   add_half(made, battle_.layout.bytes);
   add_byte(made, 0);
   return made;
}

Bytes SaveSections::boxes(const std::map<int64_t, Bytes>& records, int64_t current) const
{
   const battles::StorageInfo& storage = battle_.storage;

   if (storage.slots() == 0)
   {
      return {};
   }

   Bytes used(static_cast<size_t>(battles::StorageInfo::used_bytes(storage.slots())));
   Bytes body;

   for (const auto& [slot, record] : records)
   {
      if (slot < 0 || slot >= storage.slots())
      {
         deny("storage slot ", slot, ": the boxes have ", storage.slots(), " slots");
      }

      used[static_cast<size_t>(slot / kBitsPerByte)] |= static_cast<uint8_t>(1 << (slot % kBitsPerByte));
      add_sized(body, record, storage.record_bytes);
   }

   Bytes made;
   bytes::add(made, battle_.layout.record_hash);
   add_half(made, storage.record_bytes);
   add_byte(made, storage.box_count);
   add_half(made, storage.box_size);
   add_byte(made, current);
   bytes::add_all(made, used);
   bytes::add_all(made, body);
   return made;
}

Bytes SaveSections::nurseries(const std::map<int, NurseryRecords>& held) const
{
   const std::vector<battles::NurseryInfo>& all = battle_.combine.nurseries;
   Bytes made;
   Bytes body;

   if (all.empty())
   {
      return made;
   }

   bool are_several = all.size() > 1;
   bytes::add(made, battle_.layout.record_hash);
   add_half(made, battle_.layout.bytes);

   if (are_several)
   {
      add_byte(made, count_of(all));
   }

   for (int i = 0; i < count_of(all); i++)
   {
      auto given = held.find(i);
      NurseryRecords own = given != held.end() ? given->second : NurseryRecords();
      uint8_t used = 0;

      for (const auto& [slot, one] : own.held)
      {
         used |= static_cast<uint8_t>(1 << slot);
         add_byte(body, one.level);
         bytes::add(body, static_cast<uint32_t>(one.gained));
         add_sized(body, one.record, battle_.layout.bytes);
      }

      if (own.result)
      {
         add_sized(body, *own.result, battle_.layout.bytes);
      }

      if (are_several)
      {
         bytes::add(made, at(all, i).key);
      }

      add_byte(made, at(all, i).slots);
      add_byte(made, used);
      add_byte(made, own.result ? 1 : 0);
   }

   bytes::add_all(made, body);
   return made;
}

Bytes SaveSections::contacts() const
{
   Bytes made;

   if (!battle_.calls)
   {
      return made;
   }

   bytes::add(made, battle_.layout.record_hash);
   add_half(made, battle_.layout.bytes);
   add_byte(made, count_of(battle_.calls->lists));

   for (const battles::ContactList& list : battle_.calls->lists)
   {
      bytes::add(made, list.key);
      add_byte(made, 0);
   }

   return made;
}

Bytes SaveSections::scripts(const std::vector<SaveShape>& shapes, const std::map<std::string, int64_t>& values)
{
   std::map<std::string, int64_t> left = values;
   Bytes body;
   int count = 0;

   for (int i = 0; i < count_of(shapes); i++)
   {
      const SaveShape& shape = at(shapes, i);
      Bytes data(static_cast<size_t>(shape.bytes));

      for (const json::Value& entry : shape.entries)
      {
         const json::Array* fields = shape.kind() == save_shapes::kVariables ? entry.array() : nullptr;

         if (auto value = fields != nullptr ? left.find(*(*fields)[0].text()) : left.end(); value != left.end())
         {
            put_variable(data, *fields, value->second);
            left.erase(value);
         }
      }

      if (shape.bytes > 0)
      {
         count++;
         add_byte(body, i);
         bytes::add(body, shape.hash());
         add_half(body, shape.bytes);
         bytes::add_all(body, data);
      }
   }

   if (!left.empty())
   {
      deny("no script variable ", names_joined(left, [](const auto& one) { return one.first; }));
   }

   if (count > 0)
   {
      body.insert(body.begin(), static_cast<uint8_t>(count));
   }

   return body;
}

std::vector<BagSlot> SaveSections::sorted(const battles::PocketInfo& pocket, std::vector<BagSlot> slots) const
{
   enum : int
   {
      kByNumber = 1,
      kByName = 2,
   };

   if ((pocket.flags & battles::inventory_compiler::kKeepsEmpty) != 0)
   {
      return slots;
   }

   if (pocket.sort == kByNumber || pocket.sort == kByName)
   {
      std::ranges::stable_sort(slots, {}, &BagSlot::item);
   }

   if (pocket.sort == kByName)
   {
      std::ranges::stable_sort(slots, {}, [&](const BagSlot& slot) { return at(battle_.items, slot.item - 1).name; });
   }

   return slots;
}

} // namespace jasper::battle_edits
