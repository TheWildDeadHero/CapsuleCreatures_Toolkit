/// @file
/// See document_images.h.
#include "documents/document_images.h"

#include <cctype>
#include <filesystem>

#include "compilers/png_file.h"
#include "errors.h"
#include "text.h"
#include "worlds/map_format.h"

namespace jasper::document_images
{

namespace
{

constexpr std::string_view kAssetsSchema = "capsule.assets/1";
constexpr const char* kFallbackName = "frame";

using Sources = std::vector<const json::Object*>;

Sources objects_in(const json::Object& data, std::string_view key)
{
   const json::Array* array = data.array(key);
   return array != nullptr ? array->objects() : Sources();
}

void append(Sources& to, const Sources& added)
{
   to.insert(to.end(), added.begin(), added.end());
}

/// The parts of an asset manifest that may name an image: frames, grids that are one sheet, doors, grids of frames.
Sources asset_sources(const json::Object& data)
{
   Sources frames;
   Sources sheets;
   Sources doors;
   Sources grids;

   for (const json::Object* asset : objects_in(data, "assets"))
   {
      if (asset->get("kind").is("door"))
      {
         if (const json::Object* sheet = asset->child("sheet"))
         {
            doors.push_back(sheet);
         }
      }

      if (!asset->get("kind").is("sprite"))
      {
         continue;
      }

      append(frames, objects_in(*asset, "frames"));

      if (const json::Object* grid = asset->child("grid"))
      {
         sheets.push_back(grid);
      }

      if (const json::Array* rows = asset->array("grid"))
      {
         for (const json::Value& row : *rows)
         {
            if (row.array() != nullptr)
            {
               append(grids, row.array()->objects());
            }
         }
      }
   }

   append(frames, sheets);
   append(frames, doors);
   append(frames, grids);
   return frames;
}

/// A file name of small letters, digits, '-' and '_', without '_' at its ends. Letters outside ASCII stay as they are.
std::string safe_name(const std::string& stem)
{
   constexpr unsigned char kFirstBeyondAscii = 0x80;
   std::string kept;

   for (char c : stem)
   {
      auto byte = static_cast<unsigned char>(c);
      bool fits = byte >= kFirstBeyondAscii || std::isalnum(byte) != 0 || c == '-' || c == '_';
      kept += fits ? byte < kFirstBeyondAscii ? static_cast<char>(std::tolower(byte)) : c : '_';
   }

   size_t first = kept.find_first_not_of('_');
   size_t last = kept.find_last_not_of('_');
   return first == std::string::npos ? kFallbackName : kept.substr(first, last - first + 1);
}

} // namespace

std::vector<std::string> paths(const Document& document)
{
   const json::Object& data = document.data();
   Sources sources;

   if (data.get("schema").is(kAssetsSchema))
   {
      sources = asset_sources(data);
   }
   else if (data.get("schema").is(kTilesetSchema))
   {
      sources = objects_in(data, "sheets");
   }

   std::vector<std::string> found;

   for (const json::Object* source : sources)
   {
      if (const std::string* path = source->text("image"))
      {
         found.push_back(*path);
      }
   }

   return distinct(found);
}

std::optional<PixelImage> read(const Document& document, const std::string& relative)
{
   auto pending = document.pending_images().find(relative);

   if (pending != document.pending_images().end())
   {
      return pending->second;
   }

   try
   {
      return png::read(document.path().parent_path() / relative);
   }
   catch (const StudioError&)
   {
      return std::nullopt;
   }
}

std::string unique_path(const Document& document, const std::string& folder, const std::string& stem)
{
   std::string start = message(folder, "/", safe_name(stem));
   std::vector<std::string> used = paths(document);
   std::string name = start + ".png";
   std::error_code unreadable;

   for (int number = 1; document.pending_images().contains(name) || contains(used, name) ||
                        std::filesystem::exists(document.path().parent_path() / name, unreadable); number++)
   {
      name = message(start, "_", number, ".png");
   }

   return name;
}

} // namespace jasper::document_images
