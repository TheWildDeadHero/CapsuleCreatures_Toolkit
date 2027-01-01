/// @file
/// The Doors and draw order tab: door bindings by metatile, and the rule by which objects cover each other.
#pragma once

#include <array>
#include <string>
#include <vector>

#include "compilers/colors.h"
#include "compilers/images.h"
#include "compilers/world_bindings.h"
#include "numbers.h"
#include "world_edits/door_edits.h"
#include "world_edits/draw_order_edits.h"
#include "world_panels/world_panel.h"

namespace jasper
{

class WorldDoorsPanel : public WorldPanel
{
public:
   using WorldPanel::WorldPanel;

   /// @name Keys of its table and its picture
   ///@{
   static constexpr const char* kBindings = "bindings";
   static constexpr const char* kPreview = "preview";
   ///@}

   Node view() override;

private:
   /// The level both sprites of the preview start on.
   static constexpr int kStartElevation = 3;

   /// A sprite of the preview: the row it stands on and its level.
   struct Actor
   {
      std::string name;
      std::string color_name;
      Rgb color;
      int row;
      int elevation = kStartElevation;
   };

   /// @name Door bindings
   ///@{
   Node bindings_view();
   void fill(size_t field, const std::string& text);
   void add();
   void apply();
   void remove();
   ///@}

   /// @name Draw order
   ///@{
   Node rule_view();
   void set(const std::string& field, int64_t value);
   Node preview_view();
   Node result_view() const;

   /// The screen with both sprites, the back one first.
   PixelImage draw(const std::vector<draw_order_edits::Sprite>& ordered) const;
   ///@}

   /// The two sprites it starts with, the left one in front.
   static PairOf<Actor> new_actors();

   int selected_ = -1;

   /// The form's tileset, metatile and door.
   std::vector<std::string> form_ = {DoorRule::kAnyTileset, "", ""};

   PairOf<Actor> actors_ = new_actors();
};

} // namespace jasper
