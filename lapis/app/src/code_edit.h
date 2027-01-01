/// @file
/// An editor for source text.

#pragma once

#include "studio_bridge/src/lib.cxxqt.h"

#include <QPlainTextEdit>
#include <QTimer>

#include <functional>
#include <vector>

class QCompleter;

namespace lapis
{

class MarkHighlighter;

/// Edits several lines of text and tells when it is left. Undo and Redo go to the page: its steps hold the text too.
class LinesEdit : public QPlainTextEdit
{
public:
   /// @param parent  parent widget
   /// @param given   called with the text when it is ready for the page
   LinesEdit(QWidget* parent, std::function<void(const QString&)> given);

   /// Shows a text. The cursor and the scroll position stay where they are.
   void show_text(const QString& text);

   /// Gives the text to the page now.
   virtual void give();

protected:
   bool event(QEvent* event) override;
   void focusOutEvent(QFocusEvent* event) override;

private:
   const std::function<void(const QString&)> given;
};

/// Edits source text: line numbers, colors and tips from the core's marks, and completion with Ctrl+Space.
class CodeEdit : public LinesEdit
{
public:
   /// @param studio  the window's state
   /// @param id      the element's name on its page
   /// @param is_single  true: one line, such as an expression, without line numbers
   /// @param parent  parent widget
   /// @param given   called with the text shortly after the user stops typing
   CodeEdit(Studio& studio, QString id, bool is_single, QWidget* parent, std::function<void(const QString&)> given);

   QSize sizeHint() const override;
   QSize minimumSizeHint() const override;

   /// Shows an element's text and marks, and brings its line into view if it asks for that.
   /// @param shown       the element
   /// @param keeps_text  true: what the user is typing stays
   void show_code(const ElementData& shown, bool keeps_text);

   void give() override;

   /// Width of the area with the line numbers, pixels.
   int numbers_width() const;

   /// Draws the line numbers.
   void paint_numbers(QPaintEvent* event);

protected:
   bool event(QEvent* event) override;
   void resizeEvent(QResizeEvent* event) override;
   void keyPressEvent(QKeyEvent* event) override;
   void changeEvent(QEvent* event) override;

private:
   /// Letters, digits and "_" directly before the cursor.
   int letters_before_cursor() const;

   /// Suggests what can stand at the cursor.
   void complete();

   /// Puts a suggested word in the place of what was typed of it.
   void take_word(const QString& word);

   /// Moves the margins and the line numbers to the text's size.
   void place_numbers();

   Studio& studio;
   const QString id;
   const bool is_single;
   MarkHighlighter* const highlighter;
   QWidget* const numbers;
   QCompleter* const completer;
   QTimer typed;

   /// Characters before the cursor that a suggested word replaces.
   int replaced = 0;
   quint64 revealed = 0;
};

} // namespace lapis
