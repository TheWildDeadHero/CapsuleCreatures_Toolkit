/// @file
/// Reads and writes the PNG files the tools use. Pixels are read exactly as stored (no color management), and palette
/// images can be read as their indices, which the system's own decoders do not offer.
#pragma once

#include <cstdint>
#include <filesystem>
#include <optional>
#include <vector>

#include "compilers/images.h"

namespace jasper::png
{

/// Reads a PNG file as RGBA pixels.
PixelImage read(const std::filesystem::path& path);

/// Reads a palette PNG as its indices: no color is matched, so imported graphics stay exact.
IndexedImage read_indices(const std::filesystem::path& path);

/// Writes an RGBA image as a PNG file. The same pixels always give the same bytes.
void write(const std::filesystem::path& path, const PixelImage& image);

/// The palette of a PNG file as the file holds it.
struct Palette
{
   std::vector<uint8_t> colors;                     ///< Three bytes per color.
   std::optional<std::vector<uint8_t>> alphas = {};   ///< A byte per color, or nothing when all are opaque.
};

/// Reads the palette of a palette PNG.
Palette read_palette(const std::filesystem::path& path);

/// Writes indices as a palette PNG with 8 bits per pixel; missing folders are created. An index past the palette is
/// refused.
void write(const std::filesystem::path& path, const IndexedImage& image, const Palette& palette);

} // namespace jasper::png
