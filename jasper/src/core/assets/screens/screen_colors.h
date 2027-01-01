/// @file
/// Colors of the palettes a screen loads.
#pragma once

#include <string>
#include <vector>

#include "assets/asset_checks.h"
#include "compilers/assets/asset_records.h"
#include "compilers/colors.h"
#include "documents/document.h"
#include "json/value.h"

namespace jasper::screen_colors
{

/// Colors of a bank, the see-through one included.
inline constexpr int kBankSize = 16;

/// Most colors of a palette asset.
inline constexpr int kMaxColors = 512;

/// A bank's worth of grays, for each bank, as a manifest has them.
std::vector<std::string> gray_ramp(int banks = 1);

/// A manifest's color as the GBA's number; throws DocumentError when it is neither "#rrggbb" nor such a number.
int number_of(const json::Value& value);

/// A color as "#rrggbb", its five bits per channel at the top.
std::string hex_of(int number);

/// The colors of a palette asset; grays when it is missing or does not compile.
PaletteWords of(const Document& manifest, const std::string& key, const AssetRules& rules);

/// A color of a palette; one that stands out when the palette ends before it.
Rgb shown(const PaletteWords& colors, int index);

} // namespace jasper::screen_colors
