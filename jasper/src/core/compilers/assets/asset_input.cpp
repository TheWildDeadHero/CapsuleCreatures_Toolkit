/// @file
/// See asset_input.h.
#include "compilers/assets/asset_input.h"

#include <algorithm>
#include <cerrno>
#include <cstring>
#include <fstream>

#include "compilers/manifests.h"
#include "compilers/png_file.h"
#include "compilers/quantizer.h"
#include "compilers/shape_canvas.h"
#include "files.h"
#include "json/json_text.h"
#include "sequences/sequence_format.h"

namespace jasper
{

namespace
{

/// The system's number of what keeps a file from being read, or 0.
int problem_number(const std::filesystem::path& path)
{
   std::error_code problem;

   if (std::filesystem::is_directory(path, problem))
   {
      return EISDIR;
   }

   errno = 0;
   std::ifstream file(path, std::ios::binary);
   return file ? 0 : errno != 0 ? errno : EIO;
}

} // namespace

AssetInput::AssetInput(std::filesystem::path folder, const PendingImages* unsaved, FilesRead* files)
   : folder_(std::move(folder)), unsaved_(unsaved), files_(files)
{
}

std::filesystem::path AssetInput::file(const std::string& relative)
{
   std::filesystem::path full = full_path(folder_ / relative);

   if (files_ != nullptr)
   {
      files_->insert(full);
   }

   return full;
}

PixelImage AssetInput::picture(const json::Value& path, int w, int h, const std::string& where)
{
   if (path.text() == nullptr || path.text()->empty())
   {
      throw ManifestError(where + ": image must be a file path");
   }

   if (!asset_input::is_relative_path(path))
   {
      throw asset_input::not_relative(path, where);
   }

   const std::string& relative = *path.text();
   bool is_unsaved = unsaved_ != nullptr && unsaved_->contains(relative);
   PixelImage image = is_unsaved ? unsaved_->at(relative)
                                 : asset_input::at(where, [&] { return png::read(file(relative)); });

   if (image.w != w || image.h != h)
   {
      throw ManifestError(message(where, ": ", relative, " is ", image.w, "x", image.h, ", the sprite is ", w, "x", h));
   }

   return image;
}

const IndexedImage& AssetInput::indices(const std::string& relative, const std::string& where)
{
   std::filesystem::path full = file(relative);
   auto found = sheets_.find(full);

   if (found == sheets_.end())
   {
      IndexedImage sheet = asset_input::at(where, [&] { return png::read_indices(full); });
      found = sheets_.emplace(full, std::move(sheet)).first;
   }

   return found->second;
}

namespace asset_input
{

bool is_relative_path(const json::Value& value)
{
   const std::string* path = value.text();
   return path != nullptr && !path->empty() && !manifests::is_absolute(*path) && path->find('\\') == std::string::npos;
}

ManifestError not_relative(const json::Value& path, const std::string& where)
{
   return ManifestError(message(where, ": image paths are relative, with '/' separators: ", json::repr(path)));
}

bool is_4bpp(const IndexedImage& image)
{
   return std::all_of(image.indices.begin(), image.indices.end(),
                      [](uint8_t color) { return color <= AssetInput::kMaxPixel; });
}

PaletteWords palette(const json::Value& given, const json::Object& named, const std::string& where)
{
   const json::Value* chosen = given.text() != nullptr ? named.find(*given.text()) : &given;

   if (chosen == nullptr)
   {
      throw ManifestError(message(where, ": unknown palette ", json::repr(given)));
   }

   const json::Array* listed = chosen->array();

   if (listed == nullptr || listed->empty() || listed->size() > kPaletteColors)
   {
      throw ManifestError(where + ": palette needs 1-15 colors (entries 1-15)");
   }

   PaletteWords colors(AssetInput::kPaletteEntries);

   for (size_t i = 0; i < listed->size(); i++)
   {
      colors[i + 1] = Color5::parse((*listed)[i], where).bgr555();
   }

   return colors;
}

uint32_t key_of(const json::Value& reference, const std::string& where)
{
   return sequence_values::asset(reference, where);
}

bool is_number(const json::Value& value, int64_t lowest, int64_t highest)
{
   const int64_t* number = value.integer();
   return number != nullptr && *number >= lowest && *number <= highest;
}

std::optional<std::vector<int>> numbers(const json::Value& value, int64_t lowest, int64_t highest)
{
   if (value.array() == nullptr)
   {
      return std::nullopt;
   }

   std::vector<int> found;

   for (const json::Value& entry : *value.array())
   {
      if (!is_number(entry, lowest, highest))
      {
         return std::nullopt;
      }

      found.push_back(static_cast<int>(*entry.integer()));
   }

   return found;
}

int number(const json::Object& from, std::string_view key, const Range& range, const std::string& refusal)
{
   json::Value value = from.get(key, range.missing);

   if (!is_number(value, range.lowest, range.highest))
   {
      throw ManifestError(refusal);
   }

   return static_cast<int>(*value.integer());
}

json::Array entries(const json::Value& value, const std::string& refusal)
{
   if (value.array() != nullptr)
   {
      return *value.array();
   }

   if (value.is("") || (value.object() != nullptr && value.object()->empty()))
   {
      return {};
   }

   throw ManifestError(refusal);
}

IndexedImage draw(int w, int h, int fill, const json::Value& shapes, int colors, const std::string& where)
{
   ShapeCanvas canvas(w, h, static_cast<uint8_t>(fill));
   json::Array listed = entries(shapes, where + ": shapes must be a list");

   for (size_t i = 0; i < listed.size(); i++)
   {
      canvas.draw(listed[i], colors, message(where, " shape ", i));
   }

   return canvas.image();
}

std::optional<std::string> problem_of(const std::filesystem::path& path)
{
   int number = problem_number(path);
   return number != 0 ? std::optional<std::string>(std::strerror(number)) : std::nullopt;
}

json::Value read_json(const std::filesystem::path& path, const std::string& refusal)
{
   try
   {
      return json::parse(read_text_file(path));
   }
   catch (const StudioError& e)
   {
      throw ManifestError(message(refusal, " (", reason_of(path, e), ")"));
   }
}

std::string reason_of(const std::filesystem::path& path, const StudioError& problem)
{
   int number = dynamic_cast<const FileError*>(&problem) != nullptr ? problem_number(path) : 0;
   return number == 0 ? problem.what()
                      : message("[Errno ", number, "] ", std::strerror(number), ": ", json::repr(path.string()));
}

} // namespace asset_input

} // namespace jasper
