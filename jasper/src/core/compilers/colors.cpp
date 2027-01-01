/// @file
/// See colors.h.
#include "compilers/colors.h"

#include <charconv>
#include <cstdio>

#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr int kDroppedBits = 3;    ///< Bits an 8-bit channel loses.
constexpr int kRepeatShift = 2;    ///< Shift that repeats a channel's top bits below it when it is made 8 bits wide.
constexpr int kGreenShift = 5;     ///< Position of green in a BGR555 number.
constexpr int kBlueShift = 10;     ///< Position of blue in a BGR555 number.
constexpr int kMaxChannel = 31;    ///< The highest value of a 5-bit channel.
constexpr size_t kHexLength = 7;   ///< Length of a "#rrggbb" text.
constexpr size_t kChannelDigits = 2;
constexpr int kHexBase = 16;

bool looks_like_color(const std::string* text)
{
   return text != nullptr && text->size() == kHexLength && text->front() == '#';
}

} // namespace

std::optional<Rgb> Rgb::parse(const json::Value& value)
{
   const std::string* text = value.text();

   if (!looks_like_color(text))
   {
      return std::nullopt;
   }

   constexpr size_t kChannels = 3;
   std::array<uint8_t, kChannels> channels{};

   for (size_t i = 0; i < channels.size(); i++)
   {
      const char* start = text->data() + 1 + i * kChannelDigits;
      auto [end, problem] = std::from_chars(start, start + kChannelDigits, channels[i], kHexBase);

      if (problem != std::errc() || end != start + kChannelDigits)
      {
         return std::nullopt;
      }
   }

   auto [r, g, b] = channels;
   return Rgb{r, g, b};
}

std::string Rgb::text() const
{
   std::array<char, kHexLength + 1> room{};
   std::snprintf(room.data(), room.size(), "#%02x%02x%02x", r, g, b);
   return room.data();
}

Color5 Color5::from(Rgb color)
{
   return {color.r >> kDroppedBits, color.g >> kDroppedBits, color.b >> kDroppedBits};
}

Color5 Color5::parse(const json::Value& value, std::string_view where)
{
   if (!looks_like_color(value.text()))
   {
      throw ManifestError(message(where, ": colors are strings like '#336699', got ", json::repr(value)));
   }

   std::optional<Rgb> found = Rgb::parse(value);

   if (!found)
   {
      throw ManifestError(message(where, ": bad color ", json::repr(value)));
   }

   return from(*found);
}

Color5 Color5::from_bgr555(int number)
{
   return {number & kMaxChannel, number >> kGreenShift & kMaxChannel, number >> kBlueShift & kMaxChannel};
}

int Color5::bgr555() const
{
   return r | g << kGreenShift | b << kBlueShift;
}

Rgb Color5::expanded() const
{
   auto widen = [](int channel)
   {
      return static_cast<uint8_t>(channel << kDroppedBits | channel >> kRepeatShift);
   };

   return {widen(r), widen(g), widen(b)};
}

int Color5::distance(Color5 other) const
{
   int dr = r - other.r;
   int dg = g - other.g;
   int db = b - other.b;
   return dr * dr + dg * dg + db * db;
}

} // namespace jasper
