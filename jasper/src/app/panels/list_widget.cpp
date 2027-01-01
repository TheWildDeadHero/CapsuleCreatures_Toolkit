/// @file
/// See list_widget.h.
#include "panels/list_widget.h"

#include <algorithm>

#include <ControlLook.h>
#include <Message.h>
#include <Window.h>

#include "maps/image_bitmap.h"

namespace jasper::app
{

namespace
{

constexpr uint32 kActivated = 'jAct';

/// @name An entry that is being dragged
///@{
constexpr uint32 kDraggedEntry = 'jDrE';
constexpr const char* kEntryField = "entry";
constexpr const char* kListField = "list";
///@}

/// The part of a row, from its top, where a dropped entry goes before it.
constexpr float kUpperEdge = 1.0f / 3.0f;

/// The thickness of the line that shows where a dragged entry goes.
constexpr float kMarkSize = 2;

/// Lines and characters a list shows at least.
constexpr float kSmallestHeight = 4;
constexpr float kSmallestWidth = 14;

/// Room around a check box, and between the texts of an entry.
constexpr float kGap = 4;

/// Share of the text's color in the mix that shows an entry's detail.
constexpr uint8 kDetailShare = 110;

/// Whether two pictures look the same.
bool is_same(const std::shared_ptr<const PixelImage>& a, const std::shared_ptr<const PixelImage>& b)
{
   return a == b || (a != nullptr && b != nullptr && a->w == b->w && a->rgba == b->rgba);
}

/// Whether two trees of entries show the same.
bool is_same(const std::vector<ListEntry>& a, const std::vector<ListEntry>& b)
{
   return std::equal(a.begin(), a.end(), b.begin(), b.end(), [](const ListEntry& x, const ListEntry& y)
   {
      return x.id == y.id && x.text == y.text && x.detail == y.detail && x.tip == y.tip && x.style == y.style &&
             x.ticked == y.ticked && x.starts_open == y.starts_open && is_same(x.picture, y.picture) &&
             is_same(x.entries, y.entries);
   });
}

} // namespace

// -- entries ----------------------------------------------------------------------------------------------------------

EntryItem::EntryItem(const ListEntry& entry, uint32 depth, bool is_expanded) :
   BStringItem(entry.text.c_str(), depth, is_expanded), id_(entry.id), detail_(entry.detail), tip_(entry.tip),
   style_(entry.style), ticked_(entry.ticked),
   picture_(entry.picture != nullptr ? to_bitmap(*entry.picture) : nullptr)
{
}

void EntryItem::Update(BView* owner, const BFont* font)
{
   BStringItem::Update(owner, font);
   text_height_ = Height();

   if (picture_ != nullptr)
   {
      SetHeight(std::max(text_height_, picture_->Bounds().Height() + kGap));
   }
}

const std::string& EntryItem::id() const
{
   return id_;
}

const std::string& EntryItem::tip() const
{
   return tip_;
}

const std::optional<bool>& EntryItem::ticked() const
{
   return ticked_;
}

BRect EntryItem::box_in(BRect frame) const
{
   float side = text_height_ - kGap;
   float top = middle(frame.top, frame.bottom - side);
   return BRect(frame.left + kGap, top, frame.left + kGap + side, top + side);
}

bool EntryItem::is_box_at(BRect frame, BPoint where) const
{
   return ticked_ && where.x <= box_in(frame).right + kGap;
}

void EntryItem::DrawItem(BView* owner, BRect frame, bool)
{
   rgb_color back = ui_color(IsSelected() ? B_LIST_SELECTED_BACKGROUND_COLOR : B_LIST_BACKGROUND_COLOR);
   rgb_color front = ui_color(IsSelected() ? B_LIST_SELECTED_ITEM_TEXT_COLOR : B_LIST_ITEM_TEXT_COLOR);
   owner->SetHighColor(back);
   owner->FillRect(frame);
   owner->SetLowColor(back);
   float x = frame.left + be_control_look->DefaultLabelSpacing();

   if (ticked_)
   {
      BRect box = box_in(frame);
      uint32 flags = *ticked_ ? BControlLook::B_ACTIVATED : 0;
      be_control_look->DrawCheckBox(owner, box, frame, ui_color(B_CONTROL_BACKGROUND_COLOR), flags);
      x = box.right + kGap;
      owner->SetLowColor(back);
   }

   if (picture_ != nullptr)
   {
      owner->SetDrawingMode(B_OP_ALPHA);
      owner->DrawBitmapAsync(picture_.get(), BPoint(x, middle(frame.top, frame.bottom - picture_->Bounds().Height())));
      owner->SetDrawingMode(B_OP_COPY);
      x += picture_->Bounds().Width() + kGap + kGap;
   }

   // The text stands in the middle of a row that a picture makes higher.
   float baseline = middle(frame.top, frame.bottom - text_height_) + BaselineOffset();
   rgb_color muted = mix_color(back, front, kDetailShare);
   owner->SetHighColor(style_ == TextStyle::Error     ? ui_color(B_FAILURE_COLOR)
                       : style_ == TextStyle::Warning ? kWarningColor
                       : style_ == TextStyle::Muted   ? muted
                                                      : front);
   owner->SetFont(style_ == TextStyle::Heading ? be_bold_font : be_plain_font);
   owner->DrawString(Text(), BPoint(x, baseline));
   x += owner->StringWidth(Text()) + kGap + kGap;
   owner->SetFont(be_plain_font);

   if (!detail_.empty())
   {
      owner->SetHighColor(muted);
      owner->DrawString(detail_.c_str(), BPoint(x, baseline));
   }
}

// -- the list ---------------------------------------------------------------------------------------------------------

EntryListView::EntryListView() : BOutlineListView("list", B_SINGLE_SELECTION_LIST)
{
}

void EntryListView::MouseDown(BPoint where)
{
   int32 index = IndexOf(where);
   auto* item = dynamic_cast<EntryItem*>(ItemAt(index));

   if (item != nullptr && item->ticked() && ticked && item->is_box_at(ItemFrame(index), where))
   {
      ticked(*item);
      return;
   }

   BOutlineListView::MouseDown(where);
}

std::optional<EntryListView::Target> EntryListView::target_at(BPoint where)
{
   int32 index = IndexOf(where);

   if (index < 0)
   {
      return std::nullopt;
   }

   BRect frame = ItemFrame(index);
   return Target{index, where.y < frame.top + frame.Height() * kUpperEdge};
}

void EntryListView::show_target(const std::optional<Target>& target)
{
   if (target != target_)
   {
      target_ = target;
      Invalidate();
   }
}

void EntryListView::Draw(BRect update)
{
   BOutlineListView::Draw(update);

   if (target_ && target_->index < CountItems())
   {
      // A line before the entry, or a frame around it.
      BRect frame = ItemFrame(target_->index);
      frame.bottom = target_->is_before ? frame.top + kMarkSize : frame.bottom;
      SetHighColor(ui_color(B_KEYBOARD_NAVIGATION_COLOR));

      if (target_->is_before)
      {
         FillRect(frame);
      }
      else
      {
         StrokeRect(frame);
      }
   }
}

bool EntryListView::InitiateDrag(BPoint, int32 index, bool)
{
   auto* item = dynamic_cast<EntryItem*>(ItemAt(index));

   if (item == nullptr || !is_draggable)
   {
      return false;
   }

   BMessage dragged(kDraggedEntry);
   dragged.AddString(kEntryField, item->id().c_str());
   dragged.AddPointer(kListField, this);
   DragMessage(&dragged, ItemFrame(index), this);
   return true;
}

void EntryListView::MouseMoved(BPoint where, uint32 transit, const BMessage* dragged)
{
   bool is_here = dragged != nullptr && dragged->what == kDraggedEntry && is_draggable &&
                  (transit == B_ENTERED_VIEW || transit == B_INSIDE_VIEW);
   show_target(is_here ? target_at(where) : std::nullopt);
   BOutlineListView::MouseMoved(where, transit, dragged);
}

void EntryListView::MessageReceived(BMessage* message)
{
   // Only this list's own entries can be dropped here.
   if (message->what != kDraggedEntry || !message->WasDropped() || message->IsSourceRemote())
   {
      BOutlineListView::MessageReceived(message);
      return;
   }

   BView* source = nullptr;
   std::optional<Target> target = target_at(ConvertFromScreen(message->DropPoint()));
   show_target(std::nullopt);

   if (message->FindPointer(kListField, reinterpret_cast<void**>(&source)) == B_OK && source == this && target &&
       dropped)
   {
      dropped(message->GetString(kEntryField, ""), dynamic_cast<EntryItem*>(ItemAt(target->index))->id(),
              target->is_before);
   }
}

void EntryListView::SelectionChanged()
{
   BOutlineListView::SelectionChanged();

   if (chosen)
   {
      chosen();
   }
}

bool EntryListView::GetToolTipAt(BPoint where, BToolTip** tip)
{
   auto* item = dynamic_cast<EntryItem*>(ItemAt(IndexOf(where)));

   if (item == nullptr || item->tip().empty())
   {
      return BOutlineListView::GetToolTipAt(where, tip);
   }

   SetToolTip(item->tip().c_str());
   *tip = ToolTip();
   return true;
}

void EntryListView::ExpandOrCollapse(BListItem* item, bool expand)
{
   BOutlineListView::ExpandOrCollapse(item, expand);
   auto* entry = dynamic_cast<EntryItem*>(item);

   if (entry != nullptr && toggled)
   {
      toggled(*entry, expand);
   }
}

// -- the widget -------------------------------------------------------------------------------------------------------

ListWidget::ListWidget(const Dispatch& run) : ListWidget(new EntryListView(), run)
{
}

ListWidget::ListWidget(EntryListView* list, const Dispatch& run) :
   BScrollView("list scroller", list, 0, false, true), Widget(run), list_(list)
{
   list_->SetExplicitMinSize(BSize(character_width(kSmallestWidth), line_height(kSmallestHeight)));
   list_->SetInvocationMessage(new BMessage(kActivated));

   list_->chosen = [this]
   {
      auto* item = dynamic_cast<EntryItem*>(list_->ItemAt(list_->CurrentSelection()));

      if (!is_filling_ && item != nullptr && item->id() != shown_.selected)
      {
         shown_.selected = item->id();
         dispatch([select = shown_.select, id = item->id()] { select(id); });
      }
   };
   list_->ticked = [this](const EntryItem& item)
   {
      if (shown_.tick)
      {
         dispatch([tick = shown_.tick, id = item.id(), value = !*item.ticked()] { tick(id, value); });
      }
   };
   list_->dropped = [this](const std::string& id, const std::string& onto, bool is_before)
   {
      if (shown_.drop && id != onto)
      {
         dispatch([drop = shown_.drop, id, onto, is_before] { drop(id, onto, is_before); });
      }
   };
   list_->toggled = [this](const EntryItem& item, bool is_expanded)
   {
      if (!is_filling_)
      {
         expanded_[item.id()] = is_expanded;
      }
   };
}

ListWidget::~ListWidget()
{
   // The items are the widget's: the list must not look at them any more.
   is_filling_ = true;
   list_->MakeEmpty();
}

BView* ListWidget::view()
{
   return this;
}

void ListWidget::AttachedToWindow()
{
   BScrollView::AttachedToWindow();
   list_->SetTarget(this);
}

void ListWidget::MessageReceived(BMessage* message)
{
   if (message->what == kActivated)
   {
      auto* item = dynamic_cast<EntryItem*>(list_->ItemAt(list_->CurrentSelection()));

      if (item != nullptr && shown_.activate)
      {
         dispatch([activate = shown_.activate, id = item->id()] { activate(id); });
      }

      return;
   }

   BScrollView::MessageReceived(message);
}

void ListWidget::add(const ListEntry& entry, uint32 depth)
{
   auto chosen = expanded_.find(entry.id);
   bool is_expanded = chosen != expanded_.end() ? chosen->second : entry.starts_open;
   items_.push_back(std::make_unique<EntryItem>(entry, depth, is_expanded));
   list_->AddItem(items_.back().get());

   for (const ListEntry& inside : entry.entries)
   {
      add(inside, depth + 1);
   }
}

void ListWidget::fill()
{
   BPoint at = list_->Bounds().LeftTop();
   list_->MakeEmpty();
   items_.clear();

   for (const ListEntry& entry : shown_.entries)
   {
      add(entry, 0);
   }

   list_->ScrollTo(at);
}

void ListWidget::show_selected()
{
   for (const std::unique_ptr<EntryItem>& item : items_)
   {
      if (item->id() == shown_.selected)
      {
         int32 index = list_->IndexOf(item.get());

         if (index >= 0 && !item->IsSelected())
         {
            list_->Select(index);
            list_->ScrollToSelection();
         }

         return;
      }
   }

   list_->DeselectAll();
}

void ListWidget::show_node(const Node& node)
{
   const ListNode& next = std::get<ListNode>(node.kind);
   bool is_other = !is_same(next.entries, shown_.entries);
   shown_ = next;
   list_->is_draggable = static_cast<bool>(shown_.drop);
   is_filling_ = true;

   if (is_other)
   {
      fill();
   }

   show_selected();
   is_filling_ = false;
}

void ListWidget::enable(bool)
{
   // A list stays readable; the page ignores what is chosen in a disabled one.
}

} // namespace jasper::app
