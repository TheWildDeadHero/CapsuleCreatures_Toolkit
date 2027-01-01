/// @file
/// See code_widget.h.
#include "panels/code_widget.h"

#include <algorithm>
#include <map>

#include <ScrollView.h>
#include <Window.h>

namespace jasper::app
{

namespace
{

constexpr uint32 kChanged = 'jChg';
constexpr uint32 kFollow = 'jFol';

/// Digits the numbers' place has room for at least.
constexpr size_t kFewestDigits = 3;

/// The width of a problem's mark, and the room between it, the numbers and the text.
constexpr float kMarkWidth = 4;
constexpr float kGap = 4;

/// The smallest size of the text, in characters and lines.
constexpr float kSmallestWidth = 30;
constexpr float kSmallestHeight = 6;

/// Share of the text's color in the mix that shows a number.
constexpr uint8 kNumberShare = 110;

} // namespace

// -- the numbers ------------------------------------------------------------------------------------------------------

LineNumbers::LineNumbers(const SourceView& source) : BView("line numbers", B_WILL_DRAW), source_(source)
{
   SetViewUIColor(B_DOCUMENT_BACKGROUND_COLOR, B_DARKEN_1_TINT);
   SetFont(be_fixed_font);
   SetExplicitMaxSize(BSize(B_SIZE_UNSET, B_SIZE_UNLIMITED));
}

void LineNumbers::show_marks(std::vector<CodeNode::Mark> marks)
{
   if (marks != marks_)
   {
      marks_ = std::move(marks);
      Invalidate();
   }
}

void LineNumbers::follow_text()
{
   size_t digits = std::max(kFewestDigits, std::to_string(source_.CountLines()).size());
   float width = kMarkWidth + kGap + be_fixed_font->StringWidth("0") * static_cast<float>(digits) + kGap;

   if (width != width_)
   {
      width_ = width;
      SetExplicitSize(BSize(width, B_SIZE_UNSET));
      SetExplicitMaxSize(BSize(width, B_SIZE_UNLIMITED));
   }

   Invalidate();
}

void LineNumbers::Draw(BRect update)
{
   // A line's worst problem decides its mark.
   std::map<int, bool> marked;

   for (const CodeNode::Mark& mark : marks_)
   {
      marked[mark.line] = marked[mark.line] || mark.is_error;
   }

   font_height size;
   be_fixed_font->GetHeight(&size);
   rgb_color back = ui_color(B_DOCUMENT_BACKGROUND_COLOR);
   rgb_color number_color = mix_color(back, ui_color(B_DOCUMENT_TEXT_COLOR), kNumberShare);
   float scrolled = source_.Bounds().top;
   int32 line = source_.LineAt(BPoint(0, update.top + scrolled));
   SetLowColor(ViewColor());

   for (; line < source_.CountLines(); line++)
   {
      float height;
      float top = source_.PointAt(source_.OffsetAt(line), &height).y - scrolled;

      if (top > update.bottom)
      {
         break;
      }

      int number = static_cast<int>(line) + 1;
      std::string text = std::to_string(number);
      SetHighColor(number_color);
      DrawString(text.c_str(), BPoint(Bounds().right - kGap - StringWidth(text.c_str()), top + size.ascent));

      if (auto mark = marked.find(number); mark != marked.end())
      {
         SetHighColor(mark_color(mark->second));
         FillRect(BRect(0, top, kMarkWidth - 1, top + height - 1));
      }
   }
}

// -- the widget -------------------------------------------------------------------------------------------------------

CodeWidget::CodeWidget(const Dispatch& run)
   : BGroupView(B_HORIZONTAL, 0), Widget(run), source_(new SourceView()), numbers_(new LineNumbers(*source_))
{
   AddChild(numbers_);
   AddChild(new BScrollView("source scroller", source_, 0, true, true));
   source_->SetExplicitMinSize(BSize(character_width(kSmallestWidth), line_height(kSmallestHeight)));

   source_->changed = [this]
   {
      // The text view is in the middle of its change: the rest waits for the next message.
      if (!is_changed_ && Looper() != nullptr)
      {
         is_changed_ = true;
         Looper()->PostMessage(kChanged, this);
      }
   };
   source_->scrolled = [this] { numbers_->Invalidate(); };
}

BView* CodeWidget::view()
{
   return this;
}

void CodeWidget::AttachedToWindow()
{
   BGroupView::AttachedToWindow();

   // The text gets its size with the next layout.
   Looper()->PostMessage(kFollow, this);
}

void CodeWidget::MessageReceived(BMessage* message)
{
   switch (message->what)
   {
   case kChanged:
      take_change();
      break;

   case kFollow:
      follow_requests();
      break;

   default:
      BGroupView::MessageReceived(message);
      break;
   }
}

void CodeWidget::commit()
{
   take_change();
}

void CodeWidget::take_change()
{
   if (!is_changed_)
   {
      return;
   }

   is_changed_ = false;
   shown_.text.assign(source_->Text(), static_cast<size_t>(source_->TextLength()));

   if (shown_.color)
   {
      source_->show_colors(shown_.color(shown_.text));
   }

   numbers_->follow_text();
   (*underway_)++;
   dispatch([take = shown_.commit, text = shown_.text, underway = underway_]
   {
      (*underway)--;

      if (take)
      {
         take(text);
      }
   });
}

void CodeWidget::follow_requests()
{
   if (shown_.target && shown_.target->number != target_)
   {
      target_ = shown_.target->number;
      source_->go_to(shown_.target->line, shown_.target->column, shown_.target->takes_focus);
   }

   if (shown_.insertion && shown_.insertion->number != insertion_)
   {
      insertion_ = shown_.insertion->number;
      source_->put_in(shown_.insertion->text);
   }
}

void CodeWidget::show_node(const Node& node)
{
   const CodeNode& next = std::get<CodeNode>(node.kind);
   bool is_older = is_changed_ || *underway_ > 0;
   std::string text = is_older ? shown_.text : next.text;
   shown_ = next;
   shown_.text = text;

   if (!is_older)
   {
      source_->show_text(shown_.text);
      source_->show_colors(shown_.color ? shown_.color(shown_.text) : std::vector<CodeNode::Span>());
   }

   if (shown_.has_line_numbers == numbers_->IsHidden(numbers_))
   {
      shown_.has_line_numbers ? numbers_->Show() : numbers_->Hide();
   }

   source_->set_words(shown_);
   source_->show_marks(shown_.marks);
   numbers_->show_marks(shown_.marks);
   numbers_->follow_text();

   if (Looper() != nullptr)
   {
      Looper()->PostMessage(kFollow, this);
   }
}

void CodeWidget::enable(bool is_enabled)
{
   source_->MakeEditable(is_enabled && !shown_.is_read_only);
}

} // namespace jasper::app
