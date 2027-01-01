/// @file
/// Numbers in the files games keep: the lowest byte comes first.
#pragma once

#include <cstddef>
#include <cstdint>
#include <span>
#include <vector>

namespace jasper
{

using Bytes = std::vector<uint8_t>;

namespace bytes
{

inline constexpr int kBitsPerByte = 8;

/// Writes the lowest bytes of a number, as many as there is room for.
constexpr void put(std::span<uint8_t> to, uint64_t value)
{
   for (uint8_t& byte : to)
   {
      byte = static_cast<uint8_t>(value);
      value >>= kBitsPerByte;
   }
}

/// The number some bytes hold.
constexpr uint32_t number(std::span<const uint8_t> from)
{
   uint32_t value = 0;

   for (size_t i = from.size(); i > 0; i--)
   {
      value = value << kBitsPerByte | from[i - 1];
   }

   return value;
}

/// Adds a number as wide as its type.
template <typename T>
void add(Bytes& to, T value)
{
   size_t at = to.size();
   to.resize(at + sizeof(T));
   put(std::span(to).subspan(at), value);
}

inline void add_all(Bytes& to, const Bytes& more)
{
   to.insert(to.end(), more.begin(), more.end());
}

} // namespace bytes

} // namespace jasper
