/// @file
/// A text table's texts in each language, side by side, and what each language lacks.
#pragma once

#include <functional>
#include <map>
#include <string>
#include <vector>

#include "asset_panels/asset_session.h"
#include "assets/tables/asset_tables.h"
#include "panels/node.h"

namespace jasper
{

class TableLanguages
{
public:
   /// The key of the table of texts.
   static constexpr const char* kTable = "languages";

   /// What the texts of a table are shown with.
   struct Shown
   {
      const asset_tables::TableFile& file;   ///< The table.
      std::string key;                       ///< The text in front.
      Node language;                         ///< The field of the table's own language.
   };

   /// @param changed  called when another part of the texts is to be shown
   /// @param choose   called with the key of the text the user picks
   TableLanguages(std::function<void()> changed, std::function<void(const std::string&)> choose);

   /// Reads the tables again after a change.
   void read(AssetSession& session, const std::vector<asset_tables::TableFile>& tables,
             const asset_tables::TableFile& shown);

   Node view(AssetSession& session, const Shown& shown);

private:
   TableNode::Cell cell(const std::string& key, const std::string& language) const;
   std::string text_of(const std::filesystem::path& path, const std::string& key) const;
   std::string summary(AssetSession& session) const;

   std::function<void()> changed_;
   std::function<void(const std::string&)> choose_;
   bool only_missing_ = false;
   asset_tables::OpenTables documents_;   ///< Only the shown one while there is no second language.
   asset_tables::KeyMatrix matrix_;
   std::map<std::string, std::map<std::string, std::filesystem::path>> places_;   ///< The matrix by key.
   std::vector<std::string> languages_;
   std::string build_;      ///< The language a build takes; empty: none.
   std::string fallback_;   ///< The language that fills gaps; empty: none.
};

} // namespace jasper
