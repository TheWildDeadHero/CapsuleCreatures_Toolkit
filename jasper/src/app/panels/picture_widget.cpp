/// @file
/// See picture_widget.h.
#include "panels/picture_widget.h"

#include <algorithm>
#include <cctype>
#include <cmath>

#include <Cursor.h>
#include <String.h>
#include <TextView.h>
#include <Window.h>

#include "maps/image_bitmap.h"

namespace jasper::app
{

namespace
{

constexpr uint32 kCarried = 'jCar';
constexpr const char* kText = "text";

/// Side of a square of the pattern behind see-through pixels, and its two grays.
constexpr int kCheckerSide = 8;
constexpr int kCheckers = 2;
constexpr rgb_color kLightChecker = {110, 110, 116, 255};
constexpr rgb_color kDarkChecker = {84, 84, 90, 255};

/// Colors over the picture.
constexpr Tint kThinLine = {{0, 0, 0}, 70};
constexpr Tint kStrongLine = {{255, 255, 255}, 90};
constexpr Tint kFrame = {{255, 230, 60}, 255};
constexpr Tint kShade = {{255, 60, 60}, 110};

constexpr uint8 kOpaque = 255;

/// Opacity of the picture that follows the mouse.
constexpr uint8 kDraggedAlpha = 180;

bool is_same(const PixelImage* a, const PixelImage* b)
{
   return a == b || (a != nullptr && b != nullptr && a->w == b->w && a->h == b->h && a->rgba == b->rgba);
}

} // namespace

void start_drag(BView& source, const Carried& carried, int zoom)
{
   BMessage message(kCarried);
   message.AddString(kText, carried.text.c_str());

   PixelImage large = PixelImage::blank(carried.image.w * zoom, carried.image.h * zoom);

   for (int y = 0; y < large.h; y++)
   {
      for (int x = 0; x < large.w; x++)
      {
         size_t from = static_cast<size_t>(y / zoom * carried.image.w + x / zoom) * PixelImage::kPixelBytes;
         size_t to = static_cast<size_t>(y * large.w + x) * PixelImage::kPixelBytes;
         std::copy_n(carried.image.rgba.begin() + from, PixelImage::kPixelBytes, large.rgba.begin() + to);
         large.rgba[to + PixelImage::kAlpha] = std::min(large.rgba[to + PixelImage::kAlpha], kDraggedAlpha);
      }
   }

   // The view takes the bitmap over.
   source.DragMessage(&message, to_bitmap(large).release(), B_OP_ALPHA, BPoint(zoom, zoom));
}

std::optional<std::string> dropped_text(const BMessage& message)
{
   if (message.what != kCarried || !message.WasDropped() || message.IsSourceRemote())
   {
      return std::nullopt;
   }

   return std::string(message.GetString(kText, ""));
}

PictureWidget::PictureWidget(const Dispatch& dispatch) :
   BView("picture", B_WILL_DRAW | B_SUPPORTS_LAYOUT | B_NAVIGABLE), Widget(dispatch)
{
   SetViewUIColor(B_PANEL_BACKGROUND_COLOR);
   SetExplicitAlignment(BAlignment(B_ALIGN_LEFT, B_ALIGN_VERTICAL_CENTER));
}

BView* PictureWidget::view()
{
   return this;
}

BSize PictureWidget::size() const
{
   return shown_.image != nullptr ? BSize(shown_.image->w * shown_.zoom, shown_.image->h * shown_.zoom) : BSize(0, 0);
}

BSize PictureWidget::MinSize()
{
   return size();
}

BSize PictureWidget::MaxSize()
{
   return size();
}

BSize PictureWidget::PreferredSize()
{
   return size();
}

void PictureWidget::show_node(const Node& node)
{
   const PictureNode& next = std::get<PictureNode>(node.kind);
   bool is_other = !is_same(shown_.image.get(), next.image.get());
   bool has_other_size = is_other || shown_.zoom != next.zoom;
   bool looks_other = has_other_size || shown_.frames != next.frames || shown_.shaded != next.shaded ||
                      shown_.hint != next.hint || shown_.captions != next.captions;
   BSize before = size();
   shown_ = next;

   if (is_other)
   {
      bitmap_ = shown_.image != nullptr ? to_bitmap(*shown_.image) : nullptr;
   }

   if (has_other_size && size() != before)
   {
      InvalidateLayout();
   }

   if (looks_other)
   {
      Invalidate();
   }

   BCursor cursor(shown_.picks_pixel ? B_CURSOR_ID_CROSS_HAIR : B_CURSOR_ID_SYSTEM_DEFAULT);
   SetViewCursor(&cursor);
}

void PictureWidget::enable(bool is_enabled)
{
   is_enabled_ = is_enabled;
}

// -- drawing ----------------------------------------------------------------------------------------------------------

BRect PictureWidget::frame_of(const CellArea& area) const
{
   int zoom = shown_.zoom;
   return BRect(area.x * zoom, area.y * zoom, (area.x + area.w) * zoom - 1, (area.y + area.h) * zoom - 1);
}

void PictureWidget::draw_checkers(BRect update)
{
   SetHighColor(kDarkChecker);
   FillRect(update);
   SetHighColor(kLightChecker);
   int first_row = static_cast<int>(update.top) / kCheckerSide;
   int first_column = static_cast<int>(update.left) / kCheckerSide;

   for (int row = first_row; row * kCheckerSide <= update.bottom; row++)
   {
      for (int column = first_column; column * kCheckerSide <= update.right; column++)
      {
         if ((row + column) % kCheckers == 0)
         {
            BPoint corner(column * kCheckerSide, row * kCheckerSide);
            FillRect(BRect(corner, corner + BPoint(kCheckerSide - 1, kCheckerSide - 1)));
         }
      }
   }
}

void PictureWidget::draw_lines(int step, const Tint& tint)
{
   if (step <= 0)
   {
      return;
   }

   SetHighColor(to_native(tint));
   BSize whole = size();
   int distance = step * shown_.zoom;

   for (int x = distance; x < whole.width; x += distance)
   {
      StrokeLine(BPoint(x, 0), BPoint(x, whole.height - 1));
   }

   for (int y = distance; y < whole.height; y += distance)
   {
      StrokeLine(BPoint(0, y), BPoint(whole.width - 1, y));
   }
}

void PictureWidget::Draw(BRect update)
{
   if (bitmap_ == nullptr)
   {
      return;
   }

   BRect whole = frame_of({0, 0, shown_.image->w, shown_.image->h});
   BRect dirty = update & whole;
   SetDrawingMode(B_OP_COPY);

   if (shown_.is_checkered)
   {
      draw_checkers(dirty);
   }
   else
   {
      SetHighColor(to_native(view_colors::kBackground));
      FillRect(dirty);
   }

   SetDrawingMode(B_OP_ALPHA);
   SetBlendingMode(B_PIXEL_ALPHA, B_ALPHA_OVERLAY);
   DrawBitmap(bitmap_.get(), bitmap_->Bounds(), whole);
   SetBlendingMode(B_CONSTANT_ALPHA, B_ALPHA_OVERLAY);
   draw_lines(shown_.line_step, kThinLine);
   draw_lines(shown_.strong_line_step, kStrongLine);
   SetHighColor(to_native(kShade));

   for (const CellArea& area : shown_.shaded)
   {
      FillRect(frame_of(area));
   }

   SetHighColor(to_native(kFrame));

   for (const CellArea& area : shown_.frames)
   {
      BRect frame = frame_of(area);
      StrokeRect(frame);
      StrokeRect(frame.InsetByCopy(1, 1));
   }

   font_height height;
   GetFontHeight(&height);

   for (const Caption& caption : shown_.captions)
   {
      SetHighColor(to_native(Tint{caption.color, kOpaque}));
      DrawString(caption.text.c_str(), BPoint(caption.x * shown_.zoom, caption.y * shown_.zoom + height.ascent));
   }

   if (!shown_.hint.empty())
   {
      BString text(shown_.hint.c_str());
      TruncateString(&text, B_TRUNCATE_END, whole.Width());
      SetHighColor(to_native(view_colors::kText));
      DrawString(text.String(), BPoint(middle(0, whole.Width() - StringWidth(text.String())),
                                       middle(whole.Height(), height.ascent)));
   }
}

// -- the mouse --------------------------------------------------------------------------------------------------------

Cell PictureWidget::pixel_at(BPoint where) const
{
   return {static_cast<int>(std::floor(where.x / shown_.zoom)), static_cast<int>(std::floor(where.y / shown_.zoom))};
}

void PictureWidget::send(PictureEvent::Kind kind, Cell at, bool is_secondary, const std::string& key)
{
   if (shown_.on_event && is_enabled_)
   {
      dispatch([on_event = shown_.on_event, event = PictureEvent{kind, at.x, at.y, is_secondary, key}]
      {
         on_event(event);
      });
   }
}

void PictureWidget::MouseDown(BPoint where)
{
   Cell at = pixel_at(where);

   if (!shown_.on_event || at.x >= shown_.image->w || at.y >= shown_.image->h)
   {
      return;
   }

   int32 buttons = Window()->CurrentMessage()->GetInt32("buttons", 0);
   MakeFocus();
   is_pressed_ = true;
   last_ = at;
   SetMouseEventMask(B_POINTER_EVENTS, B_LOCK_WINDOW_FOCUS);
   send(PictureEvent::Kind::Press, at, (buttons & B_SECONDARY_MOUSE_BUTTON) != 0);
}

void PictureWidget::MouseMoved(BPoint where, uint32 transit, const BMessage* dragged)
{
   if (dragged != nullptr)
   {
      return;
   }

   if (is_pressed_ && transit == B_EXITED_VIEW && shown_.carry && is_enabled_)
   {
      if (std::optional<Carried> carried = shown_.carry())
      {
         is_pressed_ = false;
         start_drag(*this, *carried, shown_.zoom);
         return;
      }
   }

   if (!is_pressed_ && transit == B_ENTERED_VIEW && shown_.on_event && !IsFocus() &&
       dynamic_cast<BTextView*>(Window()->CurrentFocus()) == nullptr)
   {
      // Keys work on what is under the mouse.
      MakeFocus();
   }

   if (!is_pressed_ && transit == B_EXITED_VIEW)
   {
      last_.reset();
      send(PictureEvent::Kind::Leave, {});
      return;
   }

   Cell at = pixel_at(where);

   if (at != last_ && (is_pressed_ || transit != B_OUTSIDE_VIEW))
   {
      last_ = at;
      send(is_pressed_ ? PictureEvent::Kind::Drag : PictureEvent::Kind::Hover, at);
   }
}

void PictureWidget::MouseUp(BPoint where)
{
   if (is_pressed_)
   {
      is_pressed_ = false;
      send(PictureEvent::Kind::Release, pixel_at(where));
   }
}

void PictureWidget::KeyDown(const char* bytes, int32 count)
{
   if (count == 1 && std::isalpha(static_cast<unsigned char>(*bytes)) != 0)
   {
      std::string key(1, static_cast<char>(std::tolower(static_cast<unsigned char>(*bytes))));
      send(PictureEvent::Kind::Key, last_.value_or(Cell{}), false, key);
      return;
   }

   BView::KeyDown(bytes, count);
}

void PictureWidget::MessageReceived(BMessage* message)
{
   std::optional<std::string> text = shown_.drop && is_enabled_ ? dropped_text(*message) : std::nullopt;

   if (!text)
   {
      BView::MessageReceived(message);
      return;
   }

   Cell at = pixel_at(ConvertFromScreen(message->DropPoint()));
   dispatch([drop = shown_.drop, text = *text, at] { drop(text, at.x, at.y); });
}

} // namespace jasper::app
