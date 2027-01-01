/// @file
/// See game_block.h.
#include "saves/game_block.h"

#include <algorithm>

#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "saves/save_image.h"
#include "text.h"

namespace jasper::game_block
{

namespace
{

constexpr const char* kSection = "game";
constexpr const char* kVersion = "version";
constexpr const char* kSize = "size";
constexpr const char* kBytes = "bytes";
constexpr size_t kRowBytes = 16;
constexpr size_t kMostShown = 0x4000;              ///< So many bytes are shown with the zeros at the end.
constexpr int64_t kMostBytes = INT32_MAX;
constexpr int64_t kMostWritten = 0x1000'0000;       ///< A larger block is not made in full: no save chip holds it.

/// @name The section's head in an image
///@{
constexpr size_t kSizeAt = 2;
constexpr size_t kHeadBytes = 6;
///@}

constexpr std::string_view kDigits = "0123456789abcdef";

std::string hex_of(std::span<const uint8_t> bytes, const char* separator = "")
{
   std::vector<std::string> made;

   for (uint8_t one : bytes)
   {
      made.push_back({kDigits[one / kDigits.size()], kDigits[one % kDigits.size()]});
   }

   return join(made, separator);
}

/// The bytes up to the last one that isn't zero.
std::span<const uint8_t> without_end(std::span<const uint8_t> bytes)
{
   while (!bytes.empty() && bytes.back() == 0)
   {
      bytes = bytes.first(bytes.size() - 1);
   }

   return bytes;
}

/// The bytes a block states, without the zeros after them, and its size.
struct Stated
{
   Bytes given;
   size_t size;
};

/// Reads a block without making it at its full size, which may be gigabytes; throws DocumentError.
Stated read(const json::Object& block)
{
   Bytes given = parse(json::words(block.get(kBytes, "")));
   int64_t size = block.integer(kSize, 0);

   if (static_cast<int64_t>(given.size()) > size)
   {
      throw DocumentError(message("the game block holds ", given.size(), " bytes; its size is ", size));
   }

   if (size > kMostBytes)
   {
      throw DocumentError(message("a game block of ", size, " bytes is too large"));
   }

   return {std::move(given), static_cast<size_t>(size)};
}

/// The bytes of a block nothing is wrong with.
std::optional<Bytes> sound(const Document& save)
{
   std::optional<Bytes> block = bytes(save);

   if (std::vector<std::string> problems = check(save); !problems.empty())
   {
      throw DocumentError(problems.front());
   }

   return block;
}

} // namespace

const json::Object* settings(const Document& save)
{
   return save.data().child(kSection);
}

std::optional<Bytes> bytes(const Document& save)
{
   const json::Object* block = settings(save);

   if (block == nullptr)
   {
      return std::nullopt;
   }

   Stated stated = read(*block);

   if (static_cast<int64_t>(stated.size) > kMostWritten)
   {
      throw DocumentError(message("a game block of ", stated.size, " bytes is too large"));
   }

   stated.given.resize(stated.size);
   return std::move(stated.given);
}

Bytes parse(const std::string& text)
{
   constexpr int kHex = 16;
   Bytes made;
   int high = -1;

   for (char one : text)
   {
      if (std::string_view(" \t\r\n\v\f").find(one) != std::string_view::npos)
      {
         continue;
      }

      std::optional<int64_t> digit = whole_number(std::string(1, one), kHex);

      if (!digit)
      {
         throw DocumentError("the game block's bytes are hex digits (two per byte)");
      }

      if (high < 0)
      {
         high = static_cast<int>(*digit);
         continue;
      }

      made.push_back(static_cast<uint8_t>(high * kHex + *digit));
      high = -1;
   }

   if (high >= 0)
   {
      throw DocumentError("the game block's bytes are hex digits (two per byte)");
   }

   return made;
}

void set(Document& save, int64_t version, int64_t size, std::span<const uint8_t> data)
{
   if (version < 0 || version > kMaxVersion)
   {
      throw DocumentError(message("a game block's version is 0-", kMaxVersion));
   }

   if (size < 1)
   {
      throw DocumentError("a game block has 1 byte or more (the game's game_block_bytes())");
   }

   if (static_cast<int64_t>(data.size()) > size)
   {
      throw DocumentError(message(data.size(), " bytes do not fit a ", size, "-byte block"));
   }

   json::Object made = {{kVersion, version}, {kSize, size}, {kBytes, hex_of(without_end(data))}};
   save.edit_data().set(kSection, std::move(made));
}

void set_bytes(Document& save, size_t offset, std::span<const uint8_t> data)
{
   std::optional<Bytes> block = sound(save);

   if (!block)
   {
      throw DocumentError("the test save has no game block (set one first)");
   }

   if (offset > block->size() || data.size() > block->size() - offset)
   {
      throw DocumentError(message("bytes ", offset, "-", offset + data.size() - 1, " are past the ", block->size(),
                                  "-byte block"));
   }

   std::ranges::copy(data, block->begin() + static_cast<std::ptrdiff_t>(offset));
   set(save, settings(save)->integer(kVersion, 0), static_cast<int64_t>(block->size()), *block);
}

void clear(Document& save)
{
   save.edit_data().remove(kSection);
}

void take(Document& save, const std::filesystem::path& path)
{
   std::string name = path.filename().string();
   std::optional<SaveImage> image = SaveImage::newest(read_file(path));

   if (!image)
   {
      throw DocumentError(name + " holds no engine save image");
   }

   const Bytes& section = image->sections[kSection];

   if (section.size() < kHeadBytes)
   {
      throw DocumentError(name + "'s newest copy has no Game section");
   }

   std::span<const uint8_t> all = section;
   uint32_t size = bytes::number(all.subspan(kSizeAt, sizeof(uint32_t)));
   std::span<const uint8_t> block = all.subspan(kHeadBytes);
   set(save, bytes::number(all.first(kSizeAt)), size, block.first(std::min<size_t>(size, block.size())));
}

std::vector<std::string> check(const Document& save)
{
   const json::Object* block = settings(save);

   if (block == nullptr)
   {
      return {};
   }

   std::vector<std::string> problems;
   int64_t version = block->integer(kVersion, -1);

   if (version < 0 || version > kMaxVersion)
   {
      problems.push_back(message("game: version ", json::repr(block->get(kVersion)), " (0-", kMaxVersion, ")"));
   }

   if (block->integer(kSize, 0) < 1)
   {
      problems.push_back(message("game: size ", json::repr(block->get(kSize)), " (1 or more bytes)"));
      return problems;
   }

   try
   {
      read(*block);
   }
   catch (const DocumentError& error)
   {
      problems.push_back(message("game: ", error.what()));
   }

   return problems;
}

Bytes with_block(const Bytes& image, const Document& save)
{
   std::optional<Bytes> block = sound(save);

   if (!block)
   {
      return image;
   }

   std::optional<SaveImage> read = SaveImage::read(image);

   if (!read)
   {
      throw DocumentError("the engine's save image could not be read back");
   }

   Bytes section;
   bytes::add(section, static_cast<uint16_t>(settings(save)->integer(kVersion, 0)));
   bytes::add(section, static_cast<uint32_t>(block->size()));
   bytes::add_all(section, *block);
   read->sections[kSection] = std::move(section);
   return read->bytes();
}

std::vector<std::string> hex_rows(const Document& save)
{
   std::vector<std::string> rows;
   const json::Object* block = settings(save);

   if (block == nullptr)
   {
      return rows;
   }

   Stated stated = read(*block);
   Bytes& all = stated.given;

   // The zeros at the end of a large block are left out: its size says that they are there.
   all.resize(std::max(all.size(), std::min(stated.size, kMostShown)));

   for (size_t at = 0; at < all.size(); at += kRowBytes)
   {
      rows.push_back(hex_of(std::span(all).subspan(at, std::min(kRowBytes, all.size() - at)), " "));
   }

   return rows;
}

std::optional<std::string> describe(const Document& save)
{
   const json::Object* block = settings(save);

   if (block == nullptr)
   {
      return std::nullopt;
   }

   try
   {
      Stated stated = read(*block);
      return message("game block: version ", json::words(block->get(kVersion)), ", ", stated.size, " bytes (",
                     without_end(stated.given).size(), " up to the last non-zero byte)");
   }
   catch (const DocumentError& error)
   {
      return message("game block: ", error.what());
   }
}

} // namespace jasper::game_block
