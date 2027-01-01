/// @file
/// The Code page tab: which 8-bit code each character of the game's language has.
#pragma once

#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "pages/engine_folder.h"
#include "project/code_page_edits.h"
#include "project/game_texts.h"
#include "project_panels/own_file_panel.h"

namespace jasper
{

class CodePagePanel : public OwnFilePanel
{
public:
   /// @name Keys of its controls
   ///@{
   static constexpr const char* kGrid = "grid";
   static constexpr const char* kCharacter = "character";
   static constexpr const char* kMissing = "missing";
   static constexpr const char* kAliases = "aliases";
   ///@}

   CodePagePanel(Document& project, Workspace& workspace, const EngineFinder& engine);

   Node view() override;
   void appear() override;

protected:
   std::optional<std::filesystem::path> named_file() const override;

private:
   /// The page with its changes; the engine's when the game has none or a damaged one.
   const CodePage& page() const;

   /// Reads the page again when it changed, with what depends on it: the font and the missing characters.
   void read_page();

   Node code_pane();
   Node list_pane();

   /// The page as a picture: a cell for each code, 16 in a row.
   Node grid();
   std::string code_text(int code) const;
   bool is_control() const;

   void set_character(const std::string& character);
   void unset_character();

   /// Asks what a text counts as.
   void ask_alias(const std::string& text);
   void create();

   EngineFinder engine_;
   std::filesystem::path engine_path_;
   std::vector<game_texts::Use> uses_;

   // What read_page() made.
   int revision_ = -1;
   std::optional<CodePage> page_;
   std::map<int, FontSheet::Cell> cells_;
   std::string font_problem_;
   std::string page_problem_;
   game_texts::Missing missing_;
   std::shared_ptr<const PixelImage> picture_;

   int code_ = 0;
   std::string selected_missing_;
   std::string selected_alias_;
};

} // namespace jasper
