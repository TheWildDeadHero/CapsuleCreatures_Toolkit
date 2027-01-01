/// @file
/// Joins the manifests an asset manifest includes, and reads its text tables.
#pragma once

#include <filesystem>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "compilers/assets/asset_input.h"
#include "json/value.h"

namespace jasper
{

/// What the texts of one text table share.
struct TextTable
{
   std::string file;                                      ///< Its file name.
   std::optional<std::string> language;                   ///< Nothing: for every language.
   std::optional<json::Object> box;                       ///< {"font", "width", "lines"}.
   std::map<std::string, std::filesystem::path> fonts;    ///< Font files by name.
};

/// A text of a text table.
struct TableText
{
   std::string key;
   std::string text;
   bool is_wrapped;                          ///< Whether the compiler breaks its lines.
   std::optional<std::string> font;          ///< The name of its font.
   std::shared_ptr<const TextTable> table;
};

namespace asset_expansion
{

/// The schema of a text table.
inline constexpr const char* kTableSchema = "capsule.texts/1";

/// A table text that keeps its line breaks.
inline constexpr const char* kWrapOriginal = "original";

/// A table text whose lines the compiler breaks.
inline constexpr const char* kWrapAuto = "auto";

struct Expanded
{
   json::Object manifest;           ///< With the palettes and assets of the manifests it includes.
   std::vector<TableText> texts;    ///< Of all their tables.
};

/// Joins a manifest with those it includes.
/// @param files  gets the files read, or null
Expanded expand(const json::Object& manifest, const std::filesystem::path& folder, FilesRead* files = nullptr);

/// The texts a build takes: those of its language, of every language, and what only the fallback language has.
/// @param manifest  its "language" and "fallback_language" count
/// @param language  the build's language, or empty for the manifest's
std::vector<TableText> select(const std::vector<TableText>& texts, const json::Object& manifest,
                              const std::string& language);

/// Reads a text table.
std::vector<TableText> load_table(const std::filesystem::path& path, FilesRead* files = nullptr);

/// The texts of a text table's content.
std::vector<TableText> table_texts(const json::Value& content, const std::filesystem::path& path);

} // namespace asset_expansion

} // namespace jasper
