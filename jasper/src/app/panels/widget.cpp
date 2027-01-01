/// @file
/// See widget.h.
#include "panels/widget.h"

#include <cmath>
#include <type_traits>

#include <Font.h>

#include "panels/code_widget.h"
#include "panels/control_widgets.h"
#include "panels/gallery_widget.h"
#include "panels/layout_widgets.h"
#include "panels/list_widget.h"
#include "panels/map_editor_widget.h"
#include "panels/picture_widget.h"
#include "panels/table_widget.h"

namespace jasper::app
{

float character_width(float characters)
{
   return be_plain_font->StringWidth("n") * characters;
}

float line_height(float lines)
{
   font_height height;
   be_plain_font->GetHeight(&height);
   return (height.ascent + height.descent + height.leading) * lines;
}

float middle(float a, float b)
{
   constexpr float kHalf = 0.5f;
   return std::round((a + b) * kHalf);
}

Widget::Widget(Dispatch dispatch) : dispatch_(std::move(dispatch))
{
}

bool Widget::fits(const Node& node) const
{
   return node.kind.index() == kind_ && node.key == key_;
}

void Widget::show(const Node& node)
{
   key_ = node.key;
   kind_ = node.kind.index();
   show_node(node);
   enable(node.is_enabled);

   if (is_new_ || node.tip != tip_)
   {
      tip_ = node.tip;
      view()->SetToolTip(tip_.empty() ? nullptr : tip_.c_str());
   }

   is_new_ = false;
}

void Widget::commit()
{
}

float Widget::label_width() const
{
   return 0;
}

void Widget::set_label_width(float)
{
}

void Widget::dispatch(std::function<void()> work) const
{
   dispatch_(std::move(work));
}

const Dispatch& Widget::dispatcher() const
{
   return dispatch_;
}

Widget* make_widget(const Node& node, const Dispatch& dispatch)
{
   Widget* made = std::visit([&](const auto& kind) -> Widget*
   {
      using Kind = std::decay_t<decltype(kind)>;

      if constexpr (std::is_same_v<Kind, ColumnNode>)
      {
         return new StackWidget(B_VERTICAL, dispatch);
      }
      else if constexpr (std::is_same_v<Kind, RowNode>)
      {
         return new StackWidget(B_HORIZONTAL, dispatch);
      }
      else if constexpr (std::is_same_v<Kind, SplitNode>)
      {
         return new SplitWidget(kind.is_horizontal ? B_HORIZONTAL : B_VERTICAL, dispatch);
      }
      else if constexpr (std::is_same_v<Kind, ScrollNode>)
      {
         return new ScrollWidget(dispatch);
      }
      else if constexpr (std::is_same_v<Kind, LiveNode>)
      {
         return new LiveWidget(dispatch);
      }
      else if constexpr (std::is_same_v<Kind, GroupNode>)
      {
         return new FrameWidget(dispatch);
      }
      else if constexpr (std::is_same_v<Kind, TabsNode>)
      {
         return new TabsWidget(dispatch);
      }
      else if constexpr (std::is_same_v<Kind, LabelNode>)
      {
         return new LabelWidget(dispatch);
      }
      else if constexpr (std::is_same_v<Kind, ButtonNode>)
      {
         return new ButtonWidget(dispatch);
      }
      else if constexpr (std::is_same_v<Kind, MenuButtonNode>)
      {
         return new MenuButtonWidget(dispatch);
      }
      else if constexpr (std::is_same_v<Kind, TextFieldNode>)
      {
         return new TextFieldWidget(dispatch);
      }
      else if constexpr (std::is_same_v<Kind, NumberFieldNode>)
      {
         return new NumberFieldWidget(dispatch);
      }
      else if constexpr (std::is_same_v<Kind, SliderNode>)
      {
         return new SliderWidget(dispatch);
      }
      else if constexpr (std::is_same_v<Kind, ChoiceNode>)
      {
         return new ChoiceWidget(dispatch);
      }
      else if constexpr (std::is_same_v<Kind, CheckNode>)
      {
         return new CheckWidget(dispatch);
      }
      else if constexpr (std::is_same_v<Kind, ListNode>)
      {
         return new ListWidget(dispatch);
      }
      else if constexpr (std::is_same_v<Kind, TableNode>)
      {
         return new TableWidget(dispatch);
      }
      else if constexpr (std::is_same_v<Kind, PictureNode>)
      {
         return new PictureWidget(dispatch);
      }
      else if constexpr (std::is_same_v<Kind, GalleryNode>)
      {
         return new GalleryWidget(dispatch);
      }
      else if constexpr (std::is_same_v<Kind, CodeNode>)
      {
         return new CodeWidget(dispatch);
      }
      else if constexpr (std::is_same_v<Kind, MapEditorNode>)
      {
         return new MapEditorWidget(dispatch);
      }
      else
      {
         // An embedded panel is replaced by its view before it comes here.
         return new LabelWidget(dispatch);
      }
   }, node.kind);

   made->show(node);
   return made;
}

Node inherited(const Node& child, const Node& parent)
{
   return child.with({.tip = child.tip.empty() ? parent.tip : child.tip,
                      .enabled = child.is_enabled && parent.is_enabled});
}

} // namespace jasper::app
