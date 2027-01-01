/// @file
/// See layout_widgets.h.
#include "panels/layout_widgets.h"

#include <algorithm>
#include <numeric>

#include <GroupLayout.h>
#include <Looper.h>
#include <ScrollBar.h>
#include <SpaceLayoutItem.h>

#include "tasks.h"

namespace jasper::app
{

namespace
{

/// Share of the free room a node that fills gets, beside those that do not and the empty end of a stack.
constexpr float kFillShare = 1000;
constexpr float kNoShare = 0;

/// Characters a pane that fills counts for when the panes get their first widths.
constexpr float kFillCharacters = 90;

/// Lines a pane of a vertical split counts for.
constexpr float kFillLines = 30;

/// The widest a pane gets by itself for what is in it, in characters, and the part of the room that is always left for
/// the panes that take the rest.
constexpr float kWidestGrown = 52;
constexpr float kLeastRest = 0.55f;
constexpr float kFewestShares = 4;

/// Smallest pane, in characters and lines.
constexpr float kSmallestWidth = 16;
constexpr float kSmallestHeight = 4;

/// Lines a scroller shows at least, and moves by one step of its bar.
constexpr float kSmallestScroller = 4;
constexpr float kWidestKept = 30;   ///< In characters.
constexpr float kScrollStep = 3;

/// Gives a view the fixed size its node asks for. What the node leaves open stays as the widget set it.
void apply_size(BView* view, const Node& node)
{
   BSize least = view->ExplicitMinSize();
   BSize most = view->ExplicitMaxSize();

   if (node.width > 0)
   {
      least.width = character_width(node.width);
      most.width = node.fills ? B_SIZE_UNLIMITED : least.width;
   }

   if (node.height > 0)
   {
      least.height = line_height(node.height);
      most.height = node.fills ? B_SIZE_UNLIMITED : least.height;
   }

   if (node.width > 0 || node.height > 0)
   {
      view->SetExplicitMinSize(least);
      view->SetExplicitMaxSize(most);
   }
}

} // namespace

// -- slots ------------------------------------------------------------------------------------------------------------

void WidgetSlot::show(const Node& node, const Dispatch& dispatch, const std::function<void(BView*)>& add)
{
   if (widget_ != nullptr && widget_->fits(node))
   {
      widget_->show(node);
      return;
   }

   if (widget_ != nullptr)
   {
      BView* old = widget_->view();
      old->RemoveSelf();
      delete old;
   }

   widget_ = make_widget(node, dispatch);
   add(widget_->view());
}

Widget* WidgetSlot::widget() const
{
   return widget_;
}

// -- columns and rows -------------------------------------------------------------------------------------------------

StackWidget::StackWidget(orientation direction, const Dispatch& dispatch) :
   BGroupView(direction, B_USE_SMALL_SPACING), Widget(dispatch)
{
}

BView* StackWidget::view()
{
   return this;
}

void StackWidget::commit()
{
   for (Widget* widget : widgets_)
   {
      widget->commit();
   }
}

float StackWidget::label_width() const
{
   // Of a row only the first field starts at the column's edge.
   bool has_label = GroupLayout()->Orientation() == B_HORIZONTAL && !widgets_.empty();
   return has_label ? widgets_.front()->label_width() : 0;
}

void StackWidget::set_label_width(float width)
{
   if (label_width() > 0)
   {
      widgets_.front()->set_label_width(width);
   }
}

void StackWidget::remove_from(size_t first, size_t count)
{
   for (size_t i = 0; i < count; i++)
   {
      BView* old = widgets_[first + i]->view();
      old->RemoveSelf();
      delete old;
   }

   auto begin = widgets_.begin() + static_cast<ptrdiff_t>(first);
   widgets_.erase(begin, begin + static_cast<ptrdiff_t>(count));
}

void StackWidget::show_item(size_t at, const Node& node)
{
   // Widgets in between belong to nodes that are gone.
   for (size_t i = at; i < widgets_.size(); i++)
   {
      if (widgets_[i]->fits(node))
      {
         remove_from(at, i - at);
         widgets_[at]->show(node);
         return;
      }
   }

   Widget* made = make_widget(node, dispatcher());
   widgets_.insert(widgets_.begin() + static_cast<ptrdiff_t>(at), made);
   GroupLayout()->AddView(static_cast<int32>(at), made->view());
}

void StackWidget::show_node(const Node& node)
{
   bool is_column = GroupLayout()->Orientation() == B_VERTICAL;
   const std::vector<Node>& items = is_column ? std::get<ColumnNode>(node.kind).items
                                              : std::get<RowNode>(node.kind).items;
   BGroupLayout* layout = GroupLayout();

   // Haiku would let a stack grow only as far as its narrowest item does.
   SetExplicitMaxSize(BSize(B_SIZE_UNLIMITED, is_column || node.fills ? B_SIZE_UNLIMITED : B_SIZE_UNSET));

   // The empty end is put back below, at its new place.
   while (layout->CountItems() > static_cast<int32>(widgets_.size()))
   {
      delete layout->RemoveItem(layout->CountItems() - 1);
   }

   bool is_filled = false;
   float labels = 0;

   for (size_t i = 0; i < items.size(); i++)
   {
      Node item = inherited(items[i], node);
      show_item(i, item);
      apply_size(widgets_[i]->view(), item);
      layout->SetItemWeight(static_cast<int32>(i), item.fills ? kFillShare : kNoShare);
      is_filled = is_filled || item.fills;
      labels = std::max(labels, widgets_[i]->label_width());
   }

   remove_from(items.size(), widgets_.size() - items.size());

   if (is_column)
   {
      for (Widget* widget : widgets_)
      {
         widget->set_label_width(labels);
      }
   }

   if (!is_filled)
   {
      layout->AddItem(BSpaceLayoutItem::CreateGlue(), kFillShare);
   }
}

void StackWidget::enable(bool)
{
   // The items got it with their nodes.
}

// -- panes ------------------------------------------------------------------------------------------------------------

SplitWidget::SplitWidget(orientation direction, const Dispatch& dispatch) :
   BSplitView(direction, B_USE_SMALL_SPACING), Widget(dispatch)
{
}

BView* SplitWidget::view()
{
   return this;
}

void SplitWidget::commit()
{
   for (WidgetSlot& pane : panes_)
   {
      pane.widget()->commit();
   }
}

void SplitWidget::show_node(const Node& node)
{
   const std::vector<Node>& nodes = std::get<SplitNode>(node.kind).panes;
   bool is_horizontal = Orientation() == B_HORIZONTAL;

   // A pane's place is kept by a view of its own, so another widget in it does not move the borders.
   while (panes_.size() < nodes.size())
   {
      const Node& pane = nodes[panes_.size()];
      float size = is_horizontal ? pane.width : pane.height;
      auto* place = new BGroupView(B_VERTICAL, 0);
      place->SetExplicitMinSize(is_horizontal ? BSize(character_width(kSmallestWidth), B_SIZE_UNSET)
                                              : BSize(B_SIZE_UNSET, line_height(kSmallestHeight)));

      // A pane with little in it does not keep the others small.
      place->SetExplicitMaxSize(BSize(B_SIZE_UNLIMITED, B_SIZE_UNLIMITED));
      AddChild(place, size > 0 ? size : is_horizontal ? kFillCharacters : kFillLines);
      SetCollapsible(CountChildren() - 1, false);
      panes_.emplace_back();
      wanted_.push_back(size);
      is_placed_ = false;
   }

   for (size_t i = 0; i < nodes.size(); i++)
   {
      BView* place = ChildAt(static_cast<int32>(i));
      Node pane = inherited(nodes[i], node);

      // The size belongs to the place; the widget in it fills the place, and says how much its content needs.
      (is_horizontal ? pane.width : pane.height) = 0;
      panes_[i].show(pane, dispatcher(), [&](BView* added) { place->AddChild(added); });
   }
}

void SplitWidget::DoLayout()
{
   if (Orientation() == B_HORIZONTAL && Bounds().Width() > 0)
   {
      if (std::vector<float> needs = needed_widths(); !is_placed_ || is_outgrown(needs))
      {
         is_placed_ = true;
         place_panes(needs);
      }
   }

   BSplitView::DoLayout();
}

std::vector<float> SplitWidget::needed_widths() const
{
   std::vector<float> needs;

   for (size_t i = 0; i < panes_.size(); i++)
   {
      float needed = std::min(panes_[i].widget()->view()->MinSize().width, character_width(kWidestGrown));
      needs.push_back(wanted_[i] > 0 ? needed : 0);
   }

   return needs;
}

bool SplitWidget::is_outgrown(const std::vector<float>& needs) const
{
   bool has_grown = false;

   for (size_t i = 0; i < needs.size(); i++)
   {
      if (ItemWeight(static_cast<int32>(i)) != given_[i])
      {
         return false;
      }

      has_grown = has_grown || needs[i] > needs_[i];
   }

   return has_grown;
}

void SplitWidget::place_panes(const std::vector<float>& needs)
{
   // What each pane gets when there is room. Borders take room too.
   std::vector<float> widths;
   float shown = Bounds().Width() - static_cast<float>(panes_.size()) * line_height(1);
   auto takers = static_cast<float>(std::ranges::count(wanted_, 0));

   for (size_t i = 0; i < panes_.size(); i++)
   {
      widths.push_back(wanted_[i] > 0 ? std::max(character_width(wanted_[i]), needs[i]) : 0);
   }

   // Where the others leave too little for the panes that take the rest, they shrink to what they need.
   float taken = std::accumulate(widths.begin(), widths.end(), 0.0f);
   float needed = std::accumulate(needs.begin(), needs.end(), 0.0f);
   float room = takers > 0 ? shown * (1 - kLeastRest) : shown;
   float kept = taken > room && taken > needed ? std::clamp((room - needed) / (taken - needed), 0.0f, 1.0f) : 1;

   for (size_t i = 0; i < widths.size(); i++)
   {
      widths[i] = needs[i] + (widths[i] - needs[i]) * kept;
   }

   taken = std::accumulate(widths.begin(), widths.end(), 0.0f);
   float rest = std::max(shown - taken, shown / kFewestShares);

   needs_ = needs;
   given_.clear();

   for (size_t i = 0; i < widths.size(); i++)
   {
      given_.push_back(widths[i] > 0 ? widths[i] : rest / takers);
      SetItemWeight(static_cast<int32>(i), given_.back(), false);
   }
}

void SplitWidget::enable(bool)
{
   // The panes got it with their nodes.
}

// -- scrolling --------------------------------------------------------------------------------------------------------

ScrollBody::ScrollBody() : BView("scroll body", B_WILL_DRAW | B_FRAME_EVENTS | B_SUPPORTS_LAYOUT)
{
   SetViewUIColor(B_PANEL_BACKGROUND_COLOR);
}

BSize ScrollBody::MinSize()
{
   // Its neighbors leave it the room for its content while that is not much; wider content is scrolled.
   BView* content = ChildAt(0);
   float needed = content != nullptr ? content->MinSize().width : 0;
   return BSize(std::min(needed, character_width(kWidestKept)), line_height(kSmallestScroller));
}

BSize ScrollBody::MaxSize()
{
   return BSize(B_SIZE_UNLIMITED, B_SIZE_UNLIMITED);
}

BSize ScrollBody::PreferredSize()
{
   BView* content = ChildAt(0);
   return content != nullptr ? content->PreferredSize() : MinSize();
}

/// Fits a scroll bar to its content.
static void fit_bar(BScrollBar* bar, float whole, float shown)
{
   if (bar != nullptr)
   {
      bar->SetRange(0, whole - shown);
      bar->SetProportion(shown / std::max(whole, 1.0f));
      bar->SetSteps(line_height(kScrollStep), shown);
   }
}

/// Shows a scroll bar only while there is something to scroll.
static void show_bar(BScrollBar* bar, bool is_needed)
{
   if (bar != nullptr && bar->IsHidden(bar) == is_needed)
   {
      is_needed ? bar->Show() : bar->Hide();
   }
}

void ScrollBody::DoLayout()
{
   if (BView* content = ChildAt(0))
   {
      BSize shown = Bounds().Size();
      BSize least = content->MinSize();
      BSize whole(std::max(least.width, shown.width), std::max(least.height, shown.height));

      content->MoveTo(B_ORIGIN);
      content->ResizeTo(whole);
      show_bar(ScrollBar(B_HORIZONTAL), whole.width > shown.width);
      fit_bar(ScrollBar(B_HORIZONTAL), whole.width, shown.width);
      fit_bar(ScrollBar(B_VERTICAL), whole.height, shown.height);
   }
}

ScrollWidget::ScrollWidget(const Dispatch& dispatch) : ScrollWidget(new ScrollBody(), dispatch)
{
}

ScrollWidget::ScrollWidget(ScrollBody* body, const Dispatch& dispatch) :
   BScrollView("scroller", body, 0, true, true, B_NO_BORDER), Widget(dispatch), body_(body)
{
}

BView* ScrollWidget::view()
{
   return this;
}

void ScrollWidget::commit()
{
   content_.widget()->commit();
}

void ScrollWidget::show_node(const Node& node)
{
   const Node& content = *std::get<ScrollNode>(node.kind).content;
   content_.show(inherited(content, node), dispatcher(), [this](BView* added) { body_->AddChild(added); });
}

void ScrollWidget::enable(bool)
{
   // The content got it with its node.
}

// -- frames -----------------------------------------------------------------------------------------------------------

FrameWidget::FrameWidget(const Dispatch& dispatch) :
   BBox("frame"), Widget(dispatch), inside_(new BGroupView(B_VERTICAL, 0))
{
   inside_->GroupLayout()->SetInsets(B_USE_SMALL_SPACING);
   AddChild(inside_);
}

BView* FrameWidget::view()
{
   return this;
}

void FrameWidget::commit()
{
   content_.widget()->commit();
}

void FrameWidget::show_node(const Node& node)
{
   const GroupNode& group = std::get<GroupNode>(node.kind);

   if (Label() == nullptr || group.title != Label())
   {
      SetLabel(group.title.c_str());
   }

   content_.show(inherited(*group.content, node), dispatcher(), [this](BView* added) { inside_->AddChild(added); });
}

void FrameWidget::enable(bool)
{
   // The content got it with its node.
}

// -- live parts -------------------------------------------------------------------------------------------------------

LiveWidget::LiveWidget(const Dispatch& dispatch) : BGroupView(B_VERTICAL, 0), Widget(dispatch)
{
}

LiveWidget::~LiveWidget()
{
   if (part_ != nullptr)
   {
      part_->show = nullptr;
   }
}

BView* LiveWidget::view()
{
   return this;
}

void LiveWidget::commit()
{
   content_.widget()->commit();
}

void LiveWidget::show_content(const Node& content)
{
   content_.show(inherited(content, place_), dispatcher(), [this](BView* added) { AddChild(added); });
}

void LiveWidget::show_node(const Node& node)
{
   const LiveNode& live = std::get<LiveNode>(node.kind);

   if (part_ != live.part)
   {
      if (part_ != nullptr)
      {
         part_->show = nullptr;
      }

      part_ = live.part;
      part_->show = [this, part = std::weak_ptr(part_)](const Node& content)
      {
         // The page may run in another window's thread. By the time the task runs, this control may be gone.
         if (Looper() != nullptr && Looper()->Thread() != find_thread(nullptr))
         {
            send_task(BMessenger(nullptr, Looper()), [part, content](const BMessage&)
            {
               if (std::shared_ptr<LivePart> shown = part.lock(); shown != nullptr && shown->show)
               {
                  shown->show(content);
               }
            });
            return;
         }

         show_content(content);
      };
   }

   place_ = node;
   place_.kind = ColumnNode{};
   show_content(*live.content);
}

void LiveWidget::enable(bool)
{
   // The content got it with its node.
}

// -- tabs -------------------------------------------------------------------------------------------------------------

TabsWidget::TabsWidget(const Dispatch& dispatch) : PageTabs("tabs", B_WIDTH_FROM_LABEL), Widget(dispatch)
{
   SetBorder(B_NO_BORDER);
   SetExplicitMaxSize(BSize(B_SIZE_UNLIMITED, B_SIZE_UNLIMITED));
}

BView* TabsWidget::view()
{
   return this;
}

void TabsWidget::commit()
{
   if (Widget* widget = contents_[shown_.selected].widget())
   {
      widget->commit();
   }
}

void TabsWidget::Select(int32 index)
{
   if (is_showing_)
   {
      PageTabs::Select(index);
      return;
   }

   if (index >= 0 && index < static_cast<int32>(shown_.tabs.size()) && index != Selection())
   {
      // What was typed in this tab is entered before the other one comes.
      commit();
      dispatch([select = shown_.select, id = shown_.tabs[static_cast<size_t>(index)].id] { select(id); });
   }
}

void TabsWidget::show_node(const Node& node)
{
   const TabsNode& tabs = std::get<TabsNode>(node.kind);
   is_showing_ = true;

   if (std::ranges::equal(tabs.tabs, shown_.tabs, {}, &TabsNode::Tab::id, &TabsNode::Tab::id))
   {
      // Another title keeps the content, with the control the user is in.
      for (size_t i = 0; i < tabs.tabs.size(); i++)
      {
         if (tabs.tabs[i].title != shown_.tabs[i].title)
         {
            TabAt(static_cast<int32>(i))->SetLabel(tabs.tabs[i].title.c_str());
            Invalidate();
         }
      }
   }
   else
   {
      while (CountTabs() > 0)
      {
         delete RemoveTab(CountTabs() - 1);
      }

      contents_.clear();

      for (const TabsNode::Tab& tab : tabs.tabs)
      {
         auto* page = new BGroupView(tab.title.c_str(), B_VERTICAL, 0);
         page->GroupLayout()->SetInsets(0, B_USE_SMALL_SPACING, 0, 0);

         // A page that needs little room would else keep every page of the row small.
         page->SetExplicitMaxSize(BSize(B_SIZE_UNLIMITED, B_SIZE_UNLIMITED));
         AddTab(page);
      }
   }

   shown_ = tabs;
   auto chosen = std::ranges::find(tabs.tabs, tabs.selected, &TabsNode::Tab::id);

   if (chosen != tabs.tabs.end())
   {
      auto index = static_cast<int32>(chosen - tabs.tabs.begin());

      // The tab comes to the front first: a hidden one has no size yet, and panes made in it would share out nothing.
      if (Selection() != index)
      {
         PageTabs::Select(index);
      }

      contents_[tabs.selected].show(inherited(*tabs.content, node), dispatcher(), [this, index](BView* added)
      {
         ViewForTab(index)->AddChild(added);
      });
   }

   is_showing_ = false;
}

void TabsWidget::enable(bool)
{
   // The content got it with its node.
}

} // namespace jasper::app
