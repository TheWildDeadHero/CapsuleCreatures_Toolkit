/// @file
/// See png_file.h.
#include "compilers/png_file.h"

#include <algorithm>
#include <cstdlib>
#include <cstring>
#include <string>
#include <system_error>

#include <zlib.h>

#include "errors.h"
#include "files.h"
#include "text.h"

namespace jasper::png
{

namespace
{

/// @name Color types
///@{
constexpr int kGray = 0;
constexpr int kRgb = 2;
constexpr int kPalette = 3;
constexpr int kGrayAlpha = 4;
constexpr int kRgba = 6;
///@}

/// Channels per color type (0: there is no such type).
constexpr int kChannels[] = {1, 0, 3, 1, 2, 0, 4};

/// @name Row filters
///@{
constexpr uint8_t kFilterNone = 0;
constexpr uint8_t kFilterLeft = 1;
constexpr uint8_t kFilterUp = 2;
constexpr uint8_t kFilterAverage = 3;
constexpr uint8_t kFilterPaeth = 4;
///@}

constexpr int kByteBits = 8;
constexpr int kWideDepth = 16;
constexpr int kChannelMax = 255;

constexpr size_t kWord = 4;              ///< Bytes of a chunk's length, of its type and of its checksum.
constexpr size_t kPaletteEntry = 3;      ///< Bytes of a palette entry.
constexpr size_t kKeySample = 2;         ///< Bytes of a sample in the transparent color of gray and RGB images.

/// @name The header chunk's body
///@{
constexpr size_t kHeaderBytes = 13;
constexpr size_t kDepthAt = 8;
constexpr size_t kColorAt = 9;
constexpr size_t kInterlaceAt = 12;
///@}

/// Largest side read: nothing the tools use comes near it, and a damaged size must not ask for memory without end.
constexpr uint32_t kMaxSide = 32768;

constexpr uint8_t kSignature[] = {0x89, 'P', 'N', 'G', '\r', '\n', 0x1A, '\n'};

using Bytes = std::vector<uint8_t>;

[[noreturn]] void fail(const std::filesystem::path& path, const std::string& problem)
{
   throw ManifestError(message(path.string(), ": ", problem));
}

uint32_t read_big_endian(const uint8_t* at, size_t bytes)
{
   uint32_t value = 0;

   for (size_t i = 0; i < bytes; i++)
   {
      value = value << kByteBits | at[i];
   }

   return value;
}

// -- reading ----------------------------------------------------------------------------------------------------------

/// A PNG file's parts, its pixel rows unfiltered.
struct Contents
{
   Bytes header;
   Bytes palette;
   Bytes transparency;
   Bytes packed;
   Bytes rows;
   int w = 0;
   int h = 0;
   int depth = 0;
   int color = 0;
   size_t row_bytes = 0;

   /// One stored sample of a pixel; small depths are packed, high bits first.
   int sample(int x, int y, int channel) const
   {
      size_t row = static_cast<size_t>(y) * row_bytes;

      if (depth == kByteBits)
      {
         return rows[row + static_cast<size_t>(x * kChannels[color] + channel)];
      }

      int per_byte = kByteBits / depth;
      int shift = kByteBits - depth * (x % per_byte + 1);
      return rows[row + static_cast<size_t>(x / per_byte)] >> shift & ((1 << depth) - 1);
   }

   /// Gray and RGB images name one transparent color.
   uint8_t key_alpha(std::initializer_list<int> samples) const
   {
      if (transparency.size() < samples.size() * kKeySample)
      {
         return PixelImage::kOpaque;
      }

      const uint8_t* at = transparency.data();

      for (int value : samples)
      {
         if (static_cast<int>(read_big_endian(at, kKeySample)) != value)
         {
            return PixelImage::kOpaque;
         }

         at += kKeySample;
      }

      return 0;
   }
};

Bytes read_png(const std::filesystem::path& path)
{
   std::error_code problem;

   if (!std::filesystem::exists(path, problem))
   {
      fail(path, "No such file or directory");
   }

   Bytes file;

   try
   {
      file = read_file(path);
   }
   catch (const FileError& e)
   {
      throw ManifestError(e.what());
   }

   if (file.size() < sizeof(kSignature) || !std::equal(std::begin(kSignature), std::end(kSignature), file.begin()))
   {
      fail(path, "not a PNG file");
   }

   return file;
}

/// Reads the chunks. Each one is a length, a type, a body and a checksum (which is not checked).
Contents read_chunks(const std::filesystem::path& path)
{
   Bytes file = read_png(path);
   Contents png;
   size_t at = sizeof(kSignature);
   std::string type;

   while (at + kWord + kWord <= file.size() && type != "IEND")
   {
      size_t length = read_big_endian(file.data() + at, kWord);
      type.assign(reinterpret_cast<const char*>(file.data()) + at + kWord, kWord);
      at += kWord + kWord;

      if (length > file.size() - at)
      {
         fail(path, "image data is truncated");
      }

      auto first = file.begin() + static_cast<std::ptrdiff_t>(at);
      auto last = first + static_cast<std::ptrdiff_t>(length);
      at += length + kWord;

      if (type == "IHDR")
      {
         png.header.assign(first, last);
      }
      else if (type == "PLTE")
      {
         png.palette.assign(first, last);
      }
      else if (type == "tRNS")
      {
         png.transparency.assign(first, last);
      }
      else if (type == "IDAT")
      {
         png.packed.insert(png.packed.end(), first, last);
      }
   }

   return png;
}

void check_header(Contents& png, const std::filesystem::path& path)
{
   if (png.header.size() != kHeaderBytes)
   {
      fail(path, "missing IHDR");
   }

   uint32_t w = read_big_endian(png.header.data(), kWord);
   uint32_t h = read_big_endian(png.header.data() + kWord, kWord);
   png.depth = png.header[kDepthAt];
   png.color = png.header[kColorAt];

   if (w > kMaxSide || h > kMaxSide)
   {
      fail(path, message("the image is larger than ", static_cast<int64_t>(kMaxSide), " pixels"));
   }

   if (png.header[kInterlaceAt] != 0)
   {
      fail(path, "interlaced PNGs are not supported; save without interlacing");
   }

   if (static_cast<size_t>(png.color) >= std::size(kChannels) || kChannels[png.color] == 0)
   {
      fail(path, message("unknown PNG color type ", png.color));
   }

   if (png.depth == kWideDepth)
   {
      fail(path, "16-bit PNGs are not supported; save as 8-bit");
   }

   bool takes_small_depths = png.color == kGray || png.color == kPalette;
   bool is_small_depth = png.depth > 0 && kByteBits % png.depth == 0;

   if (png.depth != kByteBits && !(takes_small_depths && is_small_depth))
   {
      fail(path, message("unsupported bit depth ", png.depth, " for color type ", png.color));
   }

   if (png.color == kPalette && png.palette.empty())
   {
      fail(path, "palette image without a palette");
   }

   png.w = static_cast<int>(w);
   png.h = static_cast<int>(h);
}

int paeth(int left, int up, int up_left)
{
   int guess = left + up - up_left;
   int from_left = std::abs(guess - left);
   int from_up = std::abs(guess - up);
   int from_corner = std::abs(guess - up_left);

   if (from_left <= from_up && from_left <= from_corner)
   {
      return left;
   }

   return from_up <= from_corner ? up : up_left;
}

/// Undoes the filter each row was stored with.
/// @param data  the rows, each with its filter number before it
void unfilter(Contents& png, const Bytes& data, size_t pixel_bytes)
{
   const uint8_t* stored = data.data();

   for (size_t start = 0; start < png.rows.size(); start += png.row_bytes)
   {
      uint8_t filter = *stored++;

      if (filter > kFilterPaeth)
      {
         throw ManifestError(message("unknown PNG filter ", static_cast<int>(filter)));
      }

      for (size_t i = 0; i < png.row_bytes; i++)
      {
         uint8_t* at = png.rows.data() + start + i;
         bool has_left = i >= pixel_bytes;
         bool has_up = start > 0;
         int left = has_left ? *(at - pixel_bytes) : 0;
         int up = has_up ? *(at - png.row_bytes) : 0;
         int up_left = has_left && has_up ? *(at - png.row_bytes - pixel_bytes) : 0;
         int guess = 0;

         switch (filter)
         {
         case kFilterLeft:
            guess = left;
            break;

         case kFilterUp:
            guess = up;
            break;

         case kFilterAverage:
            guess = (left + up) >> 1;
            break;

         case kFilterPaeth:
            guess = paeth(left, up, up_left);
            break;

         default:
            break;
         }

         *at = static_cast<uint8_t>(*stored++ + guess);
      }
   }
}

Contents read_contents(const std::filesystem::path& path)
{
   Contents png = read_chunks(path);
   check_header(png, path);
   size_t pixel_bits = static_cast<size_t>(kChannels[png.color] * png.depth);
   png.row_bytes = (static_cast<size_t>(png.w) * pixel_bits + kByteBits - 1) / kByteBits;
   png.rows.resize(png.row_bytes * static_cast<size_t>(png.h));

   Bytes data(png.rows.size() + static_cast<size_t>(png.h));
   uLongf unpacked = static_cast<uLongf>(data.size());
   int result = data.empty() ? Z_OK : uncompress(data.data(), &unpacked, png.packed.data(),
                                                 static_cast<uLong>(png.packed.size()));

   // More data than the picture needs is left alone, as the engine's reader does.
   if (result == Z_BUF_ERROR && unpacked < data.size())
   {
      throw ManifestError("image data is truncated");
   }

   if (result != Z_OK && result != Z_BUF_ERROR)
   {
      fail(path, "damaged image data");
   }

   if (unpacked < data.size())
   {
      throw ManifestError("image data is truncated");
   }

   if (png.row_bytes > 0)
   {
      unfilter(png, data, std::max<size_t>(1, pixel_bits / kByteBits));
   }

   return png;
}

/// A pixel's color and alpha.
std::pair<Rgb, uint8_t> pixel(const Contents& png, int x, int y, const std::filesystem::path& path)
{
   int first = png.sample(x, y, 0);
   uint8_t level = static_cast<uint8_t>(first);

   if (png.color == kPalette)
   {
      size_t entry = static_cast<size_t>(first) * kPaletteEntry;

      if (entry + kPaletteEntry > png.palette.size())
      {
         fail(path, message("palette index ", first, " out of range"));
      }

      bool has_alpha = static_cast<size_t>(first) < png.transparency.size();
      const uint8_t* color = png.palette.data() + entry;
      return {{color[0], color[PixelImage::kGreen], color[PixelImage::kBlue]},
              has_alpha ? png.transparency[static_cast<size_t>(first)] : PixelImage::kOpaque};
   }

   if (png.color == kGray)
   {
      level = static_cast<uint8_t>(first * kChannelMax / ((1 << png.depth) - 1));
      return {{level, level, level}, png.key_alpha({first})};
   }

   if (png.color == kGrayAlpha)
   {
      return {{level, level, level}, static_cast<uint8_t>(png.sample(x, y, 1))};
   }

   int green = png.sample(x, y, PixelImage::kGreen);
   int blue = png.sample(x, y, PixelImage::kBlue);
   uint8_t alpha = png.color == kRgba ? static_cast<uint8_t>(png.sample(x, y, PixelImage::kAlpha))
                                      : png.key_alpha({first, green, blue});
   return {{level, static_cast<uint8_t>(green), static_cast<uint8_t>(blue)}, alpha};
}

// -- writing ----------------------------------------------------------------------------------------------------------

void append_word(Bytes& out, uint32_t value)
{
   for (size_t i = kWord; i > 0; i--)
   {
      out.push_back(static_cast<uint8_t>(value >> (i - 1) * kByteBits));
   }
}

void append_chunk(Bytes& out, const char* type, const Bytes& body)
{
   append_word(out, static_cast<uint32_t>(body.size()));
   size_t start = out.size();
   out.insert(out.end(), type, type + kWord);
   out.insert(out.end(), body.begin(), body.end());
   append_word(out, static_cast<uint32_t>(crc32(0, out.data() + start, static_cast<uInt>(out.size() - start))));
}

} // namespace

PixelImage read(const std::filesystem::path& path)
{
   Contents png = read_contents(path);
   PixelImage image = PixelImage::blank(png.w, png.h);

   for (int y = 0; y < png.h; y++)
   {
      for (int x = 0; x < png.w; x++)
      {
         auto [color, alpha] = pixel(png, x, y, path);
         size_t at = static_cast<size_t>(y) * static_cast<size_t>(png.w) + static_cast<size_t>(x);
         image.set(at, color);
         image.rgba[at * PixelImage::kPixelBytes + PixelImage::kAlpha] = alpha;
      }
   }

   return image;
}

IndexedImage read_indices(const std::filesystem::path& path)
{
   Contents png = read_contents(path);

   if (png.color != kPalette)
   {
      fail(path, message("an indexed sheet needs a palette PNG (color type ", kPalette, ")"));
   }

   IndexedImage image = {png.w, png.h, {}};

   for (int y = 0; y < png.h; y++)
   {
      for (int x = 0; x < png.w; x++)
      {
         image.indices.push_back(static_cast<uint8_t>(png.sample(x, y, 0)));
      }
   }

   return image;
}

namespace
{

/// Writes 8-bit samples.
/// @param tables  chunks between the header and the pixels
void write_samples(const std::filesystem::path& path, int w, int h, int color, const Bytes& samples,
                   const std::vector<std::pair<const char*, Bytes>>& tables)
{
   Bytes header;
   append_word(header, static_cast<uint32_t>(w));
   append_word(header, static_cast<uint32_t>(h));
   header.push_back(kByteBits);
   header.push_back(static_cast<uint8_t>(color));
   header.resize(kHeaderBytes);

   Bytes rows;
   auto row_bytes = static_cast<std::ptrdiff_t>(w) * kChannels[color];

   for (int y = 0; y < h; y++)
   {
      auto first = samples.begin() + y * row_bytes;
      rows.push_back(kFilterNone);
      rows.insert(rows.end(), first, first + row_bytes);
   }

   uLongf size = compressBound(static_cast<uLong>(rows.size()));
   Bytes packed(size);

   if (compress2(packed.data(), &size, rows.data(), static_cast<uLong>(rows.size()), Z_BEST_COMPRESSION) != Z_OK)
   {
      fail(path, "the image could not be compressed");
   }

   packed.resize(size);
   Bytes file(std::begin(kSignature), std::end(kSignature));
   append_chunk(file, "IHDR", header);

   for (const auto& [type, body] : tables)
   {
      append_chunk(file, type, body);
   }

   append_chunk(file, "IDAT", packed);
   append_chunk(file, "IEND", {});
   write_file(path, file);
}

} // namespace

void write(const std::filesystem::path& path, const PixelImage& image)
{
   write_samples(path, image.w, image.h, kRgba, image.rgba, {});
}

Palette read_palette(const std::filesystem::path& path)
{
   std::vector<uint8_t> file = read_file(path);
   std::string name = path.filename().string();

   if (file.size() < std::size(kSignature) || !std::equal(std::begin(kSignature), std::end(kSignature), file.begin()))
   {
      throw DocumentError(message(name, ": not a PNG file"));
   }

   Palette palette;
   bool has_colors = false;
   size_t at = std::size(kSignature);

   while (at + kWord + kWord <= file.size())
   {
      size_t length = read_big_endian(file.data() + at, kWord);
      size_t start = at + kWord + kWord;

      if (length > file.size() - start)
      {
         break;
      }

      auto first = file.begin() + static_cast<std::ptrdiff_t>(start);
      std::string type(first - static_cast<std::ptrdiff_t>(kWord), first);
      Bytes body(first, first + static_cast<std::ptrdiff_t>(length));

      if (type == "PLTE")
      {
         palette.colors = std::move(body);
         has_colors = true;
      }
      else if (type == "tRNS")
      {
         palette.alphas = std::move(body);
      }

      at = start + length + kWord;
   }

   if (!has_colors)
   {
      throw DocumentError(message(name, ": not a palette PNG (no PLTE)"));
   }

   return palette;
}

void write(const std::filesystem::path& path, const IndexedImage& image, const Palette& palette)
{
   if (!image.indices.empty() && *std::ranges::max_element(image.indices) >= palette.colors.size() / kPaletteEntry)
   {
      throw DocumentError("an index past the palette");
   }

   std::vector<std::pair<const char*, Bytes>> tables = {{"PLTE", palette.colors}};

   if (palette.alphas)
   {
      tables.emplace_back("tRNS", *palette.alphas);
   }

   std::error_code unwritable;
   std::filesystem::create_directories(path.parent_path(), unwritable);
   write_samples(path, image.w, image.h, kPalette, image.indices, tables);
}

} // namespace jasper::png
