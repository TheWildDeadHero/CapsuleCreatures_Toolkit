#include "form_node.h"

#include "canvas_widget.h"
#include "flow_layout.h"

#include <KColorScheme>

#include <QAbstractItemView>
#include <QComboBox>
#include <QFormLayout>
#include <QGridLayout>
#include <QGuiApplication>
#include <QKeyEvent>
#include <QLabel>
#include <QLineEdit>
#include <QScopedValueRollback>
#include <QScrollArea>
#include <QScrollBar>
#include <QSlider>
#include <QSplitter>
#include <QTabWidget>

#include <algorithm>
#include <utility>

namespace lapis
{

namespace
{

/// Largest width of a number or a choice that stands alone, pixels.
constexpr int MOST_FIELD_WIDTH = 360;

/// Largest width of a number in the desktop's own view, pixels: it asks for room for the largest one there can be.
constexpr int MOST_NUMBER_WIDTH = 140;

/// Largest width of a line of text in the desktop's own view, pixels.
constexpr int MOST_LINE_WIDTH = 560;

/// From this number on, short fields stand in two columns, and from the next one in three.
constexpr size_t TWO_COLUMNS_FROM = 4;
constexpr size_t THREE_COLUMNS_FROM = 9;
constexpr size_t TWO_COLUMNS = 2;
constexpr size_t THREE_COLUMNS = 3;

/// Room between such columns, pixels.
constexpr int COLUMN_SPACING = 24;

/// Cells of such a column: the name, the control and the room after it.
constexpr int GRID_CELLS = 3;

/// Widest name that others are lined up with, pixels.
constexpr int MOST_LABEL_WIDTH = 260;

/// Whether the control is given a width by its row instead of asking for one.
bool is_field(ElementKind kind)
{
   return kind == ElementKind::Choice || kind == ElementKind::Line || kind == ElementKind::Search ||
          kind == ElementKind::Lines || kind == ElementKind::Slider || kind == ElementKind::Progress;
}

/// A label's text as it stands beside a control.
QString side_text(const QString& label)
{
   const bool is_ended = label.endsWith(QLatin1Char(':')) || label.endsWith(QLatin1Char('?'));
   return is_ended ? label : label + QLatin1Char(':');
}

} // namespace

FormView::FormView(Studio& studio, bool is_live, QWidget* parent) : QWidget(parent), studio(studio), is_live(is_live)
{
   auto* const layout = new QVBoxLayout(this);
   layout->setContentsMargins(0, 0, 0, 0);
}

FormView::~FormView() = default;

void FormView::use_native_layout()
{
   is_native = true;
}

void FormView::send(const QString& id, const QString& value)
{
   Node* const node = nodes.value(id);

   if (is_filling || node == nullptr || node->value == value)
   {
      return;
   }

   node->value = value;

   if (is_live)
   {
      studio.set_value(id, value);
   }
   else
   {
      Q_EMIT value_changed();
   }
}

bool FormView::is_given(const QLineEdit& line) const
{
   return std::any_of(nodes.cbegin(), nodes.cend(), [&line](const Node* node)
   {
      const bool is_its = node->widget == &line || node->widget->isAncestorOf(&line);
      const bool takes_text = node->kind == ElementKind::Line || node->kind == ElementKind::Number ||
                              node->kind == ElementKind::Decimal;
      return is_its && takes_text && line.text() == node->value;
   });
}

bool FormView::take_enter(const QWidget& widget, const QKeyEvent& keys)
{
   if (!is_live || (keys.key() != Qt::Key_Return && keys.key() != Qt::Key_Enter))
   {
      return false;
   }

   const auto found = std::find_if(nodes.cbegin(), nodes.cend(), [&widget](const Node* node)
   {
      return node->takes_enter && (node->widget == &widget || node->widget->isAncestorOf(&widget));
   });

   if (found == nodes.cend())
   {
      return false;
   }

   const Node& node = **found;
   const bool is_held = keys.modifiers().testFlag(Qt::ControlModifier);

   // In several lines Enter alone starts a new one.
   if (node.kind == ElementKind::Lines && !is_held)
   {
      return false;
   }

   const QString id = node.id;
   send(id, node.read());
   studio.enter(id);
   return true;
}

bool FormView::eventFilter(QObject* watched, QEvent* event)
{
   auto* const widget = qobject_cast<QWidget*>(watched);

   if (event->type() == QEvent::Wheel && widget != nullptr && !widget->hasFocus() &&
       (qobject_cast<QComboBox*>(widget) != nullptr || qobject_cast<QAbstractSpinBox*>(widget) != nullptr ||
        qobject_cast<QSlider*>(widget) != nullptr))
   {
      event->ignore();
      return true;
   }

   if (event->type() == QEvent::KeyPress && widget != nullptr &&
       take_enter(*widget, *static_cast<const QKeyEvent*>(event)))
   {
      return true;
   }

   if (event->type() == QEvent::ShortcutOverride)
   {
      const auto* const keys = static_cast<QKeyEvent*>(event);

      // What a number's line leaves, the number around it gets; it would take it for the line again.
      const bool is_number = qobject_cast<QAbstractSpinBox*>(widget) != nullptr;
      const auto* const line = is_number ? widget->findChild<QLineEdit*>() : qobject_cast<QLineEdit*>(watched);
      const bool is_undo = keys->matches(QKeySequence::Undo);

      // Nothing to take back in the line, or the page has its text already: the page's last step is.
      if (line != nullptr && ((is_undo && (!line->isUndoAvailable() || is_given(*line))) ||
                              (keys->matches(QKeySequence::Redo) && !line->isRedoAvailable())))
      {
         event->ignore();
         return true;
      }
   }

   return QWidget::eventFilter(watched, event);
}

// -- showing ---------------------------------------------------------------------------------------------------------

void FormView::update_node(Node& node, const ElementData& element)
{
   const QScopedValueRollback guard(is_filling, true);
   const bool is_typing = node.value == element.value && node.widget->isAncestorOf(focusWidget());
   node.value = element.value;

   if (node.label != nullptr && !node.is_padded)
   {
      node.label->setText(side_text(element.label));
      node.label->setToolTip(element.tip);
      node.label->setEnabled(element.enabled);
   }

   if (node.widget->isEnabled() != element.enabled)
   {
      node.widget->setEnabled(element.enabled);
   }

   node.widget->setToolTip(element.tip);

   if (node.update)
   {
      node.update(element, is_typing);
   }

   // What the user is typing is no default, whatever the page still knows.
   show_default(node, element.is_default && (!is_typing || node.is_default));
}

void FormView::show_default(Node& node, bool is_default)
{
   if (node.is_default == is_default)
   {
      return;
   }

   node.is_default = is_default;
   QPalette colors;

   if (is_default)
   {
      KColorScheme::adjustForeground(colors, KColorScheme::InactiveText, QPalette::Text, KColorScheme::View);
      KColorScheme::adjustForeground(colors, KColorScheme::InactiveText, QPalette::ButtonText, KColorScheme::Button);
      KColorScheme::adjustForeground(colors, KColorScheme::InactiveText, QPalette::WindowText, KColorScheme::Window);
   }

   node.widget->setPalette(colors);

   // The options of the list are as real as ever.
   if (auto* const box = qobject_cast<QComboBox*>(node.widget); box != nullptr)
   {
      box->view()->setPalette(QGuiApplication::palette());
   }
}

void FormView::forget(const Node& gone)
{
   if (nodes.value(gone.id) == &gone)
   {
      nodes.remove(gone.id);
   }

   std::for_each(gone.children.begin(), gone.children.end(), [this](const auto& child) { forget(*child); });
}

void FormView::arrange_split(Node& node, const Elements& elements, const std::vector<size_t>& places)
{
   auto* const splitter = static_cast<QSplitter*>(node.widget);
   const QList<int> chosen = splitter->sizes();
   QList<int> sizes;

   for (size_t i = 0; i < places.size(); i++)
   {
      const ElementData& element = elements[places[i]];
      const auto index = static_cast<int>(i);
      splitter->insertWidget(index, node.children[i]->widget);
      splitter->setCollapsible(index, false);
      splitter->setStretchFactor(index, element.width > 0 ? 0 : 1);
      sizes.append(element.width > 0 ? element.width : QWIDGETSIZE_MAX);
   }

   // The widths the user gave the panes stay.
   splitter->setSizes(splitter->isVisible() && chosen.size() == sizes.size() ? chosen : sizes);
}

void FormView::arrange_tabs(Node& node, const Elements& elements, const std::vector<size_t>& places)
{
   auto* const tabs = static_cast<QTabWidget*>(node.widget);

   while (tabs->count() > 0)
   {
      tabs->removeTab(0);
   }

   for (size_t i = 0; i < places.size(); i++)
   {
      tabs->addTab(node.children[i]->widget, elements[places[i]].label);
   }
}

void FormView::arrange_row(Node& node, const Elements& elements, const std::vector<size_t>& places)
{
   auto* const layout = new FlowLayout(node.body);

   for (size_t i = 0; i < places.size(); i++)
   {
      const Node& child = *node.children[i];
      const ElementData& element = elements[places[i]];

      if (is_native)
      {
         limit_width(child);
      }

      if (child.label != nullptr && !child.is_padded)
      {
         layout->addWidget(child.label);
      }

      if (is_field(child.kind))
      {
         QSizePolicy policy = child.widget->sizePolicy();
         policy.setHorizontalPolicy(element.grows ? QSizePolicy::Expanding : QSizePolicy::Preferred);
         child.widget->setSizePolicy(policy);
      }

      layout->addWidget(child.widget);
   }
}

void FormView::limit_width(const Node& field) const
{
   const bool is_number = field.kind == ElementKind::Number || field.kind == ElementKind::Decimal;

   if (is_number || field.kind == ElementKind::Choice)
   {
      field.widget->setMaximumWidth(is_native && is_number ? MOST_NUMBER_WIDTH : MOST_FIELD_WIDTH);
   }
   else if (is_native && field.kind == ElementKind::Line)
   {
      field.widget->setMaximumWidth(MOST_LINE_WIDTH);
   }
}

void FormView::arrange_column(Node& node, const Elements& elements, const std::vector<size_t>& places)
{
   auto* const layout = new ColumnLayout(node.body);

   if (!node.has_margins)
   {
      layout->setContentsMargins(0, 0, 0, 0);
   }

   // Labels stand beside their controls, in line with those above and below, until something that takes the height that
   // is left: a form would share that height among all its rows.
   QFormLayout* form = nullptr;
   const auto fields = [layout, &form]
   {
      if (form == nullptr)
      {
         form = new QFormLayout;
         form->setFieldGrowthPolicy(QFormLayout::AllNonFixedFieldsGrow);
         layout->addLayout(form);
      }

      return form;
   };

   for (size_t i = 0; i < node.children.size(); i++)
   {
      limit_width(*node.children[i]);

      if (const size_t taken = is_native ? arrange_short_fields(node, i, *layout) : 0; taken > 0)
      {
         form = nullptr;
         i += taken - 1;
         continue;
      }

      const Node& child = *node.children[i];

      const bool is_wide = child.kind == ElementKind::Lines || (child.kind == ElementKind::Code && !child.is_single) ||
                           child.kind == ElementKind::Rows;

      if (child.label != nullptr && !is_wide)
      {
         fields()->addRow(child.label, child.widget);
         continue;
      }

      // What needs the whole width has its label above it.
      if (child.label != nullptr)
      {
         fields()->addRow(child.label);
      }

      const bool is_last = std::none_of(node.children.begin() + static_cast<std::ptrdiff_t>(i) + 1, node.children.end(),
                                        [](const std::unique_ptr<Node>& later) { return later->label != nullptr; });
      // A button is as wide as its text.
      const bool is_button = child.kind == ElementKind::Button || child.kind == ElementKind::Menu;
      const Qt::Alignment place = is_button ? Qt::AlignLeft : Qt::Alignment();
      const bool is_block = is_wide || (is_container(child.kind) && child.kind != ElementKind::Row);

      if (is_block || form == nullptr || is_last || elements[places[i]].fills_height)
      {
         form = nullptr;
         layout->addWidget(child.widget, 0, place);
      }
      else
      {
         fields()->addRow(child.widget);
         form->setAlignment(child.widget, place);
      }
   }

   node.rest = new QSpacerItem(0, 0);
   layout->addSpacerItem(node.rest);
}

size_t FormView::arrange_short_fields(Node& node, size_t first, QVBoxLayout& layout) const
{
   const auto is_short = [](const std::unique_ptr<Node>& child)
   {
      const ElementKind kind = child->kind;
      return child->label != nullptr &&
             (kind == ElementKind::Number || kind == ElementKind::Decimal || kind == ElementKind::Choice);
   };
   const auto from = node.children.begin() + static_cast<std::ptrdiff_t>(first);
   const auto count = static_cast<size_t>(std::find_if_not(from, node.children.end(), is_short) - from);

   if (node.kind != ElementKind::Group || count < TWO_COLUMNS_FROM)
   {
      return 0;
   }

   const size_t columns = count < THREE_COLUMNS_FROM ? TWO_COLUMNS : THREE_COLUMNS;
   const size_t rows = (count + columns - 1) / columns;
   auto* const grid = new QGridLayout;

   for (size_t at = 0; at < count; at++)
   {
      Node& child = *node.children[first + at];
      child.is_in_columns = true;
      limit_width(child);
      const auto row = static_cast<int>(at % rows);
      const auto column = static_cast<int>(at / rows) * GRID_CELLS;
      child.label->setAlignment(Qt::AlignRight | Qt::AlignVCenter);
      grid->addWidget(child.label, row, column);
      grid->addWidget(child.widget, row, column + 1);
      grid->setColumnMinimumWidth(column + GRID_CELLS - 1, COLUMN_SPACING);
   }

   grid->setColumnStretch(static_cast<int>(columns) * GRID_CELLS, 1);
   layout.addLayout(grid);
   return count;
}

void FormView::line_up_page(const Node& page) const
{
   QList<QLabel*> labels;
   line_up(page, labels);
   int widest = 0;

   for (const QLabel* const label : std::as_const(labels))
   {
      widest = std::max(widest, label->sizeHint().width());
   }

   for (QLabel* const label : std::as_const(labels))
   {
      label->setMinimumWidth(std::min(widest, MOST_LABEL_WIDTH));
      label->setAlignment(Qt::AlignRight | Qt::AlignVCenter);
   }
}

void FormView::line_up(const Node& node, QList<QLabel*>& labels) const
{
   for (const std::unique_ptr<Node>& child : node.children)
   {
      const ElementKind kind = child->kind;

      if (child->label != nullptr && !child->is_in_columns && node.kind != ElementKind::Row &&
          node.kind != ElementKind::Field && kind != ElementKind::Rows && kind != ElementKind::Lines)
      {
         labels.append(child->label);
      }

      if (!is_container(kind) || kind == ElementKind::Field || kind == ElementKind::Row)
      {
         continue;
      }

      // Panes and tabs are pages of their own.
      if (kind == ElementKind::Group || kind == ElementKind::Column || kind == ElementKind::Scroll)
      {
         line_up(*child, labels);
      }
      else
      {
         for (const std::unique_ptr<Node>& page : child->children)
         {
            line_up_page(*page);
         }
      }
   }
}

void FormView::arrange(Node& node, const Elements& elements, const std::vector<size_t>& places)
{
   std::vector<std::unique_ptr<Node>> old = std::exchange(node.children, {});
   const bool lays_out_itself = node.kind == ElementKind::Split || node.kind == ElementKind::Tabs;

   if (!lays_out_itself)
   {
      delete node.body->layout();
      node.rest = nullptr;
   }

   // Controls the form still holds are used again.
   for (const size_t place : places)
   {
      const ElementData& element = elements[place];
      const auto known =
         std::find_if(old.begin(), old.end(), [wanted = signature_of(element)](const std::unique_ptr<Node>& child)
         {
            return child != nullptr && child->signature == wanted;
         });
      node.children.push_back(known == old.end() ? make_node(element) : std::move(*known));
   }

   for (const std::unique_ptr<Node>& gone : old)
   {
      if (gone != nullptr)
      {
         forget(*gone);
         delete gone->label;
         delete gone->widget;
      }
   }

   for (const std::unique_ptr<Node>& child : node.children)
   {
      nodes.insert(child->id, child.get());
      child->is_in_columns = false;

      // Panes and the pages of tabs have room around what is in them.
      child->has_margins = child->has_margins || lays_out_itself;

      // A tab shows its page's label itself.
      if (node.kind == ElementKind::Tabs)
      {
         delete std::exchange(child->label, nullptr);
      }
   }

   switch (node.kind)
   {
   case ElementKind::Split:
      arrange_split(node, elements, places);
      break;

   case ElementKind::Tabs:
      arrange_tabs(node, elements, places);
      break;

   case ElementKind::Row:
   case ElementKind::Field:
      arrange_row(node, elements, places);
      break;

   default:
      arrange_column(node, elements, places);
      break;
   }

   for (const std::unique_ptr<Node>& child : node.children)
   {
      // The tabs show and hide their pages themselves.
      if (node.kind != ElementKind::Tabs)
      {
         child->widget->setVisible(true);
      }

      if (child->label != nullptr)
      {
         child->label->setVisible(true);
      }
   }
}

size_t FormView::show_element(Node& node, const Elements& elements, size_t at)
{
   const ElementData& element = elements[at];

   // Where each element directly inside starts.
   std::vector<size_t> places;
   QStringList structure;
   size_t next = at + 1;

   for (int i = 0; i < element.child_count; i++)
   {
      places.push_back(next);
      structure.append(signature_of(elements[next]));

      for (int left = 1; left > 0; next++)
      {
         left += elements[next].child_count - 1;
      }
   }

   if (is_container(element.kind) && (structure != node.structure || node.children.size() != places.size()))
   {
      const QScopedValueRollback guard(is_filling, true);
      node.structure = structure;
      arrange(node, elements, places);
   }

   for (size_t i = 0; i < places.size(); i++)
   {
      const ElementData& child = elements[places[i]];

      // Only the tab in front comes with what is inside; the others keep their controls for when they come back.
      if (element.kind != ElementKind::Tabs || child.id == element.value || child.child_count > 0)
      {
         show_element(*node.children[i], elements, places[i]);
      }
   }

   // The height that nothing in a column takes stays below it.
   if (node.rest != nullptr)
   {
      const bool is_filled =
         std::any_of(places.begin(), places.end(), [&elements](size_t place) { return elements[place].fills_height; });
      node.rest->changeSize(0, 0, QSizePolicy::Minimum, is_filled ? QSizePolicy::Fixed : QSizePolicy::Expanding);
      static_cast<ColumnLayout*>(node.body->layout())->fills = is_filled;
      node.body->layout()->invalidate();
   }

   update_node(node, element);

   // What scrolls or is divided takes the height that is left.
   if (is_container(element.kind) || element.fills_height)
   {
      QSizePolicy policy = node.widget->sizePolicy();
      policy.setVerticalPolicy(element.fills_height ? QSizePolicy::Expanding : QSizePolicy::Preferred);
      node.widget->setSizePolicy(policy);
   }

   // A divided space is never higher than the pane that may be lowest, so each pane takes the whole height.
   if (element.kind == ElementKind::Split)
   {
      for (const std::unique_ptr<Node>& child : node.children)
      {
         QSizePolicy policy = child->widget->sizePolicy();
         policy.setVerticalPolicy(QSizePolicy::Expanding);
         child->widget->setSizePolicy(policy);
      }
   }

   if (element.kind == ElementKind::Tabs)
   {
      auto* const tabs = static_cast<QTabWidget*>(node.widget);
      const QScopedValueRollback guard(is_filling, true);

      for (int i = 0; i < tabs->count(); i++)
      {
         const ElementData& child = elements[places[static_cast<size_t>(i)]];
         tabs->setTabText(i, QString(child.label).replace(QLatin1Char('&'), QLatin1String("&&")));
         tabs->setTabToolTip(i, child.tip);

         if (child.id == element.value)
         {
            tabs->setCurrentIndex(i);
         }
      }
   }

   return next;
}

void FormView::show_form(const ::rust::Vec<ElementData>& elements)
{
   if (elements.empty())
   {
      return;
   }

   if (root == nullptr || root->id != elements[0].id)
   {
      if (root != nullptr)
      {
         delete root->widget;
         nodes.clear();
      }

      root = make_node(elements[0]);
      root->has_margins = is_live;
      nodes.insert(root->id, root.get());
      layout()->addWidget(root->widget);
   }

   show_element(*root, elements, 0);

   if (is_native)
   {
      line_up_page(*root);
   }
}

void FormView::update_values(const ::rust::Vec<ElementData>& elements)
{
   for (const ElementData& element : elements)
   {
      if (Node* const node = nodes.value(element.id); node != nullptr)
      {
         update_node(*node, element);
      }
   }

   // What the mouse is over shows on the canvases too.
   for (Node* const node : std::as_const(nodes))
   {
      if (node->kind == ElementKind::Canvas && node->widget->isVisible())
      {
         static_cast<CanvasWidget*>(node->widget)->refresh();
      }
   }
}

void FormView::commit()
{
   const QWidget* const focused = focusWidget();
   const auto edited = std::find_if(nodes.cbegin(), nodes.cend(), [focused](const Node* node)
   {
      return node->read && node->kind != ElementKind::Rows &&
             (node->widget == focused || (focused != nullptr && node->widget->isAncestorOf(focused)));
   });

   if (edited != nodes.cend())
   {
      const Node& node = **edited;
      send(node.id, node.read());
   }
}

::rust::Vec<Named> FormView::values() const
{
   ::rust::Vec<Named> found;

   for (const Node* const node : nodes)
   {
      if (node->read)
      {
         found.push_back(Named{node->id, node->read()});
      }
   }

   return found;
}

} // namespace lapis
