/// @file
/// See record_exchange.h.
#include "battles/previews/record_exchange.h"

#include <algorithm>

#include "battles/entry_tools.h"
#include "collections.h"

namespace jasper::battle_edits
{

std::vector<std::string> ImportedRecord::flags() const
{
   std::vector<std::string> found;

   for (const auto& [is_set, name] : {std::pair{is_narrowed, "narrowed"}, std::pair{is_dropped, "dropped"},
                                      std::pair{is_defaulted, "defaulted"}, std::pair{is_egg, "egg"}})
   {
      if (is_set)
      {
         found.emplace_back(name);
      }
   }

   return found;
}

namespace record_exchange
{

namespace
{

using battles::RecordLayout;
using battles::TransferTable;
using record_codec::Bytes;
using record_codec::kByteBits;

constexpr uint8_t kVersion = 2;
constexpr size_t kHeaderBytes = 2;       ///< The version and the number of engine roles.
constexpr size_t kShapeBytes = 2;        ///< A role's width and count.
constexpr int kMostBits = 32;
constexpr const char* kBadShape = "BadShape";

struct SentRole
{
   bool is_custom;
   uint32_t key;                         ///< The role's number, or a custom role's key.
   int width;
   int count;
   int bit;                              ///< Its first bit in what was sent.
};

/// What a sender says about its record.
struct Header
{
   std::vector<SentRole> roles;
   std::vector<uint32_t> stats;          ///< Their keys.
};

void need(const Bytes& data, size_t bytes)
{
   if (data.size() < bytes)
   {
      deny("Truncated");
   }
}

/// A list of keys, each larger than the one before it.
/// @param at  where the list starts; then where it ends
std::vector<uint32_t> keys_at(const Bytes& data, size_t& at)
{
   need(data, at + 1);
   size_t count = data[at];
   size_t first = at + 1;
   at = first + count * sizeof(uint32_t);
   need(data, at);

   std::vector<uint32_t> keys;

   for (size_t i = first; i < at; i += sizeof(uint32_t))
   {
      keys.push_back(record_codec::key_at(data, i));
   }

   if (std::ranges::adjacent_find(keys, std::greater_equal<>()) != keys.end())
   {
      deny(kBadShape);
   }

   return keys;
}

Header parse(const Bytes& data)
{
   need(data, kHeaderBytes);

   if (data[0] != kVersion)
   {
      deny("BadVersion");
   }

   int engine_count = data[1];
   size_t at = kHeaderBytes + static_cast<size_t>(record_codec::bytes_for(engine_count));
   need(data, at);

   Header found;
   std::vector<std::pair<bool, uint32_t>> keys;

   for (int id = 0; id < engine_count; id++)
   {
      if (record_codec::read(data, static_cast<int>(kHeaderBytes) * kByteBits + id, 1) != 0)
      {
         keys.emplace_back(false, static_cast<uint32_t>(id));
      }
   }

   for (uint32_t key : keys_at(data, at))
   {
      keys.emplace_back(true, key);
   }

   found.stats = keys_at(data, at);
   need(data, at + kShapeBytes * keys.size());
   int bit = static_cast<int>(at + kShapeBytes * keys.size()) * kByteBits;

   for (const auto& [is_custom, key] : keys)
   {
      int width = data[at];
      int count = data[at + 1];
      bool is_of_stats = !is_custom && record_codec::is_per_stat(static_cast<int>(key));

      if (width < 1 || width > kMostBits || count < 1 || (is_of_stats && count != count_of(found.stats)))
      {
         deny(kBadShape);
      }

      found.roles.push_back({is_custom, key, width, count, bit});
      bit += width * count;
      at += kShapeBytes;
   }

   need(data, static_cast<size_t>(record_codec::bytes_for(bit)));
   return found;
}

/// Puts what was sent into a record of this game.
class Receiver
{
public:
   Receiver(const TransferTable& table, const Bytes& data) :
      table_(table), data_(data), header_(parse(data)), held_(record_codec::held(table)),
      record_(static_cast<size_t>(table.layout.bytes))
   {
   }

   ImportedRecord run()
   {
      for (int role : held_)
      {
         for (int element = 0; element < record_codec::shape_of(table_, role).count; element++)
         {
            record_codec::put(table_, record_, role, element, record_codec::usual(table_, role, element));
         }
      }

      for (const SentRole& sent : header_.roles)
      {
         take(sent);
      }

      std::vector<int> whole = kept(held_, [&](int role) { return is_whole(role); });
      std::set<std::string> received;

      for (int role : whole)
      {
         if (!narrowed_.contains(role))
         {
            received.insert(record_codec::shape_of(table_, role).name);
         }
      }

      return {.record = record_codec::unpack(table_, record_),
              .received = std::move(received),
              .is_narrowed = !narrowed_.empty(),
              .is_dropped = is_dropped_,
              .is_defaulted = whole.size() < held_.size(),
              .is_egg = is_egg_};
   }

private:
   std::optional<int> role_of(const SentRole& sent) const
   {
      int role = static_cast<int>(sent.key);

      if (sent.is_custom)
      {
         auto found = std::ranges::find(table_.custom_keys, sent.key);

         if (found == table_.custom_keys.end())
         {
            return std::nullopt;
         }

         role = RecordLayout::kFirstCustom + static_cast<int>(found - table_.custom_keys.begin());
      }

      bool is_held = std::ranges::find(held_, role) != held_.end();
      return is_held ? std::optional(role) : std::nullopt;
   }

   void take(const SentRole& sent)
   {
      std::optional<int> role = role_of(sent);

      if (!role)
      {
         is_dropped_ = true;
         bool marks_eggs = sent.is_custom && sent.key == battles::layout_compiler::role_key(TransferTable::kEggRole);
         is_egg_ = is_egg_ || (marks_eggs && record_codec::read(data_, sent.bit, sent.width) != 0);
         return;
      }

      for (int element = 0; element < sent.count; element++)
      {
         take(sent, *role, element);
      }
   }

   void take(const SentRole& sent, int role, int element)
   {
      int64_t value = record_codec::read(data_, sent.bit + element * sent.width, sent.width);
      int64_t top = record_codec::highest(table_, role);
      bool is_empty = record_codec::is_all_ones(role) && value == (int64_t{1} << sent.width) - 1;
      bool is_cut = !is_empty && value > top;
      int to = element;

      if (is_empty || is_cut)
      {
         value = top;
      }

      if (record_codec::is_per_stat(role))
      {
         auto found = std::ranges::find(table_.stat_keys, at(header_.stats, element));

         if (found == table_.stat_keys.end())
         {
            is_dropped_ = true;
            return;
         }

         to = static_cast<int>(found - table_.stat_keys.begin());
      }

      if (to >= record_codec::shape_of(table_, role).count)
      {
         is_dropped_ = is_dropped_ || value != record_codec::usual(table_, role, element);
         return;
      }

      if (is_cut)
      {
         narrowed_.insert(role);
      }

      record_codec::put(table_, record_, role, to, value);
   }

   /// Whether everything a role holds was sent.
   bool is_whole(int role) const
   {
      bool is_custom = role >= RecordLayout::kFirstCustom;
      uint32_t key = is_custom ? at(table_.custom_keys, role - RecordLayout::kFirstCustom)
                               : static_cast<uint32_t>(role);
      int sent = place_of_first(header_.roles, [&](const SentRole& one)
      {
         return one.is_custom == is_custom && one.key == key;
      });

      if (sent < 0)
      {
         return false;
      }

      if (!record_codec::is_per_stat(role))
      {
         return record_codec::shape_of(table_, role).count <= at(header_.roles, sent).count;
      }

      return std::ranges::all_of(table_.stat_keys, [&](uint32_t stat)
      {
         return std::ranges::find(header_.stats, stat) != header_.stats.end();
      });
   }

   const TransferTable& table_;
   const Bytes& data_;
   Header header_;
   std::vector<int> held_;
   Bytes record_;
   std::set<int> narrowed_;
   bool is_dropped_ = false;
   bool is_egg_ = false;
};

void add_keys(Bytes& sent, const std::vector<uint32_t>& keys, const std::vector<int>& order)
{
   sent.push_back(static_cast<uint8_t>(keys.size()));

   for (int i : order)
   {
      record_codec::add_key(sent, at(keys, i));
   }
}

} // namespace

Bytes send(const TransferTable& table, const json::Object& values)
{
   Bytes record = record_codec::pack(table, values);
   std::vector<int> held = record_codec::held(table, true);
   int engine_count = count_of(RecordLayout::engine_roles());
   Bytes mask(static_cast<size_t>(record_codec::bytes_for(engine_count)));
   Bytes sent = {kVersion, static_cast<uint8_t>(engine_count)};

   for (int role : held)
   {
      if (role < engine_count)
      {
         record_codec::write(mask, role, 1, 1);
      }
   }

   append(sent, mask);
   std::vector<int> stat_order = table.stat_order();
   add_keys(sent, table.custom_keys, table.custom_order());
   add_keys(sent, table.stat_keys, stat_order);
   int bits = 0;

   for (int role : held)
   {
      record_codec::Shape shape = record_codec::shape_of(table, role);
      sent.push_back(static_cast<uint8_t>(shape.width));
      sent.push_back(static_cast<uint8_t>(shape.count));
      bits += shape.width * shape.count;
   }

   Bytes values_sent(static_cast<size_t>(record_codec::bytes_for(bits)));
   int bit = 0;

   for (int role : held)
   {
      record_codec::Shape shape = record_codec::shape_of(table, role);

      for (int element = 0; element < shape.count; element++)
      {
         int from = record_codec::is_per_stat(role) ? at(stat_order, element) : element;
         record_codec::write(values_sent, bit, shape.width, record_codec::get(table, record, role, from));
         bit += shape.width;
      }
   }

   append(sent, values_sent);
   return sent;
}

ImportedRecord receive(const TransferTable& table, const Bytes& data)
{
   return Receiver(table, data).run();
}

} // namespace record_exchange

} // namespace jasper::battle_edits
