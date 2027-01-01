/// @file
/// The tiles, maps and palettes full screens load: made here, or from palette PNG files.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "asset_panels/asset_panel.h"
#include "asset_panels/screen_forms.h"

namespace jasper
{

class ScreenGraphicsPanel : public AssetPanel
{
public:
   /// @name The keys of its controls
   ///@{
   static constexpr const char* kAssets = "assets";
   static constexpr const char* kPicture = "picture";
   static constexpr const char* kTiles = "tiles";
   static constexpr const char* kProblem = "problem";
   ///@}

   explicit ScreenGraphicsPanel(AssetSession& session);

   Node view() override;
   void documents_changed() override;

private:
   /// The asset the preview is shown with: the first one until another is chosen.
   struct Companion
   {
      std::string key = {};   ///< Empty: none.
      bool is_chosen = false;
   };

   /// The asset shown, or null.
   const json::Object* asset() const;
   std::string kind() const;
   std::vector<std::string> keys_of(const std::string& kind) const;
   void keep(Companion& companion, const std::string& kind) const;

   void show_asset(const std::string& key);
   ScreenFormHost form_host();

   Node asset_list_view();
   Node form();
   Node preview();
   Node companion(const std::string& label, const std::string& kind, const std::string& none, Companion& held);
   Node picture();

   /// The tiles in the order of their numbers, in the painted bank.
   std::optional<Node> tile_strip();
   void clicked(int x, int y);

   void ask_new(const std::string& kind);
   void ask_import();
   void ask_export();
   void ask_rename();

   std::string key_;   ///< Empty: none.
   Companion palette_;
   Companion tiles_;
   int bank_ = 0;
   int first_tile_ = 0;
   int zoom_;
   AssetReport report_;
   TileForm tile_form_;
   MapForm map_form_;
   PaletteForm palette_form_;
};

} // namespace jasper
