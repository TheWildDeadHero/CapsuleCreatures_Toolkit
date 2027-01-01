/// @file
/// An open asset manifest with everything its panels share: the text tables and fonts they edit, how the game writes
/// its texts, and what compiling the assets said.
#pragma once

#include <filesystem>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "assets/asset_checks.h"
#include "assets/tables/asset_tables.h"
#include "assets/texts/game_writing.h"
#include "assets/texts/screen_picture.h"
#include "documents/document.h"
#include "documents/workspace.h"

namespace jasper
{

class AssetSession
{
public:
   /// @param workspace  the files the pages share
   /// @param engine     the engine's folder; the texts need its font and its code page
   AssetSession(const std::filesystem::path& manifest, std::shared_ptr<Workspace> workspace,
                std::filesystem::path engine);

   /// Called when a panel changed a document.
   std::function<void()> on_edit;

   Document& manifest() const;
   const std::filesystem::path& engine() const;

   /// The folder the manifest is in.
   std::filesystem::path folder() const;

   /// The open documents, the manifest first.
   std::vector<Document*> documents() const;

   /// The text tables open so far.
   const asset_tables::OpenTables& tables() const;

   /// Opens a text table.
   std::shared_ptr<Document> table(const std::filesystem::path& path);

   /// Opens a proportional font; from then on texts are measured with what the editor has.
   std::shared_ptr<Document> font_file(const std::filesystem::path& path);

   /// Opens a file that belongs to no manifest, such as affine animations.
   std::shared_ptr<Document> other_file(const std::filesystem::path& path, std::string_view schema);

   /// Goes on with a new file's document once it is saved; throws DocumentError when its file is open already.
   void add_saved(const std::shared_ptr<Document>& document);

   /// @name How the game writes its texts; read when it is needed first
   ///@{
   GameWriting& writing();

   /// Why the game's own settings for texts are not used, or nothing.
   const std::optional<std::string>& writing_problem();

   /// The 8 x 8 font the game's screens show.
   const PageFont& page_font();

   /// What the assets must keep to.
   AssetRules rules();

   /// Lets the settings be read again: a file they come from may have changed.
   void forget_writing();
   ///@}

   /// What compiling the assets said.
   AssetChecker& checker();

   /// The report of one asset, or null while there is none.
   const AssetReport* report_of(const std::string& key) const;

private:
   void find_writing();

   std::shared_ptr<Workspace> workspace_;
   std::shared_ptr<Document> manifest_;
   std::filesystem::path engine_;
   asset_tables::OpenTables tables_;
   asset_tables::OpenTables fonts_;
   asset_tables::OpenTables others_;
   std::optional<GameWriting> writing_;
   std::optional<std::string> writing_problem_;
   std::optional<PageFont> page_font_;
   AssetChecker checker_;
};

} // namespace jasper
