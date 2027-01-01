/// @file
/// See record_codec.h.
#include "battles/previews/record_codec.h"

#include <algorithm>

#include "battles/entry_tools.h"
#include "collections.h"
#include "compilers/battles/checks.h"

namespace jasper::battle_edits::record_codec
{

namespace
{

using battles::RecordLayout;

const std::vector<int>& per_stat()
{
   static const std::vector<int> kRoles = mapped(RecordLayout::per_stat_roles(), RecordLayout::number_of);
   return kRoles;
}

const battles::CustomRole& custom_role(const TransferTable& table, int role)
{
   return at(table.layout.custom, role - RecordLayout::kFirstCustom);
}

bool is_custom(int role)
{
   return role >= RecordLayout::kFirstCustom;
}

/// The elements a role's value in a record gives, with their places.
std::vector<std::pair<int, json::Value>> elements_of(const TransferTable& table, int role, const std::string& name,
                                                     const json::Value& value)
{
   std::vector<std::pair<int, json::Value>> found;

   if (is_per_stat(role))
   {
      const json::Object* given = value.object();

      if (given == nullptr)
      {
         deny(name, ": a per-stat role takes {stat name: value}");
      }

      std::vector<std::string> unknown = without(given->keys(), table.stat_names);
      std::ranges::sort(unknown);

      if (!unknown.empty())
      {
         deny(name, ": no stat ", join(unknown, ", "));
      }

      for (const auto& [stat, one] : *given)
      {
         found.emplace_back(index_of(table.stat_names, stat), one);
      }

      return found;
   }

   const json::Array* all = value.array();

   if (all == nullptr)
   {
      found.emplace_back(0, value);
      return found;
   }

   int most = shape_of(table, role).count;

   if (count_of(*all) > most)
   {
      deny(name, ": at most ", most, " elements");
   }

   for (size_t i = 0; i < all->size(); i++)
   {
      found.emplace_back(static_cast<int>(i), (*all)[i]);
   }

   return found;
}

} // namespace

std::vector<int> held(const TransferTable& table, bool is_canonical)
{
   std::vector<int> roles;

   for (int id = 0; id < count_of(RecordLayout::engine_roles()); id++)
   {
      if (at(table.layout.offsets, id) != RecordLayout::kAbsent)
      {
         roles.push_back(id);
      }
   }

   std::vector<int> order = table.custom_order();

   for (int i = 0; i < count_of(table.custom_keys); i++)
   {
      roles.push_back(RecordLayout::kFirstCustom + (is_canonical ? at(order, i) : i));
   }

   return roles;
}

bool is_per_stat(int role)
{
   return std::ranges::find(per_stat(), role) != per_stat().end();
}

bool is_all_ones(int role)
{
   static const int kMoves = RecordLayout::number_of("moves");
   static const int kNickname = RecordLayout::number_of("nickname");
   return role == kMoves || role == kNickname;
}

Shape shape_of(const TransferTable& table, int role)
{
   if (is_custom(role))
   {
      const battles::CustomRole& own = custom_role(table, role);
      return {own.name, own.width, own.count, own.offset.value_or(0)};
   }

   return {at(RecordLayout::role_names(), role), at(table.layout.widths, role), at(table.layout.counts, role),
           at(table.layout.offsets, role)};
}

int64_t highest(const TransferTable& table, int role)
{
   return (int64_t{1} << shape_of(table, role).width) - 1;
}

int64_t usual(const TransferTable& table, int role, int element)
{
   if (is_custom(role))
   {
      return custom_role(table, role).default_value;
   }

   if (is_all_ones(role))
   {
      return highest(table, role);
   }

   if (!is_per_stat(role))
   {
      return 0;
   }

   int place = static_cast<int>(std::ranges::find(per_stat(), role) - per_stat().begin());
   return at(at(table.stat_defaults, element), place);
}

int64_t read(std::span<const uint8_t> data, int bit, int bits)
{
   int64_t value = 0;

   for (int i = 0; i < bits; i++)
   {
      int place = bit + i;
      int64_t one = (data[static_cast<size_t>(place / kByteBits)] >> (place % kByteBits)) & 1;
      value |= one << i;
   }

   return value;
}

void write(std::span<uint8_t> data, int bit, int bits, int64_t value)
{
   for (int i = 0; i < bits; i++)
   {
      int place = bit + i;
      uint8_t mask = static_cast<uint8_t>(1 << (place % kByteBits));
      uint8_t& byte = data[static_cast<size_t>(place / kByteBits)];
      byte = static_cast<uint8_t>(((value >> i) & 1) != 0 ? byte | mask : byte & ~mask);
   }
}

int64_t get(const TransferTable& table, std::span<const uint8_t> record, int role, int element)
{
   Shape shape = shape_of(table, role);
   return read(record, shape.offset + element * shape.width, shape.width);
}

void put(const TransferTable& table, std::span<uint8_t> record, int role, int element, int64_t value)
{
   Shape shape = shape_of(table, role);
   write(record, shape.offset + element * shape.width, shape.width, value);
}

Bytes pack(const TransferTable& table, const json::Object& values)
{
   Bytes record(static_cast<size_t>(table.layout.bytes));

   for (const battles::CustomRole& own : table.layout.custom)
   {
      for (int element = 0; element < own.count; element++)
      {
         put(table, record, own.id, element, own.default_value);
      }
   }

   for (const auto& [name, value] : values)
   {
      std::optional<battles::RoleShape> role = table.layout.find(name);

      if (!role)
      {
         deny("the layout holds no role ", battles::quote(name));
      }

      for (const auto& [element, one] : elements_of(table, role->id, name, value))
      {
         const int64_t* number = one.integer();

         if (number == nullptr || *number < 0 || *number > highest(table, role->id))
         {
            deny(name, "[", element, "]: ", json::repr(one), " does not fit ", shape_of(table, role->id).width,
                 " bits");
         }

         put(table, record, role->id, element, *number);
      }
   }

   return record;
}

json::Object unpack(const TransferTable& table, const Bytes& record)
{
   json::Object found;

   for (int role : held(table))
   {
      Shape shape = shape_of(table, role);
      bool is_single = is_custom(role) ? shape.count == 1
                                       : at(RecordLayout::engine_roles(), role).rule == battles::CountRule::One;

      if (is_per_stat(role))
      {
         json::Object by_stat;

         for (int i = 0; i < std::min(shape.count, count_of(table.stat_names)); i++)
         {
            by_stat.set(at(table.stat_names, i), get(table, record, role, i));
         }

         found.set(shape.name, std::move(by_stat));
      }
      else if (is_single)
      {
         found.set(shape.name, get(table, record, role, 0));
      }
      else
      {
         json::Array list;

         for (int i = 0; i < shape.count; i++)
         {
            list.add(get(table, record, role, i));
         }

         found.set(shape.name, std::move(list));
      }
   }

   return found;
}

int bytes_for(int bits)
{
   return (bits + kByteBits - 1) / kByteBits;
}

void add_key(Bytes& bytes, uint32_t key)
{
   for (size_t i = 0; i < sizeof(key); i++)
   {
      bytes.push_back(static_cast<uint8_t>(key >> (i * kByteBits)));
   }
}

uint32_t key_at(std::span<const uint8_t> data, size_t at)
{
   uint32_t key = 0;

   for (size_t i = 0; i < sizeof(key); i++)
   {
      key |= static_cast<uint32_t>(data[at + i]) << (i * kByteBits);
   }

   return key;
}

} // namespace jasper::battle_edits::record_codec
