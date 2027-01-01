/// @file
/// A direction grid: its rows of poses, its animations by rows, and the four walks playing.
#pragma once

#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "asset_panels/asset_panel.h"
#include "asset_panels/picture_player.h"
#include "assets/sprites/grid_edits.h"
#include "compilers/assets/asset_records.h"

namespace jasper
{

class GridPanel : public AssetPanel
{
public:
   /// @name The keys of its lists
   ///@{
   static constexpr const char* kRows = "rows";
   static constexpr const char* kAnimations = "animations";
   ///@}

   explicit GridPanel(AssetSession& session);

   /// Shows a grid (empty: none), as it is now.
   void show(const std::string& key);

   Node view() override;
   void stop() override;

private:
   const json::Object& grid() const;

   /// The chosen animation, or null when there is none.
   const json::Object* chosen() const;

   /// The row the buttons work on: the chosen one, or the last.
   std::string picked_row() const;

   Node rows_view();
   Node animations_view();
   Node fields(const json::Object& animation);

   /// A row's frames next to each other, the mirrored one too.
   std::shared_ptr<const PixelImage> row_picture(size_t row) const;
   void build_walks();

   void choose(size_t animation);
   void set_mirrored(bool is_on);
   void change(const std::string& label, const std::function<void(GridEdits&)>& work);
   void set(const GridEdits::Fields& fields);

   /// Shows other rows; the durations per row follow.
   void set_rows(const std::vector<std::string>& names);
   void set_durations(const std::string& text, size_t count, int64_t missing);
   void ask_row();
   void ask_row_name();
   void add_animation();

   PicturePlayer walks_;
   std::string key_;    ///< Empty: none.
   std::string row_;    ///< Empty: none.
   size_t animation_ = 0;
   std::shared_ptr<const CompiledSprite> cells_;       ///< The grid's cells as frames, or null.
   std::vector<std::shared_ptr<const PixelImage>> row_pictures_;
   std::shared_ptr<const CompiledAssets> compiled_;    ///< Null when it does not compile.
   std::string error_;
};

} // namespace jasper
