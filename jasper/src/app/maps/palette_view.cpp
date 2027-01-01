/// @file
/// See palette_view.h.
#include "maps/palette_view.h"

#include <algorithm>
#include <unordered_set>

#include <ScrollBar.h>
#include <Window.h>

#include "drawing/map_scene.h"
#include "maps/image_bitmap.h"

namespace jasper::app
{

namespace
{

/// Pictures a step of the scroll bar moves, and pictures shown at least.
constexpr float kSmallStep = PaletteLayout::kPicture;
constexpr float kSmallestWidth = PaletteLayout::kPicture * 4;
constexpr float kSmallestHeight = PaletteLayout::kPicture * 3;

} // namespace

PaletteView::PaletteView() : BView("palette", B_WILL_DRAW | B_FRAME_EVENTS), layout_({}, 0)
{
   SetViewColor(to_native(view_colors::kBackground));
   SetExplicitMinSize(BSize(kSmallestWidth, kSmallestHeight));
}

void PaletteView::show(MapSession* session)
{
   if (session != session_)
   {
      atlas_.reset();
      anchor_.reset();
   }

   session_ = session;

   if (session_ != nullptr && (atlas_ == nullptr || atlas_version_ != session_->atlas_version()))
   {
      atlas_ = to_bitmap(session_->atlas().image());
      atlas_version_ = session_->atlas_version();
   }

   arrange();
}

void PaletteView::arrange()
{
   layout_ = PaletteLayout(session_ != nullptr ? session_->palette() : std::vector<PaletteSection>(),
                           Bounds().Width() + 1);

   if (BScrollBar* bar = ScrollBar(B_VERTICAL))
   {
      float shown = Bounds().Height() + 1;
      float whole = static_cast<float>(layout_.height());
      bar->SetRange(0, std::max(0.0f, whole - shown));
      bar->SetProportion(std::min(1.0f, shown / whole));
      bar->SetSteps(kSmallStep, std::max(kSmallStep, shown - kSmallStep));
   }

   Invalidate();
}

void PaletteView::FrameResized(float, float)
{
   arrange();
}

void PaletteView::MouseDown(BPoint where)
{
   anchor_ = layout_.position_at(where.x, where.y);

   if (anchor_ && session_ != nullptr)
   {
      session_->select_stamp(layout_.stamp_between(*anchor_, *anchor_));
      SetMouseEventMask(B_POINTER_EVENTS, B_LOCK_WINDOW_FOCUS);
   }
}

void PaletteView::MouseMoved(BPoint where, uint32 transit, const BMessage*)
{
   if (transit == B_OUTSIDE_VIEW && !anchor_)
   {
      return;
   }

   std::optional<PalettePosition> position =
      transit != B_EXITED_VIEW ? layout_.position_at(where.x, where.y) : std::nullopt;

   if (hovered)
   {
      hovered(position ? layout_.name_at(*position) : std::nullopt);
   }

   if (!anchor_ || !position || session_ == nullptr)
   {
      return;
   }

   if (std::optional<Stamp> stamp = layout_.stamp_between(*anchor_, *position))
   {
      session_->select_stamp(std::move(stamp));
   }
}

void PaletteView::MouseUp(BPoint)
{
   anchor_.reset();
}

void PaletteView::Draw(BRect update)
{
   if (session_ == nullptr || atlas_ == nullptr)
   {
      return;
   }

   std::vector<std::string> names = session_->stamp() ? session_->stamp()->names() : std::vector<std::string>();
   std::unordered_set<std::string> picked(names.begin(), names.end());

   for (const PalettePicture& picture : layout_.pictures())
   {
      BRect target(picture.x, picture.y, picture.x + PaletteLayout::kPicture - 1,
                   picture.y + PaletteLayout::kPicture - 1);

      if (!target.Intersects(update))
      {
         continue;
      }

      Cell corner = session_->atlas().corner_of(*picture.name);
      BRect source(corner.x, corner.y, corner.x + map_picture::kMetatile - 1, corner.y + map_picture::kMetatile - 1);

      SetDrawingMode(B_OP_COPY);
      SetHighColor(make_color(0, 0, 0));
      FillRect(target);
      SetDrawingMode(B_OP_ALPHA);
      SetBlendingMode(B_PIXEL_ALPHA, B_ALPHA_OVERLAY);
      DrawBitmapAsync(atlas_.get(), source, target);

      if (picked.contains(*picture.name))
      {
         SetBlendingMode(B_CONSTANT_ALPHA, B_ALPHA_OVERLAY);
         SetHighColor(to_native(view_colors::kPicked));
         FillRect(target);
         SetHighColor(to_native(view_colors::kHover));
         StrokeRect(target);
         StrokeRect(target.InsetByCopy(1, 1));
      }
   }

   // The bitmap must outlive the drawing asked for above.
   Sync();
}

} // namespace jasper::app
