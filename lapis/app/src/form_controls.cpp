/// @file
/// Makes the controls of a form's elements.

#include "action_list.h"
#include "canvas_widget.h"
#include "code_edit.h"
#include "flow_layout.h"
#include "form_node.h"
#include "looks.h"
#include "role_icons.h"
#include "row_list.h"
#include "scroll_column.h"
#include "section_box.h"

#include <KColorButton>
#include <KColorScheme>
#include <KMessageWidget>
#include <KTitleWidget>

#include <QCheckBox>
#include <QComboBox>
#include <QCompleter>
#include <QDoubleSpinBox>
#include <QFontDatabase>
#include <QLabel>
#include <QLineEdit>
#include <QMenu>
#include <QProgressBar>
#include <QPushButton>
#include <QResizeEvent>
#include <QScrollArea>
#include <QSlider>
#include <QSplitter>
#include <QTabWidget>
#include <QToolButton>
#include <QVBoxLayout>

#include <algorithm>
#include <cmath>
#include <utility>

namespace lapis
{

namespace
{

/// Size of a heading, from 1 (largest) to 5.
constexpr int HEADING_LEVEL = 4;

/// Room above a group of fields, pixels.
constexpr int GROUP_SPACING = 12;

/// The whole of a progress bar.
constexpr int PERCENT = 100;

/// Smallest width of a progress bar with its text, pixels.
constexpr int BAR_WIDTH = 240;

/// Smallest width of a slider, pixels.
constexpr int SLIDER_WIDTH = 160;

/// Smallest width of a field, pixels.
constexpr int FIELD_WIDTH = 80;

/// Smallest width of a line of text, pixels.
constexpr int LINE_WIDTH = 170;

/// Most letters a combo box makes room for; longer options are cut off until it opens.
constexpr int CHOICE_LETTERS = 12;

/// The base of the numbers people read.
constexpr double NUMBER_BASE = 10;

QString text_of(bool value)
{
   return value ? QStringLiteral("true") : QStringLiteral("false");
}

bool is_true(const QString& value)
{
   return value == QLatin1String("true");
}

/// The least height a widget of a form needs at a width. Its rows wrap, so a narrow one needs more.
int least_height(QWidget& widget, int width)
{
   const int least = std::max(widget.minimumSizeHint().height(), widget.minimumHeight());
   auto* const layout = widget.layout();

   if (auto* const flow = dynamic_cast<FlowLayout*>(layout); flow != nullptr)
   {
      return std::max(least, flow->heightForWidth(width));
   }

   const auto* const box = qobject_cast<const QVBoxLayout*>(layout);

   if (box == nullptr)
   {
      return least;
   }

   const QMargins around = box->contentsMargins();
   const int inside = width - around.left() - around.right();
   int height = around.top() + around.bottom();
   int shown = 0;

   for (int index = 0; index < box->count(); index++)
   {
      QLayoutItem* const item = box->itemAt(index);

      if (!item->isEmpty())
      {
         QWidget* const child = item->widget();
         height += child != nullptr ? least_height(*child, inside) : item->minimumSize().height();
         shown++;
      }
   }

   return std::max(least, height + std::max(shown - 1, 0) * std::max(box->spacing(), 0));
}

/// Columns side by side that say how high they must be at the widths they have, so that the page scrolls before
/// a column cuts something off.
class Columns : public QSplitter
{
public:
   explicit Columns(QWidget* parent) : QSplitter(Qt::Horizontal, parent)
   {
      connect(this, &QSplitter::splitterMoved, this, [this] { updateGeometry(); });
   }

   QSize minimumSizeHint() const override
   {
      QSize size = QSplitter::minimumSizeHint();

      for (int index = 0; index < count(); index++)
      {
         if (QWidget* const column = widget(index); column->isVisibleTo(this) && column->width() > 0)
         {
            size.setHeight(std::max(size.height(), least_height(*column, column->width())));
         }
      }

      return size;
   }

protected:
   void resizeEvent(QResizeEvent* event) override
   {
      QSplitter::resizeEvent(event);

      if (event->size().width() != event->oldSize().width())
      {
         updateGeometry();
      }
   }
};

} // namespace

bool has_side_label(const ElementData& element)
{
   const ElementKind kind = element.kind;
   return !element.label.isEmpty() &&
          (kind == ElementKind::Choice || kind == ElementKind::Number || kind == ElementKind::Decimal ||
           kind == ElementKind::Slider || kind == ElementKind::Line || kind == ElementKind::Lines || kind == ElementKind::Color ||
           kind == ElementKind::Code || kind == ElementKind::Rows || kind == ElementKind::Field);
}

QString signature_of(const ElementData& element)
{
   const bool suggests = element.kind == ElementKind::Line && !element.choices.empty();
   return element.id + QLatin1Char('/') + QString::number(static_cast<int>(element.kind)) +
          (has_side_label(element) ? QLatin1Char('l') : QLatin1Char('-')) +
          (suggests ? QLatin1Char('s') : QLatin1Char('-')) +
          (element.kind == ElementKind::Rows && !element.items.empty() ? QLatin1Char('a') : QLatin1Char('-')) +
          (element.takes_enter ? QLatin1Char('e') : QLatin1Char('-'));
}

bool is_container(ElementKind kind)
{
   return kind == ElementKind::Split || kind == ElementKind::Column || kind == ElementKind::Row ||
          kind == ElementKind::Scroll || kind == ElementKind::Section || kind == ElementKind::Tabs ||
          kind == ElementKind::Field || kind == ElementKind::Group;
}

void FormView::make_container(Node& node, const ElementData& element)
{
   switch (element.kind)
   {
   case ElementKind::Split:
      node.widget = new Columns(this);
      break;

   case ElementKind::Tabs:
   {
      auto* const tabs = new QTabWidget(this);
      node.widget = tabs;
      connect(tabs, &QTabWidget::currentChanged, this, [this, tabs, id = node.id](int index)
      {
         if (index >= 0)
         {
            send(id, tabs->widget(index)->objectName());
         }
      });
      break;
   }

   case ElementKind::Scroll:
   {
      auto* const area = new ScrollColumn(this);
      area->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
      area->setWidgetResizable(true);
      area->setFrameShape(QFrame::NoFrame);
      node.body = new QWidget(area);
      area->setWidget(node.body);
      node.widget = area;
      break;
   }

   case ElementKind::Section:
   {
      auto* const box = new SectionBox(this);
      node.widget = box;
      node.body = box->body();
      connect(box, &SectionBox::toggled, this, [this, id = node.id](bool is_open) { send(id, text_of(is_open)); });
      node.update = [box](const ElementData& shown, bool /*is_typing*/)
      {
         box->set_title(shown.label);
         box->set_open(is_true(shown.value));
      };
      break;
   }

   case ElementKind::Group:
   {
      auto* const group = new QWidget(this);
      auto* const title = new KTitleWidget(group);
      title->setLevel(HEADING_LEVEL);
      node.body = new QWidget(group);
      auto* const layout = new QVBoxLayout(group);
      layout->setContentsMargins(0, GROUP_SPACING, 0, 0);
      layout->addWidget(title);
      layout->addWidget(node.body);
      node.widget = group;
      node.update = [title](const ElementData& shown, bool /*is_typing*/)
      {
         title->setText(shown.label.toHtmlEscaped());
         title->setVisible(!shown.label.isEmpty());
      };
      break;
   }

   default:
      node.widget = new QWidget(this);
      break;
   }

   node.has_margins = element.width > 0 || element.kind == ElementKind::Section;

   if (node.body == nullptr)
   {
      node.body = node.widget;
   }
}

void FormView::make_text(Node& node, const ElementData& element)
{
   if (element.kind == ElementKind::Problem)
   {
      auto* const message = new KMessageWidget(this);
      message->setMessageType(KMessageWidget::Error);
      message->setCloseButtonVisible(false);
      message->setWordWrap(true);
      node.widget = message;
      node.update = [message](const ElementData& shown, bool /*is_typing*/)
      {
         message->setText(shown.label.toHtmlEscaped().replace(QLatin1Char('\n'), QLatin1String("<br>")));
         message->setVisible(!shown.label.isEmpty());
      };
   }
   else if (element.kind == ElementKind::Heading)
   {
      auto* const title = new KTitleWidget(this);
      title->setLevel(HEADING_LEVEL);
      node.widget = title;
      node.update = [title](const ElementData& shown, bool /*is_typing*/)
      {
         title->setText(shown.label.toHtmlEscaped());
      };
   }
   else if (element.kind == ElementKind::Progress)
   {
      auto* const bar = new QProgressBar(this);
      bar->setMinimumWidth(BAR_WIDTH);
      node.widget = bar;
      node.update = [bar](const ElementData& shown, bool /*is_typing*/)
      {
         // Without a share the bar only moves.
         bar->setRange(0, shown.value.isEmpty() ? 0 : PERCENT);
         bar->setValue(shown.value.toInt());
         bar->setFormat(shown.label.isEmpty() ? QStringLiteral("%p%") : shown.label);
      };
   }
   else
   {
      auto* const label = new QLabel(this);
      label->setTextFormat(Qt::PlainText);
      label->setWordWrap(true);
      label->setTextInteractionFlags(Qt::TextSelectableByMouse);
      node.widget = label;
      node.update = [label](const ElementData& shown, bool /*is_typing*/)
      {
         label->setText(shown.label);
         label->setVisible(!shown.label.isEmpty());

         if (shown.kind == ElementKind::Text)
         {
            QPalette colors;

            if (shown.tone != RowTone::Plain)
            {
               colors.setBrush(QPalette::WindowText, brush_of(shown.tone));
            }

            QFont font;
            font.setBold(shown.is_bold);
            label->setPalette(colors);
            label->setFont(font);
         }
      };

      if (element.kind == ElementKind::Note)
      {
         label->setFont(QFontDatabase::systemFont(QFontDatabase::SmallestReadableFont));
         QPalette colors = label->palette();
         KColorScheme::adjustForeground(colors, KColorScheme::InactiveText, QPalette::WindowText,
                                        KColorScheme::Window);
         label->setPalette(colors);
      }
   }
}

void FormView::make_button(Node& node, const ElementData& element)
{
   if (element.kind == ElementKind::Button)
   {
      auto* const button = new QPushButton(this);
      node.widget = button;
      node.update = [button](const ElementData& shown, bool /*is_typing*/) { show_role(*button, shown); };
      connect(button, &QPushButton::clicked, this, [this, id = node.id] { studio.press(id); });
   }
   else if (element.kind == ElementKind::Menu)
   {
      auto* const button = new QPushButton(this);
      auto* const menu = new QMenu(button);
      const auto items = std::make_shared<::rust::Vec<MenuData>>();
      button->setMenu(menu);
      node.widget = button;
      node.update = [button, items](const ElementData& shown, bool /*is_typing*/)
      {
         button->setText(shown.label);
         *items = shown.items;
      };
      // The same entry can be chosen again, so this does not go through send().
      connect(menu, &QMenu::aboutToShow, this, [this, menu, items, id = node.id]
      {
         menu->clear();
         fill_menu(*menu, *items, [this, id](const QString& item) { studio.set_value(id, item); });
      });
   }
   else if (element.kind == ElementKind::Toggle)
   {
      auto* const button = new QToolButton(this);
      button->setCheckable(true);
      button->setAutoRaise(true);
      node.widget = button;
      node.update = [button](const ElementData& shown, bool /*is_typing*/)
      {
         show_role(*button, shown);
         button->setChecked(is_true(shown.value));
      };
      connect(button, &QToolButton::clicked, this, [this, button, id = node.id]
      {
         // The page decides which button stays down; until it answers, nothing changes.
         button->setChecked(is_true(nodes.value(id)->value));
         studio.press(id);
      });
   }
   else
   {
      auto* const box = new QCheckBox(this);
      node.widget = box;
      node.update = [box](const ElementData& shown, bool /*is_typing*/)
      {
         box->setText(shown.label);
         box->setChecked(is_true(shown.value));
      };
      node.read = [box] { return text_of(box->isChecked()); };
      connect(box, &QCheckBox::toggled, this,
              [this, id = node.id](bool checked) { send(id, text_of(checked)); });
   }
}

void FormView::make_field(Node& node, const ElementData& element)
{
   if (element.kind == ElementKind::Choice)
   {
      auto* const box = new QComboBox(this);
      box->setSizeAdjustPolicy(QComboBox::AdjustToMinimumContentsLengthWithIcon);
      box->setMinimumContentsLength(CHOICE_LETTERS);
      node.widget = box;
      node.update = [box](const ElementData& shown, bool /*is_typing*/)
      {
         const auto count = static_cast<int>(shown.choices.size());
         bool is_same = box->count() == count;

         for (int i = 0; is_same && i < count; i++)
         {
            const Named& choice = shown.choices[static_cast<size_t>(i)];
            is_same = box->itemData(i).toString() == choice.key && box->itemText(i) == choice.text;
         }

         if (!is_same)
         {
            box->clear();

            for (const Named& choice : shown.choices)
            {
               box->addItem(choice.text, choice.key);
            }
         }

         box->setCurrentIndex(box->findData(shown.value));
      };
      node.read = [box] { return box->currentData().toString(); };
      connect(box, &QComboBox::activated, this,
              [this, box, id = node.id] { send(id, box->currentData().toString()); });
   }
   else
   {
      auto* const button = new KColorButton(this);
      node.widget = button;
      node.update = [button](const ElementData& shown, bool /*is_typing*/) { button->setColor(QColor(shown.value)); };
      node.read = [button] { return button->color().name(); };
      connect(button, &KColorButton::changed, this,
              [this, id = node.id](const QColor& color) { send(id, color.name()); });
   }
}

void FormView::make_number(Node& node, const ElementData& /*element*/)
{
   // Also for whole numbers: the plain spin box ends at 32 bits.
   auto* const box = new QDoubleSpinBox(this);
   box->setKeyboardTracking(false);
   box->setMinimumWidth(FIELD_WIDTH);
   box->findChild<QLineEdit*>()->installEventFilter(this);
   const auto text = [box](double value)
   {
      return box->decimals() == 0 ? QString::number(static_cast<qint64>(value))
                                  : QString::number(value, 'f', box->decimals());
   };
   node.widget = box;
   node.update = [box](const ElementData& shown, bool is_typing)
   {
      const double last_digit = std::pow(NUMBER_BASE, -shown.digits);
      box->setDecimals(shown.digits);
      box->setRange(static_cast<double>(shown.lowest) * last_digit, static_cast<double>(shown.highest) * last_digit);
      box->setSingleStep(static_cast<double>(shown.step) * last_digit);
      box->setSpecialValueText(shown.lowest_text);
      box->setSuffix(shown.unit);

      if (!is_typing)
      {
         box->setValue(shown.value.toDouble());
      }
   };
   node.read = [box, text]
   {
      box->interpretText();
      return text(box->value());
   };
   connect(box, &QDoubleSpinBox::valueChanged, this, [this, text, id = node.id](double value) { send(id, text(value)); });
}

void FormView::make_slider(Node& node, const ElementData& /*element*/)
{
   auto* const slider = new QSlider(Qt::Horizontal, this);
   slider->setMinimumWidth(SLIDER_WIDTH);
   node.widget = slider;
   node.update = [slider](const ElementData& shown, bool /*is_typing*/)
   {
      slider->setRange(static_cast<int>(shown.lowest), static_cast<int>(shown.highest));

      // While the user holds it, it stays where it is held.
      if (!slider->isSliderDown())
      {
         slider->setValue(shown.value.toInt());
      }
   };
   node.read = [slider] { return QString::number(slider->value()); };
   connect(slider, &QSlider::valueChanged, this, [this, id = node.id](int value) { send(id, QString::number(value)); });
}

void FormView::make_code(Node& node, const ElementData& element)
{
   auto* const editor = new CodeEdit(studio, element.id, element.is_single, this, [this, id = node.id](const QString& text) { send(id, text); });
   node.widget = editor;
   node.update = [editor](const ElementData& shown, bool is_typing)
   {
      editor->setPlaceholderText(shown.hint);
      editor->show_code(shown, is_typing);
   };
   node.read = [editor] { return editor->toPlainText(); };
}

void FormView::make_suggesting_field(Node& node, const ElementData& /*element*/)
{
   auto* const box = new QComboBox(this);
   box->setEditable(true);
   box->setInsertPolicy(QComboBox::NoInsert);
   box->setSizeAdjustPolicy(QComboBox::AdjustToMinimumContentsLengthWithIcon);
   box->setMinimumContentsLength(CHOICE_LETTERS);
   box->completer()->setCompletionMode(QCompleter::PopupCompletion);
   box->completer()->setFilterMode(Qt::MatchContains);
   box->lineEdit()->installEventFilter(this);
   node.widget = box;
   node.read = [box] { return box->currentText(); };
   node.update = [box](const ElementData& shown, bool is_typing)
   {
      QStringList wanted;

      for (const Named& choice : shown.choices)
      {
         wanted.append(choice.key);
      }

      box->lineEdit()->setPlaceholderText(shown.hint);

      if (box->property("options").toStringList() != wanted)
      {
         const QString typed = box->currentText();
         box->setProperty("options", wanted);
         box->clear();
         box->addItems(wanted);
         box->setEditText(typed);
      }

      if (!is_typing && box->currentText() != shown.value)
      {
         box->setCurrentIndex(static_cast<int>(wanted.indexOf(shown.value)));
         box->setEditText(shown.value);
         box->lineEdit()->setCursorPosition(0);
      }
   };
   connect(box->lineEdit(), &QLineEdit::textEdited, this,
           [this, id = node.id] { show_default(*nodes.value(id), false); });
   connect(box, &QComboBox::activated, this, [this, box, id = node.id] { send(id, box->currentText()); });
   connect(box->lineEdit(), &QLineEdit::editingFinished, this, [this, box, id = node.id] { send(id, box->currentText()); });
}

void FormView::make_text_field(Node& node, const ElementData& element)
{
   if (element.kind == ElementKind::Lines)
   {
      auto* const editor = new LinesEdit(this, [this, id = node.id](const QString& text) { send(id, text); });
      node.widget = editor;
      node.update = [editor](const ElementData& shown, bool is_typing)
      {
         editor->setPlaceholderText(shown.hint);

         if (!is_typing)
         {
            editor->show_text(shown.value);
         }
      };
      node.read = [editor] { return editor->toPlainText(); };
      return;
   }

   if (element.kind == ElementKind::Line && !element.choices.empty())
   {
      make_suggesting_field(node, element);
      return;
   }

   auto* const line = new QLineEdit(this);
   line->setMinimumWidth(LINE_WIDTH);
   line->installEventFilter(this);
   node.widget = line;
   node.read = [line] { return line->text(); };
   node.update = [line](const ElementData& shown, bool is_typing)
   {
      // A filter's own name stands in it while it is empty.
      const bool is_named = shown.kind == ElementKind::Search && shown.hint.isEmpty();
      line->setPlaceholderText(is_named ? shown.label : shown.hint);

      if (!is_typing && line->text() != shown.value)
      {
         line->setText(shown.value);
         line->setCursorPosition(0);
      }
   };

   connect(line, &QLineEdit::textEdited, this, [this, id = node.id] { show_default(*nodes.value(id), false); });

   if (element.kind == ElementKind::Search)
   {
      line->setClearButtonEnabled(true);
      connect(line, &QLineEdit::textChanged, this,
              [this, id = node.id](const QString& text) { send(id, text); });
   }
   else
   {
      connect(line, &QLineEdit::editingFinished, this, [this, line, id = node.id] { send(id, line->text()); });
   }
}

std::unique_ptr<FormView::Node> FormView::make_node(const ElementData& element)
{
   auto node = std::make_unique<Node>();
   node->id = element.id;
   node->kind = element.kind;
   node->signature = signature_of(element);
   node->is_single = element.is_single;
   node->takes_enter = element.takes_enter;

   switch (element.kind)
   {
   case ElementKind::Heading:
   case ElementKind::Text:
   case ElementKind::Note:
   case ElementKind::Problem:
   case ElementKind::Progress:
      make_text(*node, element);
      break;

   case ElementKind::Button:
   case ElementKind::Menu:
   case ElementKind::Toggle:
   case ElementKind::Check:
      make_button(*node, element);
      break;

   case ElementKind::Choice:
   case ElementKind::Color:
      make_field(*node, element);
      break;

   case ElementKind::Number:
   case ElementKind::Decimal:
      make_number(*node, element);
      break;

   case ElementKind::Slider:
      make_slider(*node, element);
      break;

   case ElementKind::Line:
   case ElementKind::Search:
   case ElementKind::Lines:
      make_text_field(*node, element);
      break;

   case ElementKind::Code:
      make_code(*node, element);
      break;

   case ElementKind::Rows:
   {
      if (!element.items.empty())
      {
         auto* const list = new ActionList(studio, element.id, this);
         list->setSizePolicy(QSizePolicy::Expanding, element.grows ? QSizePolicy::Expanding : QSizePolicy::Fixed);
         node->widget = list;
         node->update = [list](const ElementData& shown, bool /*is_typing*/) { list->show_list(shown); };
         node->read = [list] { return list->rows().value(); };
         break;
      }

      auto* const rows = new RowList(studio, element.id, this);
      rows->setSizePolicy(QSizePolicy::Expanding, element.grows ? QSizePolicy::Expanding : QSizePolicy::Fixed);
      node->widget = rows;
      node->update = [rows](const ElementData& shown, bool /*is_typing*/) { rows->show_rows(shown); };
      node->read = [rows] { return rows->value(); };
      break;
   }

   case ElementKind::Canvas:
   {
      auto* const canvas = new CanvasWidget(studio, element.id, element.grows, this);
      node->widget = canvas;
      node->update = [canvas](const ElementData& /*shown*/, bool /*is_typing*/) { canvas->refresh(); };
      break;
   }

   default:
      make_container(*node, element);
      break;
   }

   // In the desktop's own view what has its name in itself stands in line with the controls that have one beside them.
   const bool is_named_inside =
      element.kind == ElementKind::Check || (element.kind == ElementKind::Field && element.label.isEmpty());
   node->is_padded = is_native && is_named_inside;

   if (has_side_label(element) || node->is_padded)
   {
      node->label = new QLabel(this);
      node->label->setBuddy(node->widget);
   }

   // The wheel scrolls the form; it changes a field only where the user is in it.
   if (!is_container(element.kind))
   {
      node->widget->installEventFilter(this);

      if (node->widget->focusPolicy() == Qt::WheelFocus)
      {
         node->widget->setFocusPolicy(Qt::StrongFocus);
      }
   }

   node->widget->setObjectName(element.id);
   return node;
}

} // namespace lapis
