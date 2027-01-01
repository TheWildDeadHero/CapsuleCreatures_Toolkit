/// @file
/// A creature's record as bytes, by its layout.
#pragma once

#include <cstdint>
#include <span>
#include <string>
#include <vector>

#include "compilers/battles/transfer_table.h"
#include "json/value.h"

namespace jasper::battle_edits::record_codec
{

using Bytes = std::vector<uint8_t>;
using battles::TransferTable;

inline constexpr int kByteBits = 8;

/// Where a role is in the record.
struct Shape
{
   std::string name;
   int width;      ///< Its bits per element.
   int count;
   int offset;     ///< Its first bit.
};

/// The numbers of the roles a record holds.
/// @param is_canonical  whether the custom roles come in the order of their keys
std::vector<int> held(const TransferTable& table, bool is_canonical = false);

bool is_per_stat(int role);

/// @return whether an element without a value has all its bits set
bool is_all_ones(int role);

Shape shape_of(const TransferTable& table, int role);

/// The highest value an element can have.
int64_t highest(const TransferTable& table, int role);

/// The value of an element in a new record.
int64_t usual(const TransferTable& table, int role, int element);

/// @name Some bits, the lowest first
///@{
int64_t read(std::span<const uint8_t> data, int bit, int bits);
void write(std::span<uint8_t> data, int bit, int bits, int64_t value);
///@}

/// @name An element of a role
///@{
int64_t get(const TransferTable& table, std::span<const uint8_t> record, int role, int element);
void put(const TransferTable& table, std::span<uint8_t> record, int role, int element, int64_t value);
///@}

/// A record's bytes from its values by role; throws DocumentError for what the layout can't hold.
Bytes pack(const TransferTable& table, const json::Object& values);
json::Object unpack(const TransferTable& table, const Bytes& record);

/// The bytes that hold some bits.
int bytes_for(int bits);

/// Adds a key's bytes, the lowest first.
void add_key(Bytes& bytes, uint32_t key);
uint32_t key_at(std::span<const uint8_t> data, size_t at);

} // namespace jasper::battle_edits::record_codec
