/// @file
/// Colors as the GBA shows them.
#pragma once

#include <array>
#include <compare>
#include <cstdint>
#include <optional>
#include <string_view>

#include "json/value.h"

namespace jasper
{

/// A color with 8 bits per channel, as screens and files have it.
struct Rgb
{
   uint8_t r = 0;
   uint8_t g = 0;
   uint8_t b = 0;

   bool operator==(const Rgb&) const = default;

   /// A manifest color ("#rrggbb"), or nothing when the value is something else.
   static std::optional<Rgb> parse(const json::Value& value);

   /// The color as a manifest writes it.
   std::string text() const;
};

/// A color with 5 bits per channel, as the GBA shows it. Colors are ordered by red, green, then blue.
struct Color5
{
   int r = 0;
   int g = 0;
   int b = 0;

   auto operator<=>(const Color5&) const = default;

   /// The nearest color below one with 8-bit channels.
   static Color5 from(Rgb color);

   /// A manifest color, checked.
   static Color5 parse(const json::Value& value, std::string_view where);

   /// The color of a BGR555 number.
   static Color5 from_bgr555(int number);

   /// The color as one BGR555 number.
   int bgr555() const;

   /// The color with 8-bit channels, as the GBA's screen shows it.
   Rgb expanded() const;

   /// Squared distance to another color.
   int distance(Color5 other) const;
};

/// Colors of a 4bpp palette besides the transparent entry 0.
inline constexpr int kPaletteColors = 15;

/// A palette bank without its transparent entry.
using Bank = std::array<Color5, kPaletteColors>;

/// The color a palette bank the map lacks is drawn in (magenta).
inline constexpr Color5 kMissingColor = {31, 0, 31};

} // namespace jasper
