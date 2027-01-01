/// @file
/// The texts and fonts a text box style's preview can show: those of the manifest's tables.
#pragma once

#include <filesystem>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "asset_panels/asset_session.h"
#include "game_text/code_page.h"

namespace jasper
{

class StyleTexts
{
public:
   /// @param session  the open manifest, which must outlive this
   explicit StyleTexts(AssetSession& session);

   /// The tables, with translations.
   const std::vector<asset_tables::TableFile>& tables() const;

   /// A table's name for a choice.
   static std::string name_of(const asset_tables::TableFile& table);

   /// The keys of a table's texts, or none when it cannot be read.
   std::vector<std::string> keys(const std::filesystem::path& path) const;

   /// The text behind a key, or nothing when no table has it.
   /// @param is_first  says which tables are asked first: another language may have the key too
   std::optional<std::string> find(const std::string& key,
                                   const std::function<bool(const asset_tables::TableFile&)>& is_first) const;

   /// The codes of a menu's option: a text, or text:KEY for one of the tables.
   CodePage::Codes option(const std::string& line) const;

   /// A compiled font of the manifest, or null.
   struct Font
   {
      std::shared_ptr<const CompiledFont> font = {};
      std::string problem = {};   ///< Why it does not compile; empty without a font of that key too.
   };

   Font font(const std::string& key) const;

private:
   /// The texts of a table, or null when it cannot be read.
   const json::Object* texts_of(const std::filesystem::path& path) const;

   AssetSession& session_;
   std::vector<asset_tables::TableFile> tables_;
   std::map<std::string, std::filesystem::path> fonts_;
};

} // namespace jasper
