/// @file
/// How a creature's record holds its roles.
#pragma once

#include <cstdint>
#include <map>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "compilers/battles/platform_limits.h"
#include "json/value.h"
#include "ordered_map.h"

namespace jasper::battles
{

/// What decides how many elements a role of the engine has.
enum class CountRule
{
   One,
   Stat,      ///< One per stat.
   Move,      ///< One per move slot.
   Chosen,    ///< The layout chooses.
   Retired,   ///< A role the engine had once; a layout may hold it as a custom one.
};

/// A role the engine knows.
struct EngineRole
{
   std::string name;
   int width;                             ///< Its usual number of bits.
   int count;                             ///< Its usual number of elements.
   CountRule rule;
   std::optional<int> max_width = {};     ///< Most bits; nothing: the width is fixed.
   std::optional<int> max_count = {};     ///< Most elements; nothing: the count is fixed.
};

/// A role the game adds.
struct CustomRole
{
   std::string name;
   int id = 0;
   std::optional<int> offset = {};        ///< Its first bit in the record; nothing: it is computed on read.
   int width;                             ///< Its bits per element.
   int count;
   int64_t default_value;                 ///< Its value in a new record.

   uint32_t name_hash() const;

   /// The key that finds it in a record of another game.
   uint32_t transfer_key() const;
};

/// Where a role is in the record.
struct RoleShape
{
   int id;
   int width;    ///< Its bits per element.
   int count;
};

struct RecordLayout
{
   /// The offset of a role the record does not hold.
   static constexpr int kAbsent = UINT16_MAX;

   /// The first custom role's number.
   static constexpr int kFirstCustom = 0x80;

   /// The engine's roles, by number, and their names.
   static const std::vector<EngineRole>& engine_roles();
   static const std::vector<std::string>& role_names();

   /// The roles with an element per stat, and those the engine had once.
   static const std::vector<std::string>& per_stat_roles();
   static const std::vector<std::string>& retired_roles();

   /// The number of an engine role, or -1.
   static int number_of(const std::string& name);

   /// @name The engine's roles, by number
   ///@{
   std::vector<int> offsets;              ///< The first bit, or kAbsent.
   std::vector<int> widths;
   std::vector<int> counts;
   ///@}

   std::vector<CustomRole> custom;        ///< The custom roles the record holds.
   std::vector<CustomRole> unstored;      ///< The custom roles that are computed on read.
   OrderedMap<int> ids;                   ///< Every role in the record's order, those computed on read last.
   std::vector<std::string> roles;        ///< The roles the record holds, in order.
   int bytes;
   int bits;                              ///< The bits the roles take.
   uint32_t hash;                         ///< Of everything a saved game depends on.
   uint32_t record_hash;                  ///< Of the record alone.
   int stat_count;
   int move_slots;
   int party_size;
   int status_bits;                       ///< Bits of the status in its role.

   /// What a stat the other game doesn't have gets in a transfer: stat, role, value.
   std::map<std::string, std::map<std::string, int>> transfer_defaults;
   int box_bytes;                         ///< The size of the part a creature in a storage box keeps.
   std::vector<std::string> party_roles;  ///< The roles only a party member has.

   /// The custom roles, those computed on read last.
   std::vector<CustomRole> every_custom() const;

   /// A role the record holds, or nothing.
   std::optional<RoleShape> find(const std::string& name) const;

   /// A role computed on read, or nothing.
   std::optional<RoleShape> find_unstored(const std::string& name) const;

   /// The highest value of a role of the engine or the layout.
   int64_t highest_value(const std::string& name) const;
};

namespace layout_compiler
{

inline constexpr int kDefaultMoveSlots = 4;
inline constexpr int kMaxMoveSlots = 8;
inline constexpr int kDefaultPartySize = 6;
inline constexpr int kMaxCustomRoles = 32;
inline constexpr int kMaxCustomCount = 255;     ///< Most elements of a custom role.
inline constexpr int kMaxRoleBits = 32;
inline constexpr int kMaxStatusBits = 6;

/// The roles every battle needs.
const std::vector<std::string>& required_roles();

/// @name Hashes
///@{
uint32_t name_hash(const std::string& name);

/// The keys a custom role and a stat have in a transfer between games.
uint32_t role_key(const std::string& name);
uint32_t stat_key(const std::string& transfer);

/// Joins a number to a hash.
uint32_t fold(uint32_t hash, uint32_t value);
uint32_t hash_of(const std::vector<uint32_t>& values);
///@}

/// Refuses names whose keys are the same.
void check_key_collisions(const std::vector<std::string>& names, uint32_t (*key)(const std::string&),
                          const std::string& what, const std::string& where);

/// Refuses a layout that doesn't state its party size and move slots.
void require_counts(const json::Value& layout, const std::string& where);

/// Checks a layout (structure "monster_layout") and places its roles; throws ManifestError.
/// @param given          the layout: an object, or a list of roles
/// @param stat_count     stats per creature
/// @param status_count   statuses of the battle
/// @param is_for_battle  whether the roles a battle needs must be there
RecordLayout compile(const json::Value& given, const std::string& where, const PlatformLimits& limits, int stat_count,
                     int status_count = 0, bool is_for_battle = true);

/// Refuses a layout whose roles are too narrow for the battle's data.
/// @param needs  the highest value of some roles
void check_fits(const RecordLayout& layout, const std::vector<std::pair<std::string, int64_t>>& needs,
                const std::string& where);

/// The bits of a status in the record.
int status_id_bits(const json::Value& choice, int status_count, const std::string& where);

/// The layout's tables as C++.
std::vector<std::string> write(const RecordLayout& layout);

} // namespace layout_compiler

} // namespace jasper::battles
