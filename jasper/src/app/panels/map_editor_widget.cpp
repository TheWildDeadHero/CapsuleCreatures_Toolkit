/// @file
/// See map_editor_widget.h.
#include "panels/map_editor_widget.h"

#include <LayoutBuilder.h>
#include <ScrollView.h>

#include "icons.h"
#include "panels/icon_names.h"
#include "text.h"
#include "world_edits/map_check.h"

namespace jasper::app
{

namespace
{

constexpr uint32 kToolChosen = 'jToo';
constexpr uint32 kExtraChosen = 'jExt';
constexpr uint32 kMarksChosen = 'jMrk';
constexpr uint32 kGridSwitched = 'jGrd';
constexpr uint32 kFadeSwitched = 'jFad';
constexpr uint32 kZoomChosen = 'jZom';

/// Shares of the window the maps, the map and the settings get at first.
constexpr float kListShare = 2;
constexpr float kMapShare = 7;
constexpr float kSideShare = 3;

/// Share of the free height the map gets beside the lines and the list of problems below it, which get one each.
constexpr float kCanvasShare = 1000;

/// What each tool does, in the order of kMapTools.
constexpr std::array<const char*, kMapTools.size()> kToolTips = {
   "Paint the chosen metatile, or attribute, along a drag",
   "Drag a rectangle",
   "Fill the area that shows the same thing on the current layer",
   "Remove the current layer's metatile; the cell stays painted on the other layers",
   "Unpaint cells on every layer: the border shows there and they are always blocked",
   "Take what a cell shows (a right click does this with every tool)",
};

/// Icons of the painting tools.
constexpr std::array<const char*, kMapTools.size()> kToolIcons = {"paint", "rectangle", "fill", "clear", "erase", "pick"};

/// The marks' choice before those of the extra tools.
constexpr const char* kAttributeMarks = "Attribute";

/// A button of the tool row.
BButton* make_tool(const std::string& label, std::string_view icon, const std::string& tip, uint32 command, size_t index)
{
   auto* chosen = new BMessage(command);
   chosen->AddInt32("tool", static_cast<int32>(index));
   auto* button = new BButton(label.c_str(), label.c_str(), chosen);
   button->SetBehavior(BButton::B_TOGGLE_BEHAVIOR);
   button->SetToolTip(tip.c_str());
   show_icon(*button, icon);
   return button;
}

/// A line of text that is cut off where the window ends.
BStringView* make_line(const char* name)
{
   auto* line = new BStringView(name, "");
   line->SetTruncation(B_TRUNCATE_END);
   line->SetExplicitMinSize(BSize(0, B_SIZE_UNSET));
   line->SetExplicitMaxSize(BSize(B_SIZE_UNLIMITED, B_SIZE_UNSET));
   return line;
}

} // namespace

MapEditorWidget::MapEditorWidget(const Dispatch& dispatch) :
   BGroupView(B_VERTICAL, 0), Widget(dispatch), maps_(new MapTree()), canvas_(new MapCanvas()),
   side_(new MapSidePane()),
   tool_row_(new BGroupView(B_HORIZONTAL, B_USE_SMALL_SPACING)),
   extra_row_(new BGroupView(B_HORIZONTAL, B_USE_SMALL_SPACING)),
   marks_(new ChoiceField("marks", "Marks:", kMarksChosen)), settings_(new NodeView(dispatch)),
   grid_(new BCheckBox("grid", "Grid", new BMessage(kGridSwitched))),
   fade_(new BCheckBox("fade", "Fade layers in front", new BMessage(kFadeSwitched))),
   zoom_(new ChoiceField("zoom", "Zoom:", kZoomChosen)), cell_info_(make_line("cell")), summary_(make_line("summary")),
   problem_(make_line("problem")), found_(new NodeView(dispatch))
{
   for (size_t i = 0; i < kMapTools.size(); i++)
   {
      BButton* button = make_tool(std::string(name_of(kMapTools[i])), kToolIcons[i], kToolTips[i], kToolChosen, i);
      tool_row_->AddChild(button);
      tools_.push_back(button);
   }

   std::vector<std::string> levels;

   for (int percent : MapCanvas::kZoomLevels)
   {
      levels.push_back(message(percent, "%"));
   }

   zoom_->set_choices(levels);
   zoom_->select(static_cast<int>(canvas_->zoom()));
   grid_->SetValue(B_CONTROL_ON);
   problem_->SetHighUIColor(B_FAILURE_COLOR);

   canvas_->hovered = [this](std::optional<Cell> cell)
   {
      cell_info_->SetText(cell && session_ != nullptr ? session_->describe(*cell).c_str() : "");
   };
   canvas_->zoomed = [this] { zoom_->select(static_cast<int>(canvas_->zoom())); };

   BLayoutBuilder::Group<>(this)
      .AddSplit(B_HORIZONTAL)
         .Add(maps_, kListShare)
         .AddGroup(B_VERTICAL, B_USE_SMALL_SPACING, kMapShare)
            .AddGroup(B_HORIZONTAL)
               .Add(tool_row_)
               .AddGlue()
            .End()
            .AddGroup(B_HORIZONTAL)
               .Add(extra_row_)
               .AddGlue()
            .End()
            .Add(settings_)
            .AddGroup(B_HORIZONTAL)
               .Add(grid_)
               .Add(fade_)
               .Add(zoom_)
               .Add(marks_)
               .AddGlue()
            .End()
            .Add(new BScrollView("map scroller", canvas_, 0, true, true), kCanvasShare)
            .Add(cell_info_)
            .Add(summary_)
            .Add(problem_)
            .Add(found_)
         .End()
         .Add(side_, kSideShare)
      .End();
}

void MapEditorWidget::AttachedToWindow()
{
   BGroupView::AttachedToWindow();

   for (BButton* button : tools_)
   {
      button->SetTarget(this);
   }

   for (BButton* button : extras_)
   {
      button->SetTarget(this);
   }

   marks_->set_target(this);
   grid_->SetTarget(this);
   fade_->SetTarget(this);
   zoom_->set_target(this);
}

BView* MapEditorWidget::view()
{
   return this;
}

void MapEditorWidget::show_node(const Node& node)
{
   session_ = std::get<MapEditorNode>(node.kind).session;
   make_extra_buttons();
   fade_->SetValue(session_->front_faded() ? B_CONTROL_ON : B_CONTROL_OFF);
   show_all();
}

void MapEditorWidget::enable(bool)
{
   // The editor is never disabled.
}

void MapEditorWidget::MessageReceived(BMessage* message)
{
   switch (message->what)
   {
   case kToolChosen:
      session_->select_tool(kMapTools.at(static_cast<size_t>(message->GetInt32("tool", 0))));

      // The button switched itself; exactly one stays down.
      show_all();
      break;

   case kExtraChosen:
      session_->select_extra(session_->extras().at(static_cast<size_t>(message->GetInt32("tool", 0)))->id());
      show_all();
      break;

   case kMarksChosen:
   {
      // The attribute comes first.
      int32 index = message->GetInt32("index", 0);
      session_->show_marks(index > 0 ? session_->extras().at(static_cast<size_t>(index) - 1)->id() : "");
      break;
   }

   case kGridSwitched:
      canvas_->show_grid(grid_->Value() == B_CONTROL_ON);
      break;

   case kFadeSwitched:
      session_->fade_front(fade_->Value() == B_CONTROL_ON);
      break;

   case kZoomChosen:
      canvas_->set_zoom(static_cast<size_t>(message->GetInt32("index", 0)));
      break;

   default:
      BGroupView::MessageReceived(message);
      break;
   }
}

void MapEditorWidget::show_all()
{
   maps_->show(session_);
   canvas_->show(session_);
   side_->show(session_);
   side_->show_pick();

   std::string problem = session_->error() ? "Not compiling: " + *session_->error() : "";
   summary_->SetText(session_->summary().c_str());
   problem_->SetText(problem.c_str());
   problem_->SetToolTip(problem.empty() ? nullptr : problem.c_str());
   found_->show(MapCheck::view(session_->problems()));

   show_tools();
   canvas_->refresh_hover();
}

void MapEditorWidget::make_extra_buttons()
{
   const MapSession::Extras& extras = session_->extras();

   for (size_t i = extras_.size(); i < extras.size(); i++)
   {
      BButton* button = make_tool(extras[i]->title(), icon_of_button(extras[i]->title()), extras[i]->tip(), kExtraChosen, i);
      button->SetTarget(this);
      extra_row_->AddChild(button);
      extras_.push_back(button);
   }

   std::vector<std::string> marks = {kAttributeMarks};

   for (const std::unique_ptr<MapExtra>& extra : extras)
   {
      marks.push_back(extra->title());
   }

   marks_->set_choices(marks);
}

void MapEditorWidget::show_tools()
{
   MapExtra* extra = session_->extra();
   const MapSession::Extras& extras = session_->extras();
   int marked = 0;

   for (size_t i = 0; i < tools_.size(); i++)
   {
      bool is_used = extra == nullptr && kMapTools[i] == session_->tool();
      tools_[i]->SetValue(is_used ? B_CONTROL_ON : B_CONTROL_OFF);
   }

   for (size_t i = 0; i < extras.size(); i++)
   {
      extras_.at(i)->SetValue(extras[i].get() == extra ? B_CONTROL_ON : B_CONTROL_OFF);
      marked = extras[i].get() == session_->marked() ? static_cast<int>(i) + 1 : marked;
   }

   marks_->select(marked);

   if (extra != nullptr)
   {
      settings_->show(extra->settings([this] { show_all(); }));

      // The map gets the room that is left.
      settings_->SetExplicitMaxSize(BSize(B_SIZE_UNSET, B_SIZE_UNSET));
      settings_->SetExplicitMaxSize(BSize(B_SIZE_UNLIMITED, settings_->PreferredSize().height));
   }

   if (settings_->IsHidden(settings_) != (extra == nullptr))
   {
      extra != nullptr ? settings_->Show() : settings_->Hide();
   }
}

} // namespace jasper::app
