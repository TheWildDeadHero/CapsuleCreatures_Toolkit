/// @file
/// See record_layout.h.
#include "compilers/battles/record_layout.h"

#include <algorithm>

#include "collections.h"
#include "compilers/battles/checks.h"
#include "hashes.h"
#include "text.h"

namespace jasper::battles
{

namespace
{

std::vector<std::string> names_with(CountRule rule)
{
   return mapped(kept(RecordLayout::engine_roles(), [&](const EngineRole& role) { return role.rule == rule; }),
                 &EngineRole::name);
}

std::optional<RoleShape> shape_of(const std::vector<CustomRole>& roles, const std::string& name)
{
   auto own = std::ranges::find(roles, name, &CustomRole::name);
   return own != roles.end() ? std::optional(RoleShape{own->id, own->width, own->count}) : std::nullopt;
}

} // namespace

uint32_t CustomRole::name_hash() const
{
   return layout_compiler::name_hash(name);
}

uint32_t CustomRole::transfer_key() const
{
   return layout_compiler::role_key(name);
}

const std::vector<EngineRole>& RecordLayout::engine_roles()
{
   using enum CountRule;
   static const std::vector<EngineRole> kRoles = {
      {"species_key", 32, 1, One},          {"seed", 32, 1, One, 32},
      {"owner_id", 16, 1, One, 32},         {"owner_secret", 16, 1, Retired},
      {"experience", 24, 1, One, 32},       {"level", 8, 1, One, 8},
      {"moves", 16, 4, Move, 16},           {"pp", 7, 4, Move, 8},
      {"pp_ups", 2, 4, Move, 8},            {"stat_genes", 5, 6, Stat, 8},
      {"stat_training", 8, 6, Stat, 8},     {"stat_awaken", 8, 6, Stat, 8},
      {"trait", 5, 1, One, 8},              {"passive_selector", 4, 1, One, 8},
      {"held_item", 16, 1, One, 16},        {"current_hp", 16, 1, One, 16},
      {"primary_status", 8, 1, One},        {"friendship", 8, 1, Retired},
      {"form", 8, 1, Retired},              {"nicknamed", 1, 1, Retired},
      {"nickname", 8, 12, Chosen, {}, 12},  {"owner_name", 8, 12, Retired},
      {"capture_device", 32, 1, Retired},   {"text_language", 8, 1, One, 8}};
   return kRoles;
}

const std::vector<std::string>& RecordLayout::role_names()
{
   static const std::vector<std::string> kNames = mapped(engine_roles(), &EngineRole::name);
   return kNames;
}

const std::vector<std::string>& RecordLayout::per_stat_roles()
{
   static const std::vector<std::string> kNames = names_with(CountRule::Stat);
   return kNames;
}

const std::vector<std::string>& RecordLayout::retired_roles()
{
   static const std::vector<std::string> kNames = names_with(CountRule::Retired);
   return kNames;
}

int RecordLayout::number_of(const std::string& name)
{
   return index_of(role_names(), name);
}

std::vector<CustomRole> RecordLayout::every_custom() const
{
   std::vector<CustomRole> all = custom;
   append(all, unstored);
   return all;
}

std::optional<RoleShape> RecordLayout::find(const std::string& name) const
{
   if (std::optional<RoleShape> own = shape_of(custom, name))
   {
      return own;
   }

   int id = number_of(name);
   return id >= 0 && at(offsets, id) != kAbsent ? std::optional(RoleShape{id, at(widths, id), at(counts, id)})
                                                : std::nullopt;
}

std::optional<RoleShape> RecordLayout::find_unstored(const std::string& name) const
{
   return shape_of(unstored, name);
}

int64_t RecordLayout::highest_value(const std::string& name) const
{
   std::optional<RoleShape> shape = find_unstored(name);
   shape = shape ? shape : find(name);
   int width = shape ? shape->width : at(widths, number_of(name));
   return (int64_t{1} << width) - 1;
}

namespace layout_compiler
{

namespace
{

constexpr int kUsualStatCount = 6;
constexpr int kUsualStatusBits = 4;
constexpr int kAutoStatusShare = 2;
constexpr int kBitsPerByte = 8;
constexpr int kBitsPerWord = 32;
constexpr int kBytesPerWord = 4;
constexpr const char* kAuto = "auto";
constexpr const char* kStatusRole = "primary_status";

/// @name What a number joined to the hash is of
///@{
constexpr uint32_t kStatCountTag = 0x100;
constexpr uint32_t kWidthTag = 0x200;
constexpr uint32_t kCountTag = 0x300;
constexpr uint32_t kCustomTag = 0x400;
constexpr uint32_t kPartySizeTag = 0x500;
constexpr uint32_t kStatusBitsTag = 0x600;
constexpr uint32_t kPartyRoleTag = 0x700;
///@}

const Keys kLayoutKeys = {"party_size", "move_slots", "roles", "transfer_defaults", "status_bits"};
const Keys kRoleKeys = {"role", "width", "count", "party"};
const Keys kCustomKeys = {"custom", "width", "count", "default", "stored", "party"};

int bit_length(int value)
{
   int bits = 0;

   for (; value > 0; value /= kAutoStatusShare)
   {
      bits++;
   }

   return bits;
}

int bytes_of(int bits)
{
   return (bits + kBitsPerWord - 1) / kBitsPerWord * kBytesPerWord;
}

uint32_t tagged(uint32_t tag, int value)
{
   return tag | static_cast<uint32_t>(value);
}

/// Places the roles one after the other.
class Builder
{
public:
   Builder(std::string where, int stat_count, int move_slots) :
      where_(std::move(where)), stat_count_(stat_count), move_slots_(move_slots),
      offsets_(RecordLayout::engine_roles().size(), RecordLayout::kAbsent),
      widths_(mapped(RecordLayout::engine_roles(), &EngineRole::width))
   {
      counts_ = mapped(RecordLayout::engine_roles(), [&](const EngineRole& role)
      {
         return role.rule == CountRule::Stat ? stat_count : role.rule == CountRule::Move ? move_slots : role.count;
      });
   }

   /// Places every role: first those a creature keeps in a box, then those of party members.
   void add_all(const json::Array& entries)
   {
      std::vector<std::string> places;
      std::vector<bool> are_in_party;

      for (const json::Value& entry : entries)
      {
         places.push_back(message(where_, "[", places.size(), "]"));
         are_in_party.push_back(is_party_role(entry, places.back()));
      }

      for (bool in_party : {false, true})
      {
         for (size_t i = 0; i < entries.size(); i++)
         {
            if (are_in_party[i] != in_party)
            {
               continue;
            }

            if (in_party && !box_bytes_)
            {
               box_bytes_ = bytes_of(bit_);
               bit_ = *box_bytes_ * kBitsPerByte;
            }

            add(entries[i], in_party, places[i]);
         }
      }
   }

   /// The finished layout.
   RecordLayout finish(int party_size, int status_bits, int max_bytes, bool is_for_battle, const json::Value& defaults,
                       const std::string& defaults_where)
   {
      uint32_t record_hash = hash_;

      if (party_size != kDefaultPartySize)
      {
         fold_in(tagged(kPartySizeTag, party_size));
      }

      if (status_bits != kUsualStatusBits)
      {
         fold_in(tagged(kStatusBitsTag, status_bits));
         record_hash = fold(record_hash, tagged(kStatusBitsTag, status_bits));
      }

      std::vector<std::string> missing = is_for_battle ? without(required_roles(), seen_) : std::vector<std::string>();

      if (!missing.empty())
      {
         refuse(where_, ": battles need the role(s) ", join(missing, ", "));
      }

      int bytes = bytes_of(bit_);

      if (bytes > max_bytes)
      {
         refuse(where_, ": the record needs ", bytes, " bytes, the engine stores at most ", max_bytes);
      }

      check_key_collisions(mapped(custom_, &CustomRole::name), role_key, "custom roles", where_);

      for (size_t i = 0; i < unstored_.size(); i++)
      {
         unstored_[i].id = RecordLayout::kFirstCustom + static_cast<int>(custom_.size() + i);
      }

      OrderedMap<int> ids;

      for (const std::string& name : seen_)
      {
         auto own = std::ranges::find(custom_, name, &CustomRole::name);
         ids.add(name, own != custom_.end() ? own->id : RecordLayout::number_of(name));
      }

      for (const CustomRole& role : unstored_)
      {
         ids.add(role.name, role.id);
      }

      return {.offsets = offsets_, .widths = widths_, .counts = counts_, .custom = custom_, .unstored = unstored_,
              .ids = ids, .roles = seen_, .bytes = bytes, .bits = bit_, .hash = hash_, .record_hash = record_hash,
              .stat_count = stat_count_, .move_slots = move_slots_, .party_size = party_size,
              .status_bits = status_bits, .transfer_defaults = transfer_defaults(defaults, defaults_where),
              .box_bytes = box_bytes_.value_or(bytes), .party_roles = party_roles_};
   }

private:
   static bool is_party_role(const json::Value& entry, const std::string& place)
   {
      if (entry.object() == nullptr || !entry.object()->contains("party"))
      {
         return false;
      }

      const bool* in_party = entry.object()->get("party").flag();

      if (in_party == nullptr)
      {
         refuse(place, ".party: true (only party members hold it) or false");
      }

      if (*in_party && entry.object()->get("stored", true) == json::Value(false))
      {
         refuse(place, ": an unstored role takes no record bits, so it has no part");
      }

      return *in_party;
   }

   void fold_in(uint32_t value)
   {
      hash_ = fold(hash_, value);
   }

   void add(const json::Value& given, bool in_party, const std::string& place)
   {
      const json::Object* entry = given.object();
      std::optional<CustomRole> own;
      bool is_stored = true;
      json::Value named = given;

      if (entry != nullptr && entry->contains("custom"))
      {
         own = custom_role(*entry, place);
         is_stored = *entry->get("stored", true).flag();
         named = own->name;
      }
      else if (entry != nullptr)
      {
         check_keys(given, kRoleKeys, place);
         named = entry->get("role");

         if (position(RecordLayout::retired_roles(), named) >= 0)
         {
            refuse(place, ": ", quote(named), " is a custom role now: {\"custom\": ", quote(named),
                   ", \"width\": ...}");
         }
      }

      if (!own && position(RecordLayout::retired_roles(), named) >= 0)
      {
         // The bare name of a retired role: the custom role with its old shape.
         const EngineRole& shape = at(RecordLayout::engine_roles(), RecordLayout::number_of(*named.text()));
         own = CustomRole{.name = shape.name, .width = shape.width, .count = shape.count, .default_value = 0};
      }

      if (named.text() == nullptr || (!own && RecordLayout::number_of(*named.text()) < 0))
      {
         refuse(place, ": unknown role ", quote(named), " (engine roles: ",
                join(without(RecordLayout::role_names(), RecordLayout::retired_roles()), ", "),
                "; or {\"custom\": name, \"width\": bits})");
      }

      const std::string& name = *named.text();

      if (contains(seen_, name) || std::ranges::find(unstored_, name, &CustomRole::name) != unstored_.end())
      {
         refuse(place, ": role ", quote(name), " listed twice");
      }

      if (own && custom_.size() + unstored_.size() >= kMaxCustomRoles)
      {
         refuse(place, ": at most ", kMaxCustomRoles, " custom roles (stored and unstored)");
      }

      if (!is_stored)
      {
         unstored_.push_back(*own);
         return;
      }

      seen_.push_back(name);

      if (in_party)
      {
         party_roles_.push_back(name);
         fold_in(kPartyRoleTag);
      }

      if (own)
      {
         place_custom_role(*own);
      }
      else
      {
         place_engine_role(RecordLayout::number_of(name), entry, place);
      }
   }

   static CustomRole custom_role(const json::Object& entry, const std::string& place)
   {
      check_keys(entry, kCustomKeys, place);
      const json::Value& name = entry.get("custom");

      if (!is_identifier(name))
      {
         refuse(place, ": custom must be a lower-case identifier, got ", quote(name));
      }

      if (RecordLayout::number_of(*name.text()) >= 0 && !contains(RecordLayout::retired_roles(), *name.text()))
      {
         refuse(place, ": ", quote(name), " is an engine role (list it by name)");
      }

      if (!entry.contains("width"))
      {
         refuse(place, ": a custom role needs a width (1-", kMaxRoleBits, " bits)");
      }

      CustomRole role = {.name = *name.text(),
                         .width = integer(entry.get("width"), 1, kMaxRoleBits, place + ".width"),
                         .count = integer(entry.get("count", 1), 1, kMaxCustomCount, place + ".count"),
                         .default_value = 0};
      role.default_value = whole(entry.get("default", 0), 0, (int64_t{1} << role.width) - 1, place + ".default");

      if (entry.get("stored", true).flag() == nullptr)
      {
         refuse(place, ".stored: true (the record holds it) or false (computed on read)");
      }

      return role;
   }

   void place_custom_role(CustomRole role)
   {
      align(role.width * role.count);
      bool is_retired = contains(RecordLayout::retired_roles(), role.name);
      int number = RecordLayout::number_of(role.name);

      // The old shape keeps the hash its records always had.
      if (is_retired && role.width == at(RecordLayout::engine_roles(), number).width &&
          role.count == at(RecordLayout::engine_roles(), number).count)
      {
         fold_in(static_cast<uint32_t>(number));
      }
      else
      {
         for (uint32_t part : {kCustomTag, role.name_hash(), static_cast<uint32_t>(role.width),
                               static_cast<uint32_t>(role.count)})
         {
            fold_in(part);
         }
      }

      role.id = RecordLayout::kFirstCustom + count_of(custom_);
      role.offset = bit_;
      bit_ += role.width * role.count;
      custom_.push_back(std::move(role));
   }

   void place_engine_role(int id, const json::Object* entry, const std::string& place)
   {
      const EngineRole& role = at(RecordLayout::engine_roles(), id);
      int& width = widths_[static_cast<size_t>(id)];
      int& count = counts_[static_cast<size_t>(id)];

      if (entry != nullptr && entry->contains("width"))
      {
         if (!role.max_width)
         {
            refuse(place, ": the width of role ", quote(role.name), " is fixed (", role.width, " bits)");
         }

         width = integer(entry->get("width"), 1, *role.max_width, place + ".width");
      }

      if (entry != nullptr && entry->contains("count"))
      {
         if (!role.max_count)
         {
            refuse(place, ": the count of role ", quote(role.name), " is fixed by the layout (",
                   role.rule == CountRule::Move   ? "move_slots"
                   : role.rule == CountRule::Stat ? "stats"
                                                  : "1",
                   ")");
         }

         count = integer(entry->get("count"), 1, *role.max_count, place + ".count");
      }

      int size = width * count;
      align(size);
      offsets_[static_cast<size_t>(id)] = bit_;
      fold_in(static_cast<uint32_t>(id));

      if (role.rule == CountRule::Stat && stat_count_ != kUsualStatCount)
      {
         fold_in(tagged(kStatCountTag, stat_count_));
      }

      if (width != role.width)
      {
         fold_in(tagged(kWidthTag, width));
      }

      if ((role.rule == CountRule::Move || role.rule == CountRule::Chosen) && count != role.count)
      {
         fold_in(tagged(kCountTag, count));
      }

      bit_ += size;
   }

   /// Roles of a byte or more start at a byte, which is cheaper to read.
   void align(int size)
   {
      if (size >= kBitsPerByte)
      {
         bit_ = (bit_ + kBitsPerByte - 1) / kBitsPerByte * kBitsPerByte;
      }
   }

   std::map<std::string, std::map<std::string, int>> transfer_defaults(const json::Value& given,
                                                                       const std::string& place) const
   {
      if (given.object() == nullptr)
      {
         refuse(place, ": an object {stat name: value or {per-stat role: value}}");
      }

      std::vector<std::string> held = kept(RecordLayout::per_stat_roles(), [&](const std::string& role)
      {
         return at(offsets_, RecordLayout::number_of(role)) != RecordLayout::kAbsent;
      });
      std::map<std::string, std::map<std::string, int>> found;

      for (const auto& [stat, value] : *given.object())
      {
         json::Object per_role;

         if (value.object() != nullptr)
         {
            per_role = *value.object();
         }
         else
         {
            for (const std::string& role : held)
            {
               per_role.set(role, value);
            }
         }

         if (std::vector<std::string> wrong = without(per_role.keys(), held); !wrong.empty())
         {
            refuse(place, ".", stat, ": ", quote(wrong.front()), " is no per-stat role of the layout (", listed(held),
                   ")");
         }

         std::map<std::string, int>& values = found[stat];

         for (const auto& [role, number] : per_role)
         {
            int width = at(widths_, RecordLayout::number_of(role));
            values[role] = integer(number, 0, (1 << width) - 1, message(place, ".", stat, ".", role));
         }
      }

      return found;
   }

   std::string where_;
   int stat_count_;
   int move_slots_;
   std::vector<int> offsets_;
   std::vector<int> widths_;
   std::vector<int> counts_;
   std::vector<CustomRole> custom_;
   std::vector<CustomRole> unstored_;
   std::vector<std::string> seen_;
   std::vector<std::string> party_roles_;
   int bit_ = 0;
   std::optional<int> box_bytes_;
   uint32_t hash_ = hashes::kBasis;
};

} // namespace

const std::vector<std::string>& required_roles()
{
   static const std::vector<std::string> kRoles = {"species_key", "level", "experience", "moves", "primary_status"};
   return kRoles;
}

uint32_t name_hash(const std::string& name)
{
   return hashes::of(name);
}

uint32_t role_key(const std::string& name)
{
   return name_hash("role:" + name);
}

uint32_t stat_key(const std::string& transfer)
{
   return name_hash("stat:" + transfer);
}

uint32_t fold(uint32_t hash, uint32_t value)
{
   return (hash ^ value) * hashes::kPrime;
}

uint32_t hash_of(const std::vector<uint32_t>& values)
{
   uint32_t hash = hashes::kBasis;

   for (uint32_t value : values)
   {
      hash = fold(hash, value);
   }

   return hash;
}

void check_key_collisions(const std::vector<std::string>& names, uint32_t (*key)(const std::string&),
                          const std::string& what, const std::string& where)
{
   std::map<uint32_t, std::string> seen;

   for (const std::string& name : names)
   {
      uint32_t own = key(name);

      if (auto other = seen.find(own); other != seen.end())
      {
         refuse(where, ": the ", what, " ", quote(other->second), " and ", quote(name),
                " have the same transfer key ", hex_text(own), "; rename one");
      }

      seen[own] = name;
   }
}

void require_counts(const json::Value& layout, const std::string& where)
{
   if (layout.object() == nullptr)
   {
      refuse(where, ": an object {\"party_size\": n, \"move_slots\": n, \"roles\": [...]} (a battle states its party "
                    "size and move slots)");
   }

   std::vector<std::string> missing = without({"party_size", "move_slots"}, layout.object()->keys());

   if (!missing.empty())
   {
      refuse(where, ": needs ", join(missing, ", "), " (no default)");
   }
}

RecordLayout compile(const json::Value& given, const std::string& where, const PlatformLimits& limits, int stat_count,
                     int status_count, bool is_for_battle)
{
   int move_slots = kDefaultMoveSlots;
   int party_size = kDefaultPartySize;
   json::Value defaults = json::Object();
   json::Value status_choice = kAuto;
   json::Value roles = given;
   std::string place = where;

   if (const json::Object* layout = given.object())
   {
      check_keys(given, kLayoutKeys, where);
      move_slots = integer(layout->get("move_slots", kDefaultMoveSlots), 1, kMaxMoveSlots, where + ".move_slots");
      party_size = integer(layout->get("party_size", kDefaultPartySize), 1, limits.max_party_size,
                           where + ".party_size");
      defaults = layout->get("transfer_defaults", defaults);
      status_choice = layout->get("status_bits", kAuto);
      roles = layout->get("roles");
      place = where + ".roles";
   }

   int status_bits = status_id_bits(status_choice, status_count, place + ": status_bits");

   if (roles.array() == nullptr || roles.array()->empty())
   {
      refuse(place, ": a list of role entries");
   }

   Builder builder(place, stat_count, move_slots);
   builder.add_all(*roles.array());
   return builder.finish(party_size, status_bits, limits.max_record_bytes, is_for_battle, defaults,
                         where + ".transfer_defaults");
}

void check_fits(const RecordLayout& layout, const std::vector<std::pair<std::string, int64_t>>& needs,
                const std::string& where)
{
   for (const auto& [role, highest] : needs)
   {
      int id = RecordLayout::number_of(role);

      if (at(layout.offsets, id) != RecordLayout::kAbsent && highest > layout.highest_value(role))
      {
         refuse(where, ": role ", quote(role), " is ", at(layout.widths, id),
                " bits wide, the data needs values up to ", highest);
      }
   }
}

int status_id_bits(const json::Value& choice, int status_count, const std::string& where)
{
   int width = at(RecordLayout::engine_roles(), RecordLayout::number_of(kStatusRole)).width;
   int need = std::max(1, bit_length(status_count));

   if (need > kMaxStatusBits)
   {
      refuse(where, ": ", status_count, " statuses need ", need, " status bits; at most ", kMaxStatusBits);
   }

   if (choice.is(kAuto))
   {
      return std::max(std::min(width / kAutoStatusShare, kMaxStatusBits), need);
   }

   int bits = integer(choice, 1, std::min(width, kMaxStatusBits), where);

   if (bits < need)
   {
      refuse(where, ": ", bits, " bits hold ids up to ", (1 << bits) - 1, ", the data has ", status_count,
             " statuses");
   }

   return bits;
}

std::vector<std::string> write(const RecordLayout& layout)
{
   constexpr int kOffsetDigits = 4;
   constexpr int kRoleDigits = 2;
   std::vector<CustomRole> custom = layout.every_custom();
   std::vector<std::string> lines = {"namespace capsule::monster {", "", "namespace {"};

   auto add_table = [&](const char* type, const char* name, const std::vector<std::string>& values)
   {
      lines.push_back(message("const ", type, " ", name, "[] = {", join(values, ", "), "};"));
      lines.push_back(message("static_assert(sizeof(", name, ") / sizeof(", name,
                              "[0]) == static_cast<int>(Role::NUM_ROLES));"));
   };
   auto number = [](int value) { return std::to_string(value); };
   auto hex = [](int value, int digits) { return hex_text(static_cast<uint32_t>(value), digits); };

   add_table("uint16_t", "kOffsets", mapped(layout.offsets, [&](int offset) { return hex(offset, kOffsetDigits); }));
   add_table("uint8_t", "kWidths", mapped(layout.widths, number));
   add_table("uint8_t", "kCounts", mapped(layout.counts, number));

   if (!custom.empty())
   {
      lines.emplace_back("const RoleSlot kCustom[] = {");

      for (const CustomRole& role : custom)
      {
         lines.push_back(message("    {", hex_text(role.name_hash()), "u, ", role.default_value, "u, ",
                                 role.offset ? number(*role.offset) : "0xFFFF", ", ", role.width, ", ", role.count,
                                 "},   // ", role.name, " (role ", hex(role.id, kRoleDigits),
                                 role.offset ? "" : ", unstored", ")"));
      }

      append(lines,
             std::vector<std::string>{"};", "static_assert(sizeof(kCustom) / sizeof(kCustom[0]) <= kMaxCustomRoles);"});
   }

   append(lines, std::vector<std::string>
   {
      message("static_assert(", layout.bytes, " <= kMaxRecordBytes, \"a larger record than this platform's engine "
              "holds\");"),
      message("static_assert(", layout.party_size, " <= kMaxPartySize, \"a larger party than this platform's engine "
              "holds\");"),
      message("static_assert(", layout.move_slots, " <= kMaxMoveSlots);"), "} // namespace", "",
      message("const Layout kLayout = {kOffsets, kWidths, kCounts, ", custom.empty() ? "nullptr" : "kCustom", ", ",
              hex_text(layout.hash), "u, ", layout.bytes, ", ", layout.box_bytes, ", ", layout.stat_count, ", ",
              layout.move_slots, ", ", layout.party_size, ", ", layout.custom.size(), ", ", layout.unstored.size(),
              ", {0}, ", hex_text(layout.record_hash), "u};"),
      "", "} // namespace capsule::monster"});
   return lines;
}

} // namespace layout_compiler

} // namespace jasper::battles
