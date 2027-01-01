/// @file
/// What an asset manifest reads besides its own assets: included manifests, text tables, fonts and languages. Changes
/// belong inside the manifest's edit().
#pragma once

#include <filesystem>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "compilers/assets/asset_expansion.h"
#include "documents/document.h"
#include "json/value.h"

namespace jasper::asset_tables
{

/// @name Keys of the manifest
///@{
inline constexpr const char* kIncludes = "includes";                 ///< The included manifests.
inline constexpr const char* kTables = "text_tables";                ///< The text tables.
inline constexpr const char* kLanguage = "language";                 ///< The build's language.
inline constexpr const char* kFallback = "fallback_language";        ///< The language that fills gaps.
///@}

/// A text table an asset manifest reads.
struct TableFile
{
   std::filesystem::path path;
   std::string label;              ///< Its path from the manifest's folder.
   std::string language;           ///< Its language (empty: every language).
   std::filesystem::path owner;    ///< The manifest that lists it.
   bool is_listed = true;          ///< False: a translation found beside a listed one.
};

/// A proportional font a manifest names.
struct FontFile
{
   std::string label;   ///< The font asset's key, or "table font NAME".
   std::filesystem::path path;
};

/// Text tables that are open, by file; they count as they are in the editor.
using OpenTables = std::map<std::filesystem::path, std::shared_ptr<Document>>;

/// Which table has each text: per key, in the tables' order, the tables' files by language.
using KeyMatrix = std::vector<std::pair<std::string, std::map<std::string, std::filesystem::path>>>;

/// @name The lists of included manifests and of tables
///@{
std::vector<std::string> entries(const Document& manifest, const std::string& key);

/// Adds a file; it must be of the right kind, and the whole must still expand.
/// @return the path as the list has it
std::string add_entry(Document& manifest, const std::string& key, const std::string& path);
void remove_entry(Document& manifest, const std::string& key, const std::string& path);
void move_entry(Document& manifest, const std::string& key, const std::string& path, int step);
///@}

/// The manifest with what it includes, and the texts of all tables; throws DocumentError.
asset_expansion::Expanded expanded(const Document& manifest);

/// The tables of a manifest and of the manifests it includes.
std::vector<TableFile> tables(const Document& manifest);

/// The same with their translations: tables of the same file name in another language's folder.
std::vector<TableFile> table_set(const Document& manifest);

KeyMatrix key_matrix(const OpenTables& tables, const std::vector<std::filesystem::path>& order);

/// The texts each language lacks, by language.
std::map<std::string, std::vector<std::string>> missing_translations(const KeyMatrix& matrix,
                                                                     const OpenTables& tables);

/// The texts a build takes from the fallback language.
std::vector<std::string> fallback_keys(const KeyMatrix& matrix, const std::string& language,
                                       const std::string& fallback);

/// @name Languages; an empty text stands for none
///@{
/// The language of a table.
std::string language_of(const json::Object& table);

/// A language setting of the manifest.
std::string language_setting(const Document& manifest, const std::string& key);

/// The languages the tables have.
std::vector<std::string> languages(const Document& manifest, const OpenTables& open = {});

/// Why a build cannot take the manifest's language, or nothing.
std::optional<std::string> language_problem(const Document& manifest, const OpenTables& open = {});

/// The language a build takes, or none when it is open.
std::string build_language(const Document& manifest, const OpenTables& open = {});

/// Sets or removes a language setting; one no table has is refused.
void set_language(Document& manifest, const std::string& key, const std::string& value, const OpenTables& open = {});
///@}

/// The proportional fonts: those of font assets, then those only tables name.
std::vector<FontFile> fonts(const Document& manifest);

} // namespace jasper::asset_tables
