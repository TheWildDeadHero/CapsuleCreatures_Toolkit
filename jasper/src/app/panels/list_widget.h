/// @file
/// The widget of a list, which may be a tree and may have check boxes.
#pragma once

#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <set>
#include <string>
#include <vector>

#include <Bitmap.h>
#include <OutlineListView.h>
#include <ScrollView.h>
#include <StringItem.h>

#include "panels/widget.h"

namespace jasper::app
{

/// An entry in the list.
class EntryItem : public BStringItem
{
public:
   EntryItem(const ListEntry& entry, uint32 depth, bool is_expanded);

   const std::string& id() const;

   /// Shown while the mouse rests on it (empty: nothing).
   const std::string& tip() const;

   /// The state of its check box, or nothing without one.
   const std::optional<bool>& ticked() const;

   /// Whether a place is in its check box.
   /// @param frame  the item's place
   bool is_box_at(BRect frame, BPoint where) const;

   void DrawItem(BView* owner, BRect frame, bool complete) override;
   void Update(BView* owner, const BFont* font) override;

private:
   BRect box_in(BRect frame) const;

   std::string id_;
   std::string detail_;
   std::string tip_;
   TextStyle style_;
   std::optional<bool> ticked_;
   std::unique_ptr<BBitmap> picture_;   ///< Null: none.
   float text_height_ = 0;
};

/// The list itself: it tells its owner what the user does.
class EntryListView : public BOutlineListView
{
public:
   EntryListView();

   std::function<void()> chosen;                                      ///< Another entry was chosen.
   std::function<void(const EntryItem&)> ticked;                      ///< A check box was clicked.
   std::function<void(const EntryItem&, bool is_expanded)> toggled;   ///< A branch was opened or closed.

   /// An entry was dropped on another: before it, or on it.
   std::function<void(const std::string& id, const std::string& onto, bool is_before)> dropped;

   bool is_draggable = false;   ///< Whether its entries can be moved with the mouse.

   void Draw(BRect update) override;
   bool InitiateDrag(BPoint where, int32 index, bool was_selected) override;
   void MessageReceived(BMessage* message) override;
   void MouseDown(BPoint where) override;
   void MouseMoved(BPoint where, uint32 transit, const BMessage* dragged) override;
   void SelectionChanged() override;

protected:
   bool GetToolTipAt(BPoint where, BToolTip** tip) override;
   void ExpandOrCollapse(BListItem* item, bool expand) override;

private:
   /// Where a dragged entry would go.
   struct Target
   {
      int32 index;
      bool is_before;

      bool operator==(const Target&) const = default;
   };

   std::optional<Target> target_at(BPoint where);
   void show_target(const std::optional<Target>& target);

   std::optional<Target> target_;
};

class ListWidget : public BScrollView, public Widget
{
public:
   explicit ListWidget(const Dispatch& dispatch);
   ~ListWidget() override;

   BView* view() override;
   void AttachedToWindow() override;
   void MessageReceived(BMessage* message) override;

protected:
   void show_node(const Node& node) override;
   void enable(bool is_enabled) override;

private:
   ListWidget(EntryListView* list, const Dispatch& dispatch);

   void fill();
   void add(const ListEntry& entry, uint32 depth);
   void show_selected();

   EntryListView* list_;
   ListNode shown_;
   std::vector<std::unique_ptr<EntryItem>> items_;

   /// Branches the user opened or closed, by id.
   std::map<std::string, bool> expanded_;

   /// True while the page fills the list: what happens then is not the user's doing.
   bool is_filling_ = false;
};

} // namespace jasper::app
