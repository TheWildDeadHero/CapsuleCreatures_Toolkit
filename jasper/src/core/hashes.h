/// @file
/// The hash the engine finds things by: FNV-1a with 32 bits.
#pragma once

#include <cstdint>
#include <span>
#include <string_view>

namespace jasper::hashes
{

inline constexpr uint32_t kBasis = 0x811C9DC5;
inline constexpr uint32_t kPrime = 0x01000193;

/// A hash with one more byte in it.
constexpr uint32_t joined(uint32_t hash, uint8_t byte)
{
   return (hash ^ byte) * kPrime;
}

/// The hash of some bytes. @param start  the hash of what comes before them
constexpr uint32_t of(std::span<const uint8_t> bytes, uint32_t start = kBasis)
{
   uint32_t hash = start;

   for (uint8_t byte : bytes)
   {
      hash = joined(hash, byte);
   }

   return hash;
}

constexpr uint32_t of(std::string_view text)
{
   uint32_t hash = kBasis;

   for (char one : text)
   {
      hash = joined(hash, static_cast<uint8_t>(one));
   }

   return hash;
}

} // namespace jasper::hashes
