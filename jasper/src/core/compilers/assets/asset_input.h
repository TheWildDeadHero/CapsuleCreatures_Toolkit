/// @file
/// Where an asset manifest's compilers find their files, and the checks they share.
#pragma once

#include <cstdint>
#include <filesystem>
#include <map>
#include <optional>
#include <set>
#include <string>
#include <string_view>
#include <vector>

#include "compilers/assets/asset_records.h"
#include "compilers/images.h"
#include "errors.h"
#include "json/value.h"
#include "text.h"

namespace jasper
{

/// The files a compiler read.
using FilesRead = std::set<std::filesystem::path>;

class AssetInput
{
public:
   /// Entries of a palette with 4 bits per pixel; entry 0 is clear.
   static constexpr size_t kPaletteEntries = 16;

   /// Highest color of a pixel with 4 bits.
   static constexpr int kMaxPixel = kPaletteEntries - 1;

   /// @param folder   the manifest's folder; paths are relative to it
   /// @param unsaved  imported pictures no file holds yet, or null; must outlive this
   /// @param files    gets the files read, or null; must outlive this
   explicit AssetInput(std::filesystem::path folder, const PendingImages* unsaved = nullptr,
                       FilesRead* files = nullptr);

   /// The full path of a manifest path, noted as read.
   std::filesystem::path file(const std::string& relative);

   /// A picture in full color that must have a size.
   PixelImage picture(const json::Value& path, int w, int h, const std::string& where);

   /// A picture as its palette indices, read once.
   const IndexedImage& indices(const std::string& relative, const std::string& where);

private:
   std::filesystem::path folder_;
   const PendingImages* unsaved_;
   FilesRead* files_;
   std::map<std::filesystem::path, IndexedImage> sheets_;
};

namespace asset_input
{

/// Whether a value is a relative path with "/" between its parts.
bool is_relative_path(const json::Value& value);

/// The refusal of a path that is not relative.
ManifestError not_relative(const json::Value& path, const std::string& where);

/// Whether every pixel is a color of a 4bpp palette.
bool is_4bpp(const IndexedImage& image);

/// An asset's 16 colors: up to 15 given ones, or a palette the manifest names.
PaletteWords palette(const json::Value& given, const json::Object& named, const std::string& where);

/// The hash of an asset's key, "namespace:Name" ("$item": the current entry of a list).
uint32_t key_of(const json::Value& reference, const std::string& where);

/// Whether a value is a whole number in a range.
bool is_number(const json::Value& value, int64_t lowest, int64_t highest);

/// The numbers of a list, all in a range, or nothing when the value is something else.
std::optional<std::vector<int>> numbers(const json::Value& value, int64_t lowest, int64_t highest);

/// The range of a setting.
struct Range
{
   int64_t lowest;
   int64_t highest;
   int64_t missing;   ///< The number of a setting left out.
};

/// A setting's number, or its default.
/// @param refusal  what to say about another value
int number(const json::Object& from, std::string_view key, const Range& range, const std::string& refusal);

/// The entries of a list. Like the engine's tools it takes an empty text or object for an empty list.
json::Array entries(const json::Value& value, const std::string& refusal);

/// Draws shapes onto a picture of one color.
IndexedImage draw(int w, int h, int fill, const json::Value& shapes, int colors, const std::string& where);

/// What a JSON file holds; throws ManifestError with the reason in the words of the engine's tools.
/// @param refusal  what stands before the reason, which follows in brackets
json::Value read_json(const std::filesystem::path& path, const std::string& refusal);

/// Why a file that read_text_file() or json::parse() refused cannot be read, in the words of the engine's tools.
std::string reason_of(const std::filesystem::path& path, const StudioError& problem);

/// Why a file cannot be read, in the words of the system ("No such file or directory"), or nothing when it can.
std::optional<std::string> problem_of(const std::filesystem::path& path);

/// Runs a step whose refusals get the place in front.
template <typename Step>
auto at(const std::string& where, const Step& step)
{
   try
   {
      return step();
   }
   catch (const ManifestError& e)
   {
      throw ManifestError(message(where, ": ", e.what()));
   }
}

} // namespace asset_input

} // namespace jasper
