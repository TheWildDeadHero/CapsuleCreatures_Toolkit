/// @file
/// The tileset editor: tilesets and sheets on the left, the shown sheet in the middle, metatiles on the right.
/// Metatiles are graphics only; what a cell does is painted on the map's attribute layer.
#pragma once

#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "drawing/tileset_pictures.h"
#include "tilesets/tileset_edits.h"
#include "world_panels/world_panel.h"

namespace jasper
{

class FixedPlacePanel;
class TileAnimationPanel;

class TilesetPanel : public WorldPanel
{
public:
   /// @name Keys of the panel's controls
   ///@{
   static constexpr const char* kTilesets = "tilesets";
   static constexpr const char* kSheets = "sheets";
   static constexpr const char* kSheet = "sheet";
   static constexpr const char* kMetatiles = "metatiles";
   static constexpr const char* kMaker = "maker";
   static constexpr const char* kPlace = "place";
   static constexpr const char* kAnimations = "animations";
   ///@}

   explicit TilesetPanel(World& world);
   ~TilesetPanel() override;

   Node view() override;
   std::vector<Panel*> inner_panels() override;
   void leave() override;

   /// @name For the panels inside this one
   ///@{

   /// The tileset's document, or null.
   Document* document() const;

   /// The tileset's manifest, or null.
   const json::Object* tileset() const;

   /// The names of its sheets.
   std::vector<std::string> sheet_names() const;

   /// The chosen metatile's name (empty: none), and what the manifest says of it, or null.
   const std::string& metatile_name() const;
   const json::Object* metatile() const;

   /// The pictures of the compiled tileset, or null when it does not compile.
   const TilesetPictures* pictures() const;

   /// Runs a change of the tileset as one undo step.
   /// @return whether it went through
   bool change_tileset(const std::string& label, const std::function<void(Document&)>& work);

   void import_indexed_sheet();
   ///@}

protected:
   Document* undo_target() const override;

private:
   /// A stroke on the metatile maker: the slots it went over.
   struct Stroke
   {
      bool stamps;
      std::vector<int> slots;
   };

   /// A block put onto a slot.
   using Placed = std::pair<int, tileset_edits::TileRows>;

   std::vector<std::string> names_in(std::string_view list) const;
   bool is_fixed() const;

   /// Compiles the tileset again if it has changed, and drops choices that are gone.
   void update();
   void compile();

   /// @name Changing
   ///@{
   void choose_tileset(const std::string& name);
   void new_tileset();
   void import_sheet();
   void add_from_blocks();
   void set_transparent(const std::optional<std::string>& color);
   void choose_transparent(const std::string* now);
   std::string add_metatile(json::Object& data) const;
   void rename_metatile();
   void delete_metatile();
   ///@}

   /// @name The sheet
   ///@{
   void use_sheet(const PictureEvent& event);

   /// Picks the tiles from where the drag began to a pixel, at most two each way.
   void pick_to(int x, int y);
   void pick_color(int x, int y);

   /// What a drag of the picked tiles carries: the tileset and the pick.
   std::optional<Carried> carried();
   std::optional<SheetPick> dropped(const std::string& text) const;
   std::optional<tileset_edits::TileRows> rows_of(const SheetPick& picked, int flips) const;
   ///@}

   /// @name The metatile maker
   ///@{
   void use_maker(const PictureEvent& event);
   void hover(std::optional<int> slot);
   void finish(const Stroke& stroke);

   /// Puts tiles into the chosen metatile, or into a new one when none is chosen.
   bool put(const std::string& label, const std::vector<Placed>& blocks);
   void put_entries(json::Object& data, const std::string& name, const Placed& block) const;
   bool drop(const std::string& text, int x, int y);

   /// Tiles dropped on the list make a new metatile.
   bool drop_on_list(const std::string& text);
   void flip(int slot, int flip);
   ///@}

   /// @name What it shows
   ///@{
   Node lists_view();
   Node sheet_view();
   Node flip_check(const std::string& label, int flip, const std::string& direction);
   Node bank_row();
   Node formats_view();
   Node metatiles_view();
   Node maker_view(const std::shared_ptr<const PixelImage>& shown);
   std::string picked_text() const;
   ///@}

   std::string tileset_name_;
   std::string sheet_name_;
   std::string metatile_name_;

   /// The palette bank a fixed tileset's sheet is shown in; tiles picked from it take it too.
   int bank_ = 0;

   std::optional<SheetPick> picked_;
   std::optional<Cell> anchor_;
   int flips_ = 0;
   bool picks_color_ = false;
   std::optional<Stroke> stroke_;
   std::optional<int> hovered_;
   std::string formats_ = kPlace;
   std::unique_ptr<FixedPlacePanel> place_;
   std::unique_ptr<TileAnimationPanel> animations_;

   /// The tileset compiled, and what that was made from.
   std::unique_ptr<TilesetPictures> pictures_;
   std::optional<std::string> error_;
   std::vector<std::shared_ptr<const PixelImage>> gallery_;
   std::shared_ptr<const PixelImage> sheet_image_;
   std::string made_from_;
};

} // namespace jasper
