#include "code_edit.h"

#include "looks.h"

#include <KColorScheme>

#include <QAbstractItemView>
#include <QCompleter>
#include <QFontDatabase>
#include <QHelpEvent>
#include <QPainter>
#include <QScrollBar>
#include <QSignalBlocker>
#include <QStandardItemModel>
#include <QSyntaxHighlighter>
#include <QTextBlock>
#include <QToolTip>

#include <algorithm>
#include <utility>

namespace lapis
{

namespace
{

/// Time after the last key until the page gets the text, milliseconds.
constexpr int TYPING_PAUSE = 400;

/// UTF-16 units of a character beyond the first 65,536.
constexpr int SURROGATE_UNITS = 2;

/// Sides of a field that have a margin: left and right, or top and bottom.
constexpr int OPPOSITE_SIDES = 2;

/// Room at each side of the line numbers, pixels.
constexpr int NUMBER_MARGIN = 6;

/// Fewest digits there is room for.
constexpr int FEWEST_DIGITS = 3;

/// The base of the numbers people read.
constexpr int DECIMAL = 10;

/// Columns a tab goes on.
constexpr int TAB_COLUMNS = 4;

/// Letters an editor of one line makes room for.
constexpr int LETTERS_OF_ONE_LINE = 24;

/// Letters of a word after which suggestions open by themselves.
constexpr int LETTERS_TO_SUGGEST = 2;

/// Width of the mark beside a line with a problem, pixels.
constexpr int PROBLEM_WIDTH = 4;

/// Most suggestions shown before the list scrolls.
constexpr int SHOWN_WORDS = 12;

/// Room in the suggestions beside the longest one, pixels.
constexpr int WORD_MARGIN = 24;

/// Where the suggestions' model keeps the word to put in.
constexpr int WORD_ROLE = Qt::UserRole;

/// Where a column of a line starts, in the units Qt counts.
/// @param text    the line
/// @param column  the column in characters, counted from 1 (0: where the line starts)
int units_before(const QString& text, int column)
{
   int units = 0;

   for (int passed = 1; passed < column && units < text.size(); passed++)
   {
      units += text.at(units).isHighSurrogate() ? SURROGATE_UNITS : 1;
   }

   return std::min(units, static_cast<int>(text.size()));
}

bool is_problem(MarkKind kind)
{
   return kind == MarkKind::Problem || kind == MarkKind::Warning;
}

bool is_same_mark(const MarkData& a, const MarkData& b)
{
   return a.start == b.start && a.length == b.length && a.kind == b.kind && a.tip == b.tip;
}

/// The area with the line numbers.
class NumberArea : public QWidget
{
public:
   explicit NumberArea(CodeEdit& editor) : QWidget(&editor), editor(editor)
   {
   }

   QSize sizeHint() const override
   {
      return {editor.numbers_width(), 0};
   }

protected:
   void paintEvent(QPaintEvent* event) override
   {
      editor.paint_numbers(event);
   }

private:
   CodeEdit& editor;
};

} // namespace

/// Colors the parts of a text that the core marked.
class MarkHighlighter : public QSyntaxHighlighter
{
public:
   explicit MarkHighlighter(QTextDocument* document) : QSyntaxHighlighter(static_cast<QObject*>(document))
   {
      // What the user types moves the marks behind it until the page gives new ones. The highlighter takes the
      // document only after this, so that it colors a changed line by marks that moved already.
      connect(document, &QTextDocument::contentsChange, this, [this](int at, int removed, int added)
      {
         if (is_moving)
         {
            for (MarkData& mark : marks)
            {
               mark.start += mark.start >= at + removed ? added - removed : 0;
            }
         }
      });
      setDocument(document);
   }

   /// Takes new marks. Only the lines between the first and the last difference are colored again.
   void set_marks(std::vector<MarkData> wanted)
   {
      std::stable_sort(wanted.begin(), wanted.end(),
                       [](const MarkData& a, const MarkData& b) { return a.start < b.start; });
      const auto start = std::mismatch(marks.begin(), marks.end(), wanted.begin(), wanted.end(), is_same_mark);

      if (start.first == marks.end() && start.second == wanted.end())
      {
         return;
      }

      const auto end = std::mismatch(marks.rbegin(), std::make_reverse_iterator(start.first), wanted.rbegin(),
                                     std::make_reverse_iterator(start.second), is_same_mark);
      int first = document()->characterCount();
      int last = 0;
      const auto spread = [&first, &last](const MarkData& mark)
      {
         first = std::min(first, mark.start);
         last = std::max(last, mark.start + mark.length);
      };
      std::for_each(start.first, end.first.base(), spread);
      std::for_each(start.second, end.second.base(), spread);
      marks = std::move(wanted);
      longest = 0;

      for (const MarkData& mark : marks)
      {
         longest = std::max(longest, mark.length);
      }

      for (QTextBlock block = document()->findBlock(first); block.isValid() && block.position() <= last;
           block = block.next())
      {
         rehighlightBlock(block);
      }
   }

   /// Whether the user's typing moves the marks; not while the page's text is put in.
   void follow_typing(bool follows)
   {
      is_moving = follows;
   }

   /// What a line's problems say, else what the marks at a place say.
   QString tip_at(int place) const
   {
      const QTextBlock line = document()->findBlock(place);
      const auto collect = [this](const auto& is_wanted)
      {
         QStringList tips;

         for (const MarkData& mark : marks)
         {
            if (is_wanted(mark) && !mark.tip.isEmpty() && !tips.contains(mark.tip))
            {
               tips.append(mark.tip);
            }
         }

         return tips.join(QLatin1Char('\n'));
      };
      const QString problems =
         collect([&line](const MarkData& mark) { return is_problem(mark.kind) && line.contains(mark.start); });
      return !problems.isEmpty() ? problems : collect([place](const MarkData& mark)
      {
         return mark.start <= place && place < mark.start + mark.length;
      });
   }

   /// The worst problem on a line, if there is one.
   const MarkData* problem_on(const QTextBlock& line) const
   {
      const MarkData* found = nullptr;

      for (const MarkData& mark : marks)
      {
         if (is_problem(mark.kind) && line.contains(mark.start) &&
             (found == nullptr || mark.kind == MarkKind::Problem))
         {
            found = &mark;
         }
      }

      return found;
   }

protected:
   void highlightBlock(const QString& text) override
   {
      const int start = currentBlock().position();
      const int end = start + static_cast<int>(text.size());
      const auto is_before = [](const MarkData& mark, int place) { return mark.start < place; };
      auto next = std::lower_bound(marks.cbegin(), marks.cend(), start - longest, is_before);

      for (; next != marks.cend() && next->start <= end; ++next)
      {
         const MarkData& mark = *next;

         // Later marks add to those below them: a problem is underlined in its word's color.
         const int from = std::max(mark.start, start);

         for (int at = from; at < std::min(mark.start + mark.length, end); at++)
         {
            QTextCharFormat look = format(at - start);
            look.merge(format_of(mark.kind));
            setFormat(at - start, 1, look);
         }
      }
   }

private:
   std::vector<MarkData> marks;

   /// Characters of the longest mark: one that reaches into a line starts no farther before it.
   int longest = 0;
   bool is_moving = true;
};

// -- several lines ---------------------------------------------------------------------------------------------------

LinesEdit::LinesEdit(QWidget* parent, std::function<void(const QString&)> given)
   : QPlainTextEdit(parent), given(std::move(given))
{
   setTabChangesFocus(true);
}

void LinesEdit::show_text(const QString& text)
{
   const QString old = toPlainText();

   if (old == text)
   {
      return;
   }

   // Only what differs is replaced, so the cursor, the selection and the view stay.
   const auto start = std::mismatch(old.begin(), old.end(), text.begin(), text.end());
   const auto end = std::mismatch(old.rbegin(), std::make_reverse_iterator(start.first), text.rbegin(),
                                  std::make_reverse_iterator(start.second));
   const auto from = static_cast<int>(start.first - old.begin());
   const auto to = static_cast<int>(end.first.base() - old.begin());
   const QPoint scrolled(horizontalScrollBar()->value(), verticalScrollBar()->value());
   QTextCursor change(document());
   change.setPosition(from);
   change.setPosition(to, QTextCursor::KeepAnchor);
   change.insertText(text.mid(from, end.second.base() - start.second));
   document()->clearUndoRedoStacks();
   horizontalScrollBar()->setValue(scrolled.x());
   verticalScrollBar()->setValue(scrolled.y());
}

void LinesEdit::give()
{
   given(toPlainText());

   // From here on Undo is the page's.
   document()->clearUndoRedoStacks();
}

bool LinesEdit::event(QEvent* event)
{
   if (event->type() == QEvent::ShortcutOverride)
   {
      const auto* const keys = static_cast<QKeyEvent*>(event);
      const bool is_undo = keys->matches(QKeySequence::Undo) && !document()->isUndoAvailable();
      const bool is_redo = keys->matches(QKeySequence::Redo) && !document()->isRedoAvailable();

      // Nothing to take back here: the page's last step is.
      if (is_undo || is_redo)
      {
         event->ignore();
         return false;
      }
   }

   return QPlainTextEdit::event(event);
}

void LinesEdit::focusOutEvent(QFocusEvent* event)
{
   QPlainTextEdit::focusOutEvent(event);

   if (event->reason() != Qt::PopupFocusReason)
   {
      give();
   }
}

// -- source text -----------------------------------------------------------------------------------------------------

CodeEdit::CodeEdit(Studio& studio, QString id, bool is_single, QWidget* parent,
                   std::function<void(const QString&)> given)
   : LinesEdit(parent, std::move(given)), studio(studio), id(std::move(id)), is_single(is_single),
     highlighter(new MarkHighlighter(document())), numbers(new NumberArea(*this)), completer(new QCompleter(this))
{
   setFont(QFontDatabase::systemFont(QFontDatabase::FixedFont));
   setLineWrapMode(QPlainTextEdit::NoWrap);
   setTabChangesFocus(is_single);
   setTabStopDistance(TAB_COLUMNS * fontMetrics().horizontalAdvance(QLatin1Char(' ')));

   if (is_single)
   {
      numbers->hide();
      setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
      setVerticalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
      setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Fixed);
   }

   typed.setSingleShot(true);
   typed.setInterval(TYPING_PAUSE);
   connect(&typed, &QTimer::timeout, this, [this] { give(); });
   connect(document(), &QTextDocument::contentsChange, this, [this](int, int removed, int added)
   {
      if (hasFocus() && removed + added > 0)
      {
         typed.start();
      }
   });
   connect(this, &QPlainTextEdit::cursorPositionChanged, this, [this]
   {
      if (hasFocus() && !typed.isActive())
      {
         this->studio.cursor_moved(this->id, toPlainText(), textCursor().position());
      }
   });
   connect(this, &QPlainTextEdit::blockCountChanged, this, [this] { place_numbers(); });
   connect(this, &QPlainTextEdit::updateRequest, this, [this](const QRect& area, int moved)
   {
      if (moved != 0)
      {
         numbers->scroll(0, moved);
      }
      else
      {
         numbers->update(0, area.y(), numbers->width(), area.height());
      }
   });

   completer->setWidget(this);
   completer->setCompletionMode(QCompleter::PopupCompletion);
   completer->setCaseSensitivity(Qt::CaseInsensitive);
   completer->setMaxVisibleItems(SHOWN_WORDS);
   completer->setModel(new QStandardItemModel(completer));
   connect(completer, qOverload<const QModelIndex&>(&QCompleter::activated), this,
           [this](const QModelIndex& index) { take_word(index.data(WORD_ROLE).toString()); });
   place_numbers();
}

QSize CodeEdit::sizeHint() const
{
   if (!is_single)
   {
      return LinesEdit::sizeHint();
   }

   const int around = OPPOSITE_SIDES * (frameWidth() + static_cast<int>(document()->documentMargin()));
   return {LETTERS_OF_ONE_LINE * fontMetrics().averageCharWidth(), fontMetrics().lineSpacing() + around};
}

QSize CodeEdit::minimumSizeHint() const
{
   return is_single ? sizeHint() : LinesEdit::minimumSizeHint();
}

void CodeEdit::show_code(const ElementData& shown, bool keeps_text)
{
   if (typed.isActive() || (keeps_text && toPlainText() != shown.value))
   {
      return;
   }

   {
      const QSignalBlocker blocker(this);
      highlighter->follow_typing(false);
      show_text(shown.value);
      highlighter->follow_typing(true);
      typed.stop();
      highlighter->set_marks(std::vector<MarkData>(shown.marks.begin(), shown.marks.end()));
   }

   place_numbers();

   if (shown.reveal_request != revealed)
   {
      revealed = shown.reveal_request;
      const QTextBlock line = document()->findBlockByNumber(shown.reveal_line - 1);

      if (shown.reveal_line > 0 && line.isValid())
      {
         QTextCursor place(line);
         place.setPosition(line.position() + units_before(line.text(), shown.reveal_column));
         setTextCursor(place);
         centerCursor();
         setFocus();
      }
   }
}

void CodeEdit::give()
{
   typed.stop();

   // Pasted lines become one.
   if (is_single && blockCount() > 1)
   {
      show_text(toPlainText().replace(QLatin1Char('\n'), QLatin1Char(' ')));
   }

   LinesEdit::give();
   studio.cursor_moved(id, toPlainText(), textCursor().position());
}

// -- line numbers ----------------------------------------------------------------------------------------------------

int CodeEdit::numbers_width() const
{
   if (is_single)
   {
      return 0;
   }

   int digits = 1;

   for (int left = blockCount(); left >= DECIMAL; left /= DECIMAL)
   {
      digits++;
   }

   return NUMBER_MARGIN + NUMBER_MARGIN +
          std::max(digits, FEWEST_DIGITS) * fontMetrics().horizontalAdvance(QLatin1Char('9'));
}

void CodeEdit::place_numbers()
{
   setViewportMargins(numbers_width(), 0, 0, 0);
   const QRect inside = contentsRect();
   numbers->setGeometry(inside.left(), inside.top(), numbers_width(), inside.height());
   numbers->update();
}

void CodeEdit::paint_numbers(QPaintEvent* event)
{
   const KColorScheme colors(QPalette::Active, KColorScheme::View);
   QPainter painter(numbers);
   painter.setFont(font());
   painter.fillRect(event->rect(), colors.background(KColorScheme::AlternateBackground));
   const int current = textCursor().blockNumber();
   QTextBlock block = firstVisibleBlock();
   qreal top = blockBoundingGeometry(block).translated(contentOffset()).top();

   while (block.isValid() && top <= event->rect().bottom())
   {
      const qreal height = blockBoundingRect(block).height();
      const bool is_current = block.blockNumber() == current;

      if (const MarkData* const problem = highlighter->problem_on(block); problem != nullptr)
      {
         const bool is_wrong = problem->kind == MarkKind::Problem;
         painter.fillRect(QRectF(0, top, PROBLEM_WIDTH, height),
                          colors.foreground(is_wrong ? KColorScheme::NegativeText : KColorScheme::NeutralText));
      }

      painter.setPen(
         colors.foreground(is_current ? KColorScheme::NormalText : KColorScheme::InactiveText).color());
      painter.drawText(QRectF(0, top, numbers->width() - NUMBER_MARGIN, height), Qt::AlignRight | Qt::AlignVCenter,
                       QString::number(block.blockNumber() + 1));
      top += height;
      block = block.next();
   }
}

void CodeEdit::resizeEvent(QResizeEvent* event)
{
   LinesEdit::resizeEvent(event);
   place_numbers();
}

void CodeEdit::changeEvent(QEvent* event)
{
   LinesEdit::changeEvent(event);

   if (event->type() == QEvent::PaletteChange)
   {
      highlighter->rehighlight();
   }
}

// -- help while typing -----------------------------------------------------------------------------------------------

bool CodeEdit::event(QEvent* event)
{
   if (event->type() == QEvent::ToolTip)
   {
      auto* const help = static_cast<QHelpEvent*>(event);
      const QPoint inside = viewport()->mapFrom(this, help->pos());
      const QTextCursor at = cursorForPosition(inside);
      const QString tip = viewport()->rect().contains(inside) ? highlighter->tip_at(at.position()) : QString();

      if (!tip.isEmpty())
      {
         QToolTip::showText(help->globalPos(), tip.toHtmlEscaped().replace(QLatin1Char('\n'), QLatin1String("<br>")),
                            this);
         return true;
      }
   }

   return LinesEdit::event(event);
}

void CodeEdit::keyPressEvent(QKeyEvent* event)
{
   const bool is_choosing = completer->popup()->isVisible();

   // The list of suggestions takes these itself.
   if (is_choosing && (event->key() == Qt::Key_Enter || event->key() == Qt::Key_Return ||
                       event->key() == Qt::Key_Escape || event->key() == Qt::Key_Tab))
   {
      event->ignore();
      return;
   }

   if (is_single && (event->key() == Qt::Key_Enter || event->key() == Qt::Key_Return))
   {
      give();
      return;
   }

   if (event->key() == Qt::Key_Space && event->modifiers() == Qt::ControlModifier)
   {
      complete();
      return;
   }

   LinesEdit::keyPressEvent(event);
   const QString text = event->text();
   const bool is_letter = !text.isEmpty() && (text[0].isLetterOrNumber() || text[0] == QLatin1Char('_'));

   if (is_letter && letters_before_cursor() >= LETTERS_TO_SUGGEST)
   {
      complete();
   }
   else if (is_choosing)
   {
      completer->popup()->hide();
   }
}

int CodeEdit::letters_before_cursor() const
{
   const QString line = textCursor().block().text().left(textCursor().positionInBlock());
   const auto end = std::find_if_not(line.crbegin(), line.crend(), [](QChar letter)
   {
      return letter.isLetterOrNumber() || letter == QLatin1Char('_');
   });
   return static_cast<int>(end - line.crbegin());
}

void CodeEdit::complete()
{
   const CompletionData found = studio.complete(id, toPlainText(), textCursor().position());
   auto* const model = static_cast<QStandardItemModel*>(completer->model());
   model->clear();

   for (const Named& word : found.words)
   {
      const QString what = word.text.isEmpty() ? QString() : QStringLiteral("  –  ") + word.text;
      auto* const item = new QStandardItem(word.key + what);
      item->setData(word.key, WORD_ROLE);
      model->appendRow(item);
   }

   if (found.words.empty())
   {
      completer->popup()->hide();
      return;
   }

   replaced = found.replaced;
   completer->setCompletionPrefix(QString());
   completer->popup()->setCurrentIndex(completer->completionModel()->index(0, 0));
   QRect place = cursorRect();
   place.translate(numbers_width(), 0);
   place.setWidth(completer->popup()->sizeHintForColumn(0) + completer->popup()->verticalScrollBar()->sizeHint().width() +
                  WORD_MARGIN);
   completer->complete(place);
}

void CodeEdit::take_word(const QString& word)
{
   QTextCursor cursor = textCursor();

   for (int left = replaced; left > 0; left--)
   {
      cursor.movePosition(QTextCursor::PreviousCharacter, QTextCursor::KeepAnchor);
   }

   cursor.insertText(word);
   setTextCursor(cursor);
}

} // namespace lapis
