/// @file
/// See screen_colors.h.
#include "assets/screens/screen_colors.h"

#include <algorithm>

#include "assets/asset_list.h"
#include "assets/screens/screen_graphics.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::screen_colors
{

std::vector<std::string> gray_ramp(int banks)
{
   constexpr int kGrayStep = 2;
   constexpr int kBrightest = 31;
   std::vector<std::string> colors;

   for (int i = 0; i < banks * kBankSize; i++)
   {
      int gray = std::min(kBrightest, i % kBankSize * kGrayStep);
      colors.push_back(hex_of(Color5{gray, gray, gray}.bgr555()));
   }

   return colors;
}

int number_of(const json::Value& value)
{
   constexpr int kMaxBgr555 = 0x7FFF;

   if (const int64_t* number = value.integer())
   {
      if (*number < 0 || *number > kMaxBgr555)
      {
         throw DocumentError(message(*number, " is not a BGR555 colour (0-", kMaxBgr555, ")"));
      }

      return static_cast<int>(*number);
   }

   if (std::optional<Rgb> color = Rgb::parse(value))
   {
      return Color5::from(*color).bgr555();
   }

   throw DocumentError(message("colours are '#rrggbb' or a BGR555 number, got ", json::repr(value)));
}

std::string hex_of(int number)
{
   constexpr int kDroppedBits = 3;
   Color5 color = Color5::from_bgr555(number);
   auto channel = [](int bits) { return static_cast<uint8_t>(bits << kDroppedBits); };
   return Rgb{channel(color.r), channel(color.g), channel(color.b)}.text();
}

PaletteWords of(const Document& manifest, const std::string& key, const AssetRules& rules)
{
   const json::Object* asset = asset_list::find(manifest.data(), key);

   if (asset != nullptr && asset->get("kind").is(screen_graphics::kPalette))
   {
      AssetReport report = asset_checks::compile(manifest, *asset, rules);

      if (report.compiled != nullptr && !report.compiled->palettes.empty())
      {
         return report.compiled->palettes.front().colors;
      }
   }

   PaletteWords grays;
   std::ranges::transform(gray_ramp(), std::back_inserter(grays),
                          [](const std::string& color) { return number_of(color); });
   return grays;
}

Rgb shown(const PaletteWords& colors, int index)
{
   bool is_there = index >= 0 && index < static_cast<int>(colors.size());
   return (is_there ? Color5::from_bgr555(colors[static_cast<size_t>(index)]) : kMissingColor).expanded();
}

} // namespace jasper::screen_colors
