/// @file
/// Sprites and their animations: import of images, steps with times, playback.
#pragma once

#include <cstdint>
#include <functional>
#include <memory>
#include <set>
#include <string>
#include <utility>
#include <vector>

#include "asset_panels/asset_panel.h"
#include "asset_panels/grid_panel.h"
#include "asset_panels/picture_player.h"
#include "asset_panels/sprite_import_form.h"
#include "assets/sprites/sprite_edits.h"
#include "assets/sprites/sprite_steps.h"
#include "compilers/assets/asset_records.h"

namespace jasper
{

class SpritePanel : public AssetPanel
{
public:
   /// @name The keys of its controls
   ///@{
   static constexpr const char* kSprites = "sprites";
   static constexpr const char* kSteps = "steps";
   static constexpr const char* kPalette = "palette";
   ///@}

   explicit SpritePanel(AssetSession& session);

   /// Shows a sprite (empty: none).
   void choose(const std::string& key, size_t animation = 0);

   /// Chooses the steps the buttons work on, and shows the first of them.
   void choose_steps(const sprite_edits::Places& places);

   Node view() override;
   void documents_changed() override;
   void stop() override;

private:
   using Picture = std::shared_ptr<const PixelImage>;
   using NamedImages = std::vector<std::pair<std::string, PixelImage>>;

   /// The chosen sprite, or null.
   const json::Object* sprite() const;
   std::vector<SpriteStep> steps() const;
   sprite_edits::Places chosen_steps() const;

   /// Makes the pictures and the playback again after a change.
   void read_sprite();
   void read_pictures(const json::Object& sprite);
   void show_chosen();

   /// A step's picture, mirrored as it is.
   static std::optional<PixelImage> picture_of(const std::vector<Picture>& pictures, const SpriteStep& step);

   Node sprite_list(const std::vector<std::string>& keys);
   Node frames_view();
   Node settings(const json::Object& sprite);
   Node step_table(const json::Object& sprite);
   Node step_list(const json::Object* sprite, const std::vector<SpriteStep>& steps);
   Node step_buttons(size_t count);
   Node step_fields(const std::vector<SpriteStep>& steps);
   PixelImage palette_strip() const;

   /// Changes the chosen steps and chooses the ones the edit names.
   void change_steps(const std::string& label,
                     const std::function<sprite_edits::Places(const sprite_edits::Places&)>& change);
   void add_animation();
   void remove_animation();

   void ask_new_sprite();
   void ask_new_grid();
   void ask_rename();
   void remove();

   /// @name Import
   ///@{
   /// Asks for images and reads them, in the order of their names.
   void ask_images(const std::string& title, bool is_several, std::function<void(NamedImages)> then);

   /// Asks how images go into a sprite.
   void ask_options(const NamedImages& images, const SpriteImportForm::Asked& asked,
                    std::function<void(const SpriteImportForm&)> then);
   void new_from_images();
   void import_images();
   void replace_image();
   void import_sheet();

   sprite_edits::Places add(const std::string& key, const NamedImages& images, const SpriteImportForm& form,
                            SpriteSize size, size_t animation, std::optional<size_t> at);
   ///@}

   PicturePlayer player_;
   GridPanel grid_;
   std::string key_;                    ///< Empty: none.
   size_t animation_ = 0;
   std::set<size_t> chosen_;
   std::vector<Picture> pictures_;      ///< By frame; null for one that cannot be read.
   std::vector<Picture> thumbnails_;
   std::shared_ptr<const CompiledAssets> compiled_;   ///< Null while the compiled pixels do not match the frames.
   int duration_ = sprite_steps::kDefaultDuration;
};

} // namespace jasper
