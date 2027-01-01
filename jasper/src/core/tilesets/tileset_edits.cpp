/// @file
/// See tileset_edits.h.
#include "tilesets/tileset_edits.h"

#include <algorithm>
#include <charconv>

#include "compilers/png_file.h"
#include "compilers/tileset_rules.h"
#include "documents/document_images.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::tileset_edits
{

namespace
{

constexpr std::string_view kSheets = "sheets";
constexpr std::string_view kMetatiles = "metatiles";

/// The number of a name's second copy: "name_2".
constexpr int kSecondCopy = 2;

void check_size(int w, int h)
{
   if (w <= 0 || h <= 0 || w % Tile::kSize != 0 || h % Tile::kSize != 0)
   {
      throw DocumentError(message("sheet images are multiples of ", Tile::kSize, " pixels, this one is ", w, "x", h));
   }
}

/// Where an entry of a list is, or -1.
int position_of(const json::Object& tileset, std::string_view list, const std::string& name)
{
   const json::Array* items = tileset.array(list);

   for (size_t i = 0; items != nullptr && i < items->size(); i++)
   {
      const json::Object* item = (*items)[i].object();

      if (item != nullptr && item->get("name").is(name))
      {
         return static_cast<int>(i);
      }
   }

   return -1;
}

size_t known_position(const json::Object& tileset, std::string_view list, const std::string& name)
{
   int position = position_of(tileset, list, name);

   if (position < 0)
   {
      // The list's name without its s.
      throw DocumentError(message("no ", list.substr(0, list.size() - 1), " ", json::repr(name)));
   }

   return static_cast<size_t>(position);
}

/// The tiles of a metatile, for changing them.
json::Array& tiles_of(json::Object& metatile)
{
   if (metatile.array("tiles") == nullptr)
   {
      metatile.set("tiles", json::Array::repeat(nullptr, kMetatileTiles));
   }

   return *metatile.edit_array("tiles");
}

json::Value written(const std::optional<TileRef>& ref)
{
   return ref ? json::Value(text_of(*ref)) : json::Value();
}

std::string small(std::string text)
{
   std::ranges::transform(text, text.begin(), [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
   return text;
}

} // namespace

int64_t whole(const json::Value& value, int64_t least, int64_t most, const std::string& what)
{
   const int64_t* number = value.integer();

   if (number == nullptr || *number < least || *number > most)
   {
      throw DocumentError(message(what, " is ", least, "-", most));
   }

   return *number;
}

std::string unique_name(const std::vector<std::string>& existing, const std::string& base)
{
   std::string name = base;

   for (int number = kSecondCopy; contains(existing, name); number++)
   {
      name = message(base, "_", number);
   }

   return name;
}

std::vector<std::string> names(const json::Object& tileset, std::string_view list)
{
   const json::Array* items = tileset.array(list);
   std::vector<std::string> found;

   for (const json::Object* item : items != nullptr ? items->objects() : std::vector<const json::Object*>())
   {
      if (const std::string* name = item->text("name"))
      {
         found.push_back(*name);
      }
   }

   return found;
}

const json::Object& find(const json::Object& tileset, std::string_view list, const std::string& name)
{
   size_t position = known_position(tileset, list, name);
   return *(*tileset.array(list))[position].object();
}

json::Object& edit(json::Object& tileset, std::string_view list, const std::string& name)
{
   size_t position = known_position(tileset, list, name);
   return *tileset.edit_array(list)->edit(position).edit_object();
}

// -- sheets -----------------------------------------------------------------------------------------------------------

std::string add_image_sheet(Document& document, const std::string& wanted, const PixelImage& image)
{
   check_size(image.w, image.h);
   std::string name = unique_name(names(document.data(), kSheets), wanted);
   std::string path = document_images::unique_path(document, std::string(kSheets), name);
   document.add_image(path, image);
   document.edit_data().array_or_new(kSheets).add(json::Object{{"name", name}, {"palette", "auto"}, {"image", path}});
   return name;
}

std::string add_indexed_sheet(Document& document, const std::string& wanted, const std::filesystem::path& source)
{
   IndexedImage image = png::read_indices(source);
   check_size(image.w, image.h);
   int highest = *std::ranges::max_element(image.indices);

   if (highest > tileset_compiler::kMaxPixel4bpp)
   {
      throw DocumentError(message("the image uses palette index ", highest, "; 4bpp tiles use 0-",
                                  tileset_compiler::kMaxPixel4bpp));
   }

   std::string name = unique_name(names(document.data(), kSheets), wanted);
   std::string relative = document_images::unique_path(document, std::string(kSheets), name);
   std::filesystem::path copy = document.path().parent_path() / relative;
   std::error_code unwritable;
   std::filesystem::create_directories(copy.parent_path(), unwritable);
   write_file(copy, read_file(source));
   document.edit_data().array_or_new(kSheets).add(json::Object{{"name", name}, {"image", relative},
                                                               {"indexed", true}});
   return name;
}

void set_transparent(json::Object& tileset, const std::string& sheet, const std::optional<std::string>& color)
{
   json::Object& found = edit(tileset, kSheets, sheet);

   if (!found.contains("image"))
   {
      throw DocumentError("only image sheets take a transparent color (shape sheets use palette entry 0)");
   }

   if (!color)
   {
      found.remove("transparent");
      return;
   }

   if (!Rgb::parse(small(*color)))
   {
      throw DocumentError(message("a transparent color looks like #ff00ff, not ", json::repr(*color)));
   }

   found.set("transparent", small(*color));
}

std::optional<Rgb> source_color(const Document& document, const std::string& sheet, int x, int y)
{
   int position = position_of(document.data(), kSheets, sheet);

   if (position < 0)
   {
      return std::nullopt;
   }

   const std::string* path = find(document.data(), kSheets, sheet).text("image");
   std::optional<PixelImage> image = path != nullptr ? document_images::read(document, *path) : std::nullopt;

   if (!image || x < 0 || y < 0 || x >= image->w || y >= image->h)
   {
      return std::nullopt;
   }

   size_t at = static_cast<size_t>(y * image->w + x) * PixelImage::kPixelBytes;
   return Rgb{image->rgba[at], image->rgba[at + PixelImage::kGreen], image->rgba[at + PixelImage::kBlue]};
}

// -- tile references --------------------------------------------------------------------------------------------------

std::string text_of(const TileRef& ref)
{
   return message(ref.sheet, ":", ref.index, ref.flips & Tile::kFlipH ? "h" : "", ref.flips & Tile::kFlipV ? "v" : "");
}

std::optional<TileRef> parse(const json::Value& value)
{
   const std::string* text = value.text();
   size_t colon = text != nullptr ? text->find(':') : std::string::npos;

   if (colon == std::string::npos)
   {
      return std::nullopt;
   }

   TileRef ref{text->substr(0, colon)};
   const char* end = text->data() + text->size();
   auto [marks, problem] = std::from_chars(text->data() + colon + 1, end, ref.index);

   if (problem != std::errc() || ref.index < 0 || (*text)[colon + 1] == '-')
   {
      return std::nullopt;
   }

   for (; marks != end; marks++)
   {
      if (*marks != 'h' && *marks != 'v')
      {
         return std::nullopt;
      }

      ref.flips |= *marks == 'h' ? Tile::kFlipH : Tile::kFlipV;
   }

   return ref;
}

TileRows block(const SheetPick& picked, int columns, int flips)
{
   TileRows rows;

   for (int y = 0; y < picked.h; y++)
   {
      std::vector<std::optional<TileRef>> row;

      for (int x = 0; x < picked.w; x++)
      {
         row.push_back(TileRef{picked.sheet, picked.index + y * columns + x, flips});
      }

      if (flips & Tile::kFlipH)
      {
         std::ranges::reverse(row);
      }

      rows.push_back(std::move(row));
   }

   if (flips & Tile::kFlipV)
   {
      std::ranges::reverse(rows);
   }

   return rows;
}

std::vector<Landing> landing(int w, int h, int slot)
{
   std::vector<Landing> found;

   for (int row = 0; row < h; row++)
   {
      for (int column = 0; column < w; column++)
      {
         int x = slot % kSide + column;
         int y = slot / kSide + row;

         if (x < kSide && y < kSide)
         {
            found.push_back({y * kSide + x, row, column});
         }
      }
   }

   return found;
}

// -- metatiles --------------------------------------------------------------------------------------------------------

std::string add_metatile(json::Object& tileset, const std::string& wanted,
                         const std::vector<std::optional<TileRef>>& tiles)
{
   std::string name = unique_name(names(tileset, kMetatiles), wanted);
   json::Array listed = tiles.empty() ? json::Array::repeat(nullptr, kMetatileTiles) : json::Array();

   for (const std::optional<TileRef>& tile : tiles)
   {
      listed.add(written(tile));
   }

   tileset.array_or_new(kMetatiles).add(json::Object{{"name", name}, {"tiles", std::move(listed)}});
   return name;
}

void place(json::Object& tileset, const std::string& name, int slot, const TileRows& rows)
{
   json::Array& tiles = tiles_of(edit(tileset, kMetatiles, name));
   int w = rows.empty() ? 0 : static_cast<int>(rows.front().size());

   for (const Landing& at : landing(w, static_cast<int>(rows.size()), slot))
   {
      tiles.edit(static_cast<size_t>(at.slot)) =
         written(rows[static_cast<size_t>(at.row)][static_cast<size_t>(at.column)]);
   }
}

void toggle_flip(json::Object& tileset, const std::string& name, int slot, int flip)
{
   json::Array& tiles = tiles_of(edit(tileset, kMetatiles, name));

   if (std::optional<TileRef> ref = parse(tiles[static_cast<size_t>(slot)]))
   {
      ref->flips ^= flip;
      tiles.edit(static_cast<size_t>(slot)) = text_of(*ref);
   }
}

void rename_metatile(json::Object& tileset, const std::string& old_name, const std::string& new_name)
{
   if (new_name.empty() || new_name.find('/') != std::string::npos)
   {
      throw DocumentError("metatile names have no '/'");
   }

   if (contains(names(tileset, kMetatiles), new_name))
   {
      throw DocumentError(message("metatile ", json::repr(new_name), " exists"));
   }

   edit(tileset, kMetatiles, old_name).set("name", new_name);
}

void remove_metatile(json::Object& tileset, const std::string& name)
{
   size_t position = known_position(tileset, kMetatiles, name);
   tileset.edit_array(kMetatiles)->remove_at(position);
}

std::vector<std::string> add_metatiles(json::Object& tileset, const Sheet& sheet)
{
   std::vector<std::string> added;
   int columns = sheet.image.w / Tile::kSize;
   int rows = sheet.image.h / Tile::kSize;

   for (int y = 0; y < rows / kSide; y++)
   {
      for (int x = 0; x < columns / kSide; x++)
      {
         SheetPick picked = {sheet.name, (y * columns + x) * kSide, kSide, kSide};
         std::vector<std::optional<TileRef>> refs;

         for (const auto& row : block(picked, columns, 0))
         {
            refs.insert(refs.end(), row.begin(), row.end());
         }

         if (std::ranges::any_of(refs, [&](const auto& ref) { return sheet.tile(ref->index, sheet.name) != Tile(); }))
         {
            added.push_back(add_metatile(tileset, message(sheet.name, "_", x, "_", y), refs));
         }
      }
   }

   return added;
}

} // namespace jasper::tileset_edits
