/// @file
/// See source_view.h.
#include "panels/source_view.h"

#include <algorithm>
#include <array>
#include <cmath>

#include <StringItem.h>
#include <Window.h>

#include "panels/widget.h"
#include "scripts/script_characters.h"

namespace jasper::app
{

namespace
{

using script_characters::is_continuation;
using script_characters::is_word_part;

constexpr float kTabWidth = 4;
constexpr float kMargin = 4;

/// Letters of a word before the list of words opens by itself.
constexpr int32 kAutomaticLetters = 2;

/// Words the list shows at once, and its width in characters.
constexpr int32 kMostWords = 12;
constexpr float kListWidth = 26;

constexpr uint32 kWordChosen = 'jWrd';

/// The size of a wave under a problem, in pixels.
constexpr float kWaveStep = 2;

/// The colors of the parts of a source, by their kinds; they can be read on light and on dark backgrounds.
constexpr std::array<rgb_color, 7> kColors = {{
   {0x3D, 0x7F, 0xD6, 0xFF},   // Keyword
   {0x9A, 0x5F, 0xD0, 0xFF},   // Type
   {0x2F, 0x9A, 0x52, 0xFF},   // Text
   {0xC8, 0x7F, 0x1A, 0xFF},   // Number
   {0x7F, 0x8A, 0x96, 0xFF},   // Comment
   {0xC0, 0x50, 0x7A, 0xFF},   // Reference
   {0xD6, 0x3A, 0x3A, 0xFF},   // Error
}};

constexpr rgb_color kErrorColor = {0xD6, 0x3A, 0x3A, 0xFF};

text_run run_of(SpanKind kind)
{
   text_run run;
   run.font = *be_fixed_font;
   run.color = kind ? kColors.at(static_cast<size_t>(*kind)) : ui_color(B_DOCUMENT_TEXT_COLOR);

   if (kind == CodeNode::SpanKind::Keyword)
   {
      run.font.SetFace(B_BOLD_FACE);
   }
   else if (kind == CodeNode::SpanKind::Comment)
   {
      run.font.SetFace(B_ITALIC_FACE);
   }

   return run;
}

/// Whether two parts are the same when the later text has a number of bytes more.
bool is_moved(const CodeNode::Span& before, const CodeNode::Span& now, int64_t bytes)
{
   return static_cast<int64_t>(before.start) + bytes == static_cast<int64_t>(now.start) &&
          before.length == now.length && before.kind == now.kind;
}

} // namespace

rgb_color mark_color(bool is_error)
{
   return is_error ? kErrorColor : kWarningColor;
}

SourceView::SourceView()
   : BTextView("source", B_WILL_DRAW | B_NAVIGABLE | B_FRAME_EVENTS | B_PULSE_NEEDED),
     word_frame_(new BView(BRect(), "words", B_FOLLOW_NONE, 0)),
     word_list_(new BListView(BRect(), "word list", B_SINGLE_SELECTION_LIST, B_FOLLOW_NONE))
{
   SetStylable(true);
   SetWordWrap(false);

   // Undo is the page's: it covers all sources and the manifest.
   SetDoesUndo(false);
   text_run plain = run_of(std::nullopt);
   SetFontAndColor(&plain.font, B_FONT_ALL, &plain.color);
   SetTabWidth(be_fixed_font->StringWidth(" ") * kTabWidth);
   SetInsets(kMargin, kMargin, kMargin, kMargin);

   word_frame_->SetViewUIColor(B_CONTROL_BORDER_COLOR);
   word_frame_->AddChild(word_list_);
   word_list_->SetInvocationMessage(new BMessage(kWordChosen));
}

SourceView::~SourceView()
{
   hide_words();
   delete word_frame_;
}

// -- what it shows ----------------------------------------------------------------------------------------------------

void SourceView::show_text(const std::string& text)
{
   std::string before(Text(), static_cast<size_t>(TextLength()));

   if (text == before)
   {
      return;
   }

   size_t shorter = std::min(before.size(), text.size());
   size_t start = static_cast<size_t>(std::mismatch(text.begin(), text.begin() + static_cast<ptrdiff_t>(shorter),
                                                    before.begin()).first - text.begin());

   // No character is cut in the middle.
   while (start > 0 && start < text.size() && is_continuation(text[start]))
   {
      start--;
   }

   size_t same = 0;

   while (same < shorter - start && text[text.size() - same - 1] == before[before.size() - same - 1])
   {
      same++;
   }

   while (same > 0 && is_continuation(text[text.size() - same]))
   {
      same--;
   }

   is_filling_ = true;
   hide_words();
   Delete(static_cast<int32>(start), static_cast<int32>(before.size() - same));
   Insert(static_cast<int32>(start), text.data() + start, static_cast<int32>(text.size() - same - start));
   is_filling_ = false;
}

void SourceView::show_colors(std::vector<CodeNode::Span> spans)
{
   // Only the part between the first and the last difference is painted: the rest of a long source stays.
   size_t length = static_cast<size_t>(TextLength());
   size_t shorter = std::min(spans.size(), spans_.size());
   size_t first = 0;

   while (first < shorter && is_moved(spans_[first], spans[first], 0))
   {
      first++;
   }

   int64_t added = static_cast<int64_t>(length) - static_cast<int64_t>(painted_length_);
   size_t last = 0;

   while (last < shorter - first && is_moved(spans_[spans_.size() - last - 1], spans[spans.size() - last - 1], added))
   {
      last++;
   }

   size_t from = first > 0 ? spans[first - 1].start + spans[first - 1].length : 0;
   size_t to = last > 0 ? spans[spans.size() - last].start : length;
   bool is_same = added == 0 && first == spans.size() && first == spans_.size();
   spans_ = std::move(spans);
   painted_length_ = length;

   if (!is_same && from < to)
   {
      paint(from, to);
   }
}

void SourceView::paint(size_t from, size_t to)
{
   std::vector<Run> runs;
   size_t at = from;

   for (const CodeNode::Span& span : spans_)
   {
      size_t end = span.start + span.length;

      if (span.start < from || end > to)
      {
         continue;
      }

      if (span.start > at)
      {
         runs.push_back({at, std::nullopt});
      }

      runs.push_back({span.start, span.kind});
      at = end;
   }

   if (at < to)
   {
      runs.push_back({at, std::nullopt});
   }

   text_run_array* array = AllocRunArray(static_cast<int32>(runs.size()));

   for (size_t i = 0; i < runs.size(); i++)
   {
      array->runs[i] = run_of(runs[i].kind);
      array->runs[i].offset = static_cast<int32>(runs[i].start - from);
   }

   SetRunArray(static_cast<int32>(from), static_cast<int32>(to), array);
   FreeRunArray(array);
}

void SourceView::show_marks(std::vector<CodeNode::Mark> marks)
{
   if (marks != marks_)
   {
      marks_ = std::move(marks);
      Invalidate();
   }
}

void SourceView::set_words(const CodeNode& node)
{
   complete_ = node.complete;
   help_ = node.help;
}

int32 SourceView::offset_of(int line, int column) const
{
   int32 at = OffsetAt(static_cast<int32>(std::clamp(line, 1, static_cast<int>(CountLines())) - 1));

   for (int i = 1; i < column && at < TextLength() && ByteAt(at) != '\n'; i++)
   {
      do
      {
         at++;
      }
      while (at < TextLength() && is_continuation(static_cast<char>(ByteAt(at))));
   }

   return at;
}

void SourceView::go_to(int line, int column, bool takes_focus)
{
   int32 offset = offset_of(line, column);
   Select(offset, offset);
   ScrollToSelection();

   if (takes_focus)
   {
      MakeFocus(true);
   }
}

void SourceView::put_in(const std::string& text)
{
   int32 from, to;
   GetSelection(&from, &to);
   Delete(from, to);
   Insert(from, text.data(), static_cast<int32>(text.size()));
   int32 end = from + static_cast<int32>(text.size());
   Select(end, end);
   ScrollToSelection();
   MakeFocus(true);
}

// -- problems ---------------------------------------------------------------------------------------------------------

bool SourceView::is_word_at(int32 offset) const
{
   return offset >= 0 && offset < TextLength() && is_word_part(static_cast<char>(ByteAt(offset)));
}

int32 SourceView::word_start(int32 offset) const
{
   while (is_word_at(offset - 1))
   {
      offset--;
   }

   return offset;
}

int32 SourceView::word_end(int32 offset) const
{
   while (is_word_at(offset))
   {
      offset++;
   }

   return offset;
}

void SourceView::Draw(BRect update)
{
   BTextView::Draw(update);

   for (const CodeNode::Mark& mark : marks_)
   {
      draw_wave(mark, update);
   }
}

void SourceView::draw_wave(const CodeNode::Mark& mark, BRect update)
{
   int32 start = offset_of(mark.line, mark.column);
   int32 end = word_end(start);
   float height;
   BPoint left = PointAt(start, &height);
   BPoint right = end > start ? PointAt(end) : left + BPoint(be_fixed_font->StringWidth("n"), 0);
   float bottom = std::floor(left.y + height) - 1;

   if (bottom < update.top || bottom - kWaveStep > update.bottom)
   {
      return;
   }

   PushState();
   SetHighColor(mark_color(mark.is_error));
   bool is_low = true;

   for (float x = left.x; x < right.x; x += kWaveStep)
   {
      float from = is_low ? bottom : bottom - kWaveStep;
      float to = is_low ? bottom - kWaveStep : bottom;
      StrokeLine(BPoint(x, from), BPoint(x + kWaveStep, to));
      is_low = !is_low;
   }

   PopState();
}

std::string SourceView::note_at(BPoint where) const
{
   int32 offset = OffsetAt(where);
   int32 start = word_start(offset);
   int32 end = word_end(offset);

   for (const CodeNode::Mark& mark : marks_)
   {
      int32 at = offset_of(mark.line, mark.column);

      if (at == offset || (at >= start && at < end))
      {
         return mark.message;
      }
   }

   if (!help_ || start == end)
   {
      return "";
   }

   std::string text(Text(), static_cast<size_t>(end));
   size_t length = static_cast<size_t>(start);
   return help_(text.substr(0, length), text.substr(length)).value_or("");
}

bool SourceView::GetToolTipAt(BPoint where, BToolTip** tip)
{
   std::string note = note_at(where);

   if (note.empty())
   {
      return false;
   }

   SetToolTip(note.c_str());
   *tip = ToolTip();
   return true;
}

// -- typing -----------------------------------------------------------------------------------------------------------

void SourceView::InsertText(const char* text, int32 length, int32 offset, const text_run_array* runs)
{
   // What comes from the clipboard keeps no colors of its own.
   BTextView::InsertText(text, length, offset, nullptr);
   (void) runs;

   if (!is_filling_ && changed)
   {
      changed();
   }
}

void SourceView::DeleteText(int32 from, int32 to)
{
   BTextView::DeleteText(from, to);

   if (!is_filling_ && changed)
   {
      changed();
   }
}

void SourceView::KeyDown(const char* bytes, int32 count)
{
   bool has_control = (modifiers() & B_CONTROL_KEY) != 0;

   // Control and space come as a zero byte with some keymaps.
   if (has_control && (bytes[0] == B_SPACE || bytes[0] == 0))
   {
      offer_words(true);
      return;
   }

   if (is_offering() && use_key(bytes[0]))
   {
      return;
   }

   BTextView::KeyDown(bytes, count);

   if (!IsEditable())
   {
      return;
   }

   if (is_word_part(bytes[0]) || (bytes[0] == B_BACKSPACE && is_offering()))
   {
      offer_words(false);
   }
   else
   {
      hide_words();
   }
}

void SourceView::MouseDown(BPoint where)
{
   hide_words();
   BTextView::MouseDown(where);
}

void SourceView::MakeFocus(bool is_focus)
{
   BTextView::MakeFocus(is_focus);

   if (!is_focus && !word_list_->IsFocus())
   {
      hide_words();
   }
}

void SourceView::ScrollTo(BPoint where)
{
   BTextView::ScrollTo(where);

   if (scrolled)
   {
      scrolled();
   }
}

// -- the list of words ------------------------------------------------------------------------------------------------

bool SourceView::is_offering() const
{
   return word_frame_->Parent() != nullptr;
}

void SourceView::hide_words()
{
   if (is_offering())
   {
      word_frame_->RemoveSelf();
   }

   while (BListItem* item = word_list_->RemoveItem(static_cast<int32>(0)))
   {
      delete item;
   }
}

void SourceView::offer_words(bool is_asked)
{
   int32 from, cursor;
   GetSelection(&from, &cursor);
   int32 start = word_start(cursor);
   hide_words();

   if (!complete_ || !IsEditable() || from != cursor || (!is_asked && cursor - start < kAutomaticLetters))
   {
      return;
   }

   std::vector<std::string> words = complete_(std::string(Text(), static_cast<size_t>(cursor)));

   if (words.empty())
   {
      return;
   }

   for (const std::string& word : words)
   {
      word_list_->AddItem(new BStringItem(word.c_str()));
   }

   // Below the line, or above it where there is no room.
   float line = 0;
   BPoint place = PointAt(start, &line);
   int32 rows = std::min(kMostWords, word_list_->CountItems());
   float width = character_width(kListWidth);

   AddChild(word_frame_);
   word_list_->SetTarget(this);
   float height = word_list_->ItemFrame(rows - 1).bottom + 1;
   float below = place.y + line + 1;
   bool has_room = below + height <= Bounds().bottom || place.y - height < Bounds().top;
   float left = std::max(Bounds().left, std::min(place.x, Bounds().right - width));

   word_frame_->MoveTo(left, has_room ? below : place.y - height - 1 - 1);
   word_frame_->ResizeTo(width, height);
   word_list_->MoveTo(1, 1);
   word_list_->ResizeTo(width - 1 - 1, height - 1 - 1);
   word_list_->Select(0);
}

bool SourceView::use_key(char key)
{
   int32 chosen = word_list_->CurrentSelection();

   switch (key)
   {
   case B_DOWN_ARROW:
      word_list_->Select(std::min(chosen + 1, word_list_->CountItems() - 1));
      word_list_->ScrollToSelection();
      return true;

   case B_UP_ARROW:
      word_list_->Select(std::max<int32>(chosen - 1, 0));
      word_list_->ScrollToSelection();
      return true;

   case B_ENTER:
   case B_TAB:
      take_word();
      return true;

   case B_ESCAPE:
      hide_words();
      return true;

   default:
      return false;
   }
}

void SourceView::take_word()
{
   auto* item = dynamic_cast<BStringItem*>(word_list_->ItemAt(word_list_->CurrentSelection()));

   if (item == nullptr)
   {
      hide_words();
      return;
   }

   std::string word = item->Text();
   int32 from, cursor;
   GetSelection(&from, &cursor);
   hide_words();
   Select(word_start(cursor), cursor);
   put_in(word);
}

void SourceView::MessageReceived(BMessage* message)
{
   if (message->what == kWordChosen)
   {
      take_word();
      return;
   }

   BTextView::MessageReceived(message);
}

} // namespace jasper::app
