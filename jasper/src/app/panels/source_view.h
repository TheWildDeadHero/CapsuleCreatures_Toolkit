/// @file
/// The text of a source: its colors, the waves under its problems and the list of words that may be written next.
#pragma once

#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include <ListView.h>
#include <TextView.h>

#include "panels/node.h"

namespace jasper::app
{

/// Takes a kind of color, or nothing for the text's own.
using SpanKind = std::optional<CodeNode::SpanKind>;

/// A source to edit. Places in it are counted in bytes.
class SourceView : public BTextView
{
public:
   SourceView();
   ~SourceView() override;

   std::function<void()> changed;    ///< The user changed the text; it is called once for each change.
   std::function<void()> scrolled;   ///< Another part of the text shows, or lines came or went.

   /// Shows another text; what both have in common stays as it is, with the cursor.
   void show_text(const std::string& text);

   /// Colors the text.
   /// @param spans  the parts to color, in order
   void show_colors(std::vector<CodeNode::Span> spans);
   void show_marks(std::vector<CodeNode::Mark> marks);

   /// Takes the functions that know the language.
   void set_words(const CodeNode& node);

   /// Puts the cursor at a place, both counted from 1, and shows it.
   void go_to(int line, int column, bool takes_focus);

   /// Puts a text in at the cursor, in place of what is selected.
   void put_in(const std::string& text);

   /// Offers the words that fit at the cursor.
   /// @param is_asked  whether the user asked for them; else only after some letters of a word
   void offer_words(bool is_asked);

   void Draw(BRect update) override;
   void KeyDown(const char* bytes, int32 count) override;
   void MouseDown(BPoint where) override;
   void MakeFocus(bool is_focus) override;
   void MessageReceived(BMessage* message) override;
   void ScrollTo(BPoint where) override;
   using BTextView::ScrollTo;

protected:
   void InsertText(const char* text, int32 length, int32 offset, const text_run_array* runs) override;
   void DeleteText(int32 from, int32 to) override;
   bool GetToolTipAt(BPoint where, BToolTip** tip) override;

private:
   /// A colored part, or the text between two.
   struct Run
   {
      size_t start;
      SpanKind kind;
   };

   int32 offset_of(int line, int column) const;

   /// Where the word a place is in starts and ends.
   int32 word_start(int32 offset) const;
   int32 word_end(int32 offset) const;
   bool is_word_at(int32 offset) const;
   void paint(size_t from, size_t to);
   void draw_wave(const CodeNode::Mark& mark, BRect update);

   /// What a place says when the mouse rests on it (empty: nothing).
   std::string note_at(BPoint where) const;

   /// @name The list of words
   ///@{
   bool is_offering() const;
   void hide_words();
   void take_word();

   /// Uses a key for the list.
   /// @return whether the list took it
   bool use_key(char key);
   ///@}

   /// The parts painted last, and the length of the text then.
   std::vector<CodeNode::Span> spans_;
   size_t painted_length_ = 0;
   std::vector<CodeNode::Mark> marks_;
   std::function<std::vector<std::string>(const std::string&)> complete_;
   std::function<std::optional<std::string>(const std::string&, const std::string&)> help_;

   /// The frame around the list; both are children of this view while they show.
   BView* word_frame_;
   BListView* word_list_;

   /// True while the page changes the text: that is not the user's doing.
   bool is_filling_ = false;
};

/// The color of errors, or of warnings.
rgb_color mark_color(bool is_error);

} // namespace jasper::app
