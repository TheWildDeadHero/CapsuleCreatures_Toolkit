/// @file
/// Widgets that hold others: columns and rows, movable panes, scrolling, frames and tabs.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <vector>

#include <Box.h>
#include <GroupView.h>
#include <ScrollView.h>
#include <SplitView.h>

#include "page_tabs.h"
#include "panels/widget.h"

namespace jasper::app
{

/// Holds one widget in a view and exchanges it when the next node does not fit it.
class WidgetSlot
{
public:
   /// Shows a node.
   /// @param add  puts a new widget's view in its place
   void show(const Node& node, const Dispatch& dispatch, const std::function<void(BView*)>& add);

   Widget* widget() const;

private:
   /// Owned by the view it is in.
   Widget* widget_ = nullptr;
};

/// Nodes one below the other, or side by side.
class StackWidget : public BGroupView, public Widget
{
public:
   StackWidget(orientation direction, const Dispatch& dispatch);

   BView* view() override;
   void commit() override;
   float label_width() const override;
   void set_label_width(float width) override;

protected:
   void show_node(const Node& node) override;
   void enable(bool is_enabled) override;

private:
   /// Shows a node at a place, with the widget there or a later one if that fits.
   void show_item(size_t at, const Node& node);
   void remove_from(size_t first, size_t count);

   std::vector<Widget*> widgets_;
};

/// Panes with movable borders.
class SplitWidget : public BSplitView, public Widget
{
public:
   SplitWidget(orientation direction, const Dispatch& dispatch);

   BView* view() override;
   void commit() override;
   void DoLayout() override;

protected:
   void show_node(const Node& node) override;
   void enable(bool is_enabled) override;

private:
   /// The width each pane needs for its content; 0 for the panes that take the rest.
   std::vector<float> needed_widths() const;

   /// Whether a pane needs more than when the panes got their widths, and nobody has moved a border since.
   bool is_outgrown(const std::vector<float>& needs) const;

   /// Gives the panes their widths: what their nodes ask for, or more where the content needs it.
   void place_panes(const std::vector<float>& needs);

   std::vector<WidgetSlot> panes_;
   std::vector<float> wanted_;   ///< The characters each pane asks for (0: it takes the rest).
   std::vector<float> needs_;    ///< What the panes needed when they got their widths.
   std::vector<float> given_;    ///< The weights they got then.
   bool is_placed_ = false;
};

/// The view inside a scroller: as wide as the scroller, and as high as its content needs.
class ScrollBody : public BView
{
public:
   ScrollBody();

   BSize MinSize() override;
   BSize MaxSize() override;
   BSize PreferredSize() override;
   void DoLayout() override;
};

/// A node that scrolls.
class ScrollWidget : public BScrollView, public Widget
{
public:
   explicit ScrollWidget(const Dispatch& dispatch);

   BView* view() override;
   void commit() override;

protected:
   void show_node(const Node& node) override;
   void enable(bool is_enabled) override;

private:
   ScrollWidget(ScrollBody* body, const Dispatch& dispatch);

   ScrollBody* body_;
   WidgetSlot content_;
};

/// A node in a titled frame.
class FrameWidget : public BBox, public Widget
{
public:
   explicit FrameWidget(const Dispatch& dispatch);

   BView* view() override;
   void commit() override;

protected:
   void show_node(const Node& node) override;
   void enable(bool is_enabled) override;

private:
   BGroupView* inside_;
   WidgetSlot content_;
};

/// A node that changes alone while the rest of the page stays.
class LiveWidget : public BGroupView, public Widget
{
public:
   explicit LiveWidget(const Dispatch& dispatch);
   ~LiveWidget() override;

   BView* view() override;
   void commit() override;

protected:
   void show_node(const Node& node) override;
   void enable(bool is_enabled) override;

private:
   void show_content(const Node& content);

   std::shared_ptr<LivePart> part_;
   Node place_ = {ColumnNode{}};   ///< What the content inherits from.
   WidgetSlot content_;
};

/// Tabs. Each keeps what it showed last, so coming back to one finds it as it was left.
class TabsWidget : public PageTabs, public Widget
{
public:
   explicit TabsWidget(const Dispatch& dispatch);

   BView* view() override;
   void commit() override;

   /// Called when the user picks a tab: the page decides what is shown.
   void Select(int32 index) override;

protected:
   void show_node(const Node& node) override;
   void enable(bool is_enabled) override;

private:
   TabsNode shown_;
   std::map<std::string, WidgetSlot> contents_;

   /// Whether the page itself brings a tab to the front.
   bool is_showing_ = false;
};

} // namespace jasper::app
