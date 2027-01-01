#include "row_list.h"

#include "cell_delegate.h"
#include "looks.h"
#include "role_icons.h"

#include <QContextMenuEvent>
#include <QDropEvent>
#include <QHeaderView>
#include <QHelpEvent>
#include <QMenu>
#include <QPainter>
#include <QScopedValueRollback>
#include <QScrollBar>
#include <QToolTip>

#include <algorithm>
#include <utility>

namespace lapis
{

namespace
{

constexpr int KEY_ROLE = Qt::UserRole;

/// Whether the page showed a row's check box ticked: tells a click on it from another change of the cell.
constexpr int WAS_CHECKED_ROLE = CHOICE_ROLE + 1;

/// Joins the keys of several chosen rows; the core's KEY_MARK.
constexpr QChar KEY_MARK(0x1E);

/// Fewest and most rows a list makes room for, where it does not take the room that is left.
constexpr int FEWEST_ROWS = 3;
constexpr int MOST_ROWS = 10;

/// Widest a column starts, pixels.
constexpr int WIDEST_COLUMN = 320;

/// Room beside the widest text of a column, pixels.
constexpr int COLUMN_MARGIN = 12;

/// Side of a color swatch, pixels.
constexpr int SWATCH_SIZE = 16;

/// Lightness from which dark text is read better, of 255.
constexpr int LIGHT_FROM = 128;

/// Text on a cell with a color of its own.
constexpr QRgb DARK_TEXT = 0xFF1E1E24;
constexpr QRgb LIGHT_TEXT = 0xFFF4F4F4;

/// Width a list asks for, pixels.
constexpr int WANTED_WIDTH = 200;

/// Adds the entries from one position on.
/// @return the position after them
size_t add_entries(QMenu& menu, const ::rust::Vec<MenuData>& entries, size_t at, size_t count,
                   const std::function<void(const QString&)>& chosen)
{
   for (size_t i = 0; i < count && at < entries.size(); i++)
   {
      const MenuData& entry = entries[at++];

      if (entry.id.isEmpty())
      {
         menu.addSeparator();
      }
      else if (entry.child_count > 0)
      {
         QMenu* const inner = menu.addMenu(entry.label);
         at = add_entries(*inner, entries, at, static_cast<size_t>(entry.child_count), chosen);
      }
      else
      {
         QAction* const action = menu.addAction(entry.label);
         action->setCheckable(entry.has_check);
         action->setChecked(entry.checked);
         action->setEnabled(entry.enabled);
         action->setShortcut(QKeySequence(entry.shortcut));
         action->setToolTip(entry.tip);
         menu.setToolTipsVisible(menu.toolTipsVisible() || !entry.tip.isEmpty());
         QObject::connect(action, &QAction::triggered, &menu, [chosen, id = entry.id] { chosen(id); });
      }
   }

   return at;
}

bool is_true(const QString& value)
{
   return value == QLatin1String("true");
}

/// How a cell is changed: as its row says, or as its column's others.
struct CellForm
{
   CellKind kind = CellKind::Text;
   const ::rust::Vec<Named>* choices = nullptr;

   /// Whether its row says it, not the column.
   bool is_own = false;
};

CellForm form_of(const RowData& row, const ::rust::Vec<ColumnData>& columns, size_t column)
{
   const auto own = std::find_if(row.forms.begin(), row.forms.end(),
                                 [column](const CellFormData& one) { return static_cast<size_t>(one.column) == column; });

   if (own != row.forms.end())
   {
      return {own->kind, &own->choices, true};
   }

   return column < columns.size() ? CellForm{columns[column].kind, &columns[column].choices, false} : CellForm{};
}

/// The text of a cell for the user.
QString text_of(const CellForm& form, const QString& cell)
{
   if (form.kind != CellKind::Choice)
   {
      return cell;
   }

   const auto choice = std::find_if(form.choices->begin(), form.choices->end(),
                                    [&cell](const Named& option) { return option.key == cell; });
   return choice == form.choices->end() ? cell : choice->text;
}

/// Gives a cell the options that only it has; the others' are the delegate's.
void keep_choices(QTreeWidgetItem& item, int column, const CellForm& form)
{
   if (!form.is_own || (form.kind != CellKind::Choice && form.kind != CellKind::Suggest))
   {
      item.setData(column, KEYS_ROLE, QVariant());
      item.setData(column, LABELS_ROLE, QVariant());
      return;
   }

   QStringList keys;
   QStringList labels;

   for (const Named& choice : *form.choices)
   {
      keys.append(choice.key);
      labels.append(choice.text);
   }

   item.setData(column, KEYS_ROLE, keys);
   item.setData(column, LABELS_ROLE, labels);
}

} // namespace

QImage image_of(const SheetData& data)
{
   constexpr int BYTES_PER_PIXEL = 4;

   // The converted copy owns its pixels: the data goes away with the caller.
   return data.w > 0 ? QImage(data.rgba.data(), data.w, data.h, data.w * BYTES_PER_PIXEL, QImage::Format_RGBA8888)
                          .convertToFormat(QImage::Format_ARGB32_Premultiplied)
                     : QImage();
}

void fill_menu(QMenu& menu, const ::rust::Vec<MenuData>& entries, const std::function<void(const QString&)>& chosen)
{
   add_entries(menu, entries, 0, entries.size(), chosen);
}

RowList::RowList(Studio& studio, QString id, QWidget* parent)
   : QTreeWidget(parent), studio(studio), id(std::move(id)), delegate(new CellDelegate(this))
{
   setItemDelegate(delegate);
   setExpandsOnDoubleClick(false);
   setHorizontalScrollMode(ScrollPerPixel);
   setVerticalScrollMode(ScrollPerPixel);
   setEditTriggers(DoubleClicked | SelectedClicked | EditKeyPressed);

   connect(this, &QTreeWidget::itemSelectionChanged, this, [this]
   {
      if (!is_filling && (selectionMode() == ExtendedSelection || !selectedItems().isEmpty()))
      {
         this->studio.set_value(this->id, value());
      }
   });
   connect(this, &QTreeWidget::itemChanged, this, &RowList::cell_changed);
   connect(this, &QTreeWidget::itemDoubleClicked, this, [this](QTreeWidgetItem* item, int column)
   {
      // A cell that can be changed opens its editor instead.
      if (kind_of(indexFromItem(item, column)) != CellKind::Text)
      {
         return;
      }

      if (item->childCount() > 0)
      {
         item->setExpanded(!item->isExpanded());
      }

      this->studio.activate_row(this->id, key_of(item));
   });

   const auto opened = [this](QTreeWidgetItem* item, bool open)
   {
      if (!is_filling)
      {
         is_touched = true;
         this->studio.open_row(this->id, key_of(item), open);
      }
   };
   connect(this, &QTreeWidget::itemExpanded, this, [opened](QTreeWidgetItem* item) { opened(item, true); });
   connect(this, &QTreeWidget::itemCollapsed, this, [opened](QTreeWidgetItem* item) { opened(item, false); });
}

QString RowList::key_of(const QTreeWidgetItem* item)
{
   return item == nullptr ? QString() : item->data(0, KEY_ROLE).toString();
}

QString RowList::value() const
{
   QStringList keys;

   for (const QTreeWidgetItem* const item : selectedItems())
   {
      keys.append(key_of(item));
   }

   // In the order of the rows, not of the clicks.
   if (keys.size() > 1)
   {
      QHash<QString, qsizetype> places;

      for (QTreeWidgetItemIterator at(const_cast<RowList*>(this)); *at != nullptr; ++at)
      {
         places.insert(key_of(*at), places.size());
      }

      std::sort(keys.begin(), keys.end(),
                [&places](const QString& a, const QString& b) { return places.value(a) < places.value(b); });
   }

   return keys.join(KEY_MARK);
}

void RowList::cell_changed(QTreeWidgetItem* item, int column)
{
   if (is_filling)
   {
      return;
   }

   is_touched = true;
   const CellKind kind = kind_of(indexFromItem(item, column));
   const bool is_checked = item->checkState(column) == Qt::Checked;

   if (kind == CellKind::Check)
   {
      studio.edit_cell(id, key_of(item), column, is_checked ? QStringLiteral("true") : QStringLiteral("false"));
   }
   else if (kind == CellKind::Choice)
   {
      studio.edit_cell(id, key_of(item), column, item->data(column, CHOICE_ROLE).toString());
   }
   else if (column == 0 && item->data(0, Qt::CheckStateRole).isValid() &&
            item->data(0, WAS_CHECKED_ROLE).toBool() != is_checked)
   {
      item->setData(0, WAS_CHECKED_ROLE, is_checked);
      studio.check_row(id, key_of(item), is_checked);
   }
   else if (kind == CellKind::Edit || kind == CellKind::Suggest)
   {
      studio.edit_cell(id, key_of(item), column, item->text(column));
   }
}

QSize RowList::sizeHint() const
{
   const int row = std::max(sizeHintForRow(0), fontMetrics().height());
   const int count = std::clamp(static_cast<int>(items.size()), FEWEST_ROWS, MOST_ROWS);
   const int title = isHeaderHidden() ? 0 : header()->sizeHint().height();
   return {WANTED_WIDTH, row * count + title + frameWidth() + frameWidth()};
}

void RowList::build(const ElementData& element)
{
   clear();
   items.clear();

   is_tree =
      std::any_of(element.rows.begin(), element.rows.end(), [](const RowData& row) { return row.is_group; });
   setRootIsDecorated(is_tree);

   // The last item of each depth: the next deeper row goes under it.
   QList<QTreeWidgetItem*> parents;
   QList<QTreeWidgetItem*> tops;

   for (const RowData& row : element.rows)
   {
      parents.resize(std::min<qsizetype>(row.depth, parents.size()));
      auto* const item = parents.isEmpty() ? new QTreeWidgetItem : new QTreeWidgetItem(parents.last());

      if (parents.isEmpty())
      {
         tops.append(item);
      }

      item->setData(0, KEY_ROLE, row.key);
      parents.append(item);
      items.insert(row.key, item);
   }

   addTopLevelItems(tops);
   updateGeometry();
}

QIcon RowList::icon_of(const RowData& row)
{
   if (row.picture != 0)
   {
      auto known = pictures.constFind(row.picture);

      if (known == pictures.constEnd())
      {
         known = pictures.insert(row.picture, QIcon(QPixmap::fromImage(image_of(studio.row_picture(row.picture)))));
      }

      return known.value();
   }

   if (row.has_color)
   {
      QPixmap swatch(SWATCH_SIZE, SWATCH_SIZE);
      swatch.fill(QColor::fromRgba(row.color));
      QPainter painter(&swatch);
      painter.setPen(palette().color(QPalette::Mid));
      painter.drawRect(swatch.rect().adjusted(0, 0, -1, -1));
      return swatch;
   }

   return row.symbol == RowSymbol::Folder ? QIcon::fromTheme(QStringLiteral("folder")) : QIcon();
}

void RowList::fill_item(QTreeWidgetItem& item, const RowData& row, const ElementData& element)
{
   Qt::ItemFlags flags = Qt::ItemIsEnabled | Qt::ItemIsSelectable | Qt::ItemIsDragEnabled;

   // In a plain list a row goes between others only.
   if (is_tree)
   {
      flags |= Qt::ItemIsDropEnabled;
   }

   QFont heavy = font();
   heavy.setBold(true);
   const QVariant text_font = row.is_bold ? QVariant(heavy) : QVariant();
   const auto columns = static_cast<int>(std::max<size_t>(row.cells.size(), 1));

   for (int column = 0; column < columns; column++)
   {
      const auto at = static_cast<size_t>(column);
      const CellForm form = form_of(row, element.columns, at);
      const bool is_out_of_use = form.is_own && form.kind == CellKind::Text;
      const QString cell = at < row.cells.size() ? row.cells[at].text : QString();

      item.setData(column, KIND_ROLE, static_cast<int>(form.kind));
      keep_choices(item, column, form);

      if (form.kind == CellKind::Check)
      {
         item.setText(column, QString());
         item.setCheckState(column, is_true(cell) ? Qt::Checked : Qt::Unchecked);
         flags |= Qt::ItemIsUserCheckable;
      }
      else
      {
         item.setData(column, Qt::CheckStateRole, QVariant());
         item.setText(column, text_of(form, cell));
      }

      if (form.kind == CellKind::Choice)
      {
         item.setData(column, CHOICE_ROLE, cell);
      }

      if (form.kind != CellKind::Text && form.kind != CellKind::Check)
      {
         flags |= Qt::ItemIsEditable;
      }

      const auto shade = std::find_if(row.shades.begin(), row.shades.end(),
                                      [column](const ShadeData& one) { return one.column == column; });
      const bool is_shaded = shade != row.shades.end();
      const QColor behind = is_shaded ? QColor::fromRgba(shade->paint) : QColor();
      const QBrush on_shade(QColor::fromRgb(behind.lightness() >= LIGHT_FROM ? DARK_TEXT : LIGHT_TEXT));
      item.setBackground(column, is_shaded ? QBrush(behind) : QBrush());
      const auto toned = std::find_if(row.cell_tones.begin(), row.cell_tones.end(),
                                      [column](const ToneData& one) { return one.column == column; });
      const QBrush text_color = brush_of(toned != row.cell_tones.end() ? toned->tone : row.tone);
      const auto marked = std::find_if(row.cell_marks.begin(), row.cell_marks.end(),
                                       [column](const CellMarks& one) { return one.column == column; });
      item.setData(column, Qt::FontRole, text_font);
      item.setData(column, MARKS_ROLE,
                   marked != row.cell_marks.end()
                      ? QVariant::fromValue(formats_of(marked->marks, static_cast<int>(cell.size())))
                      : QVariant());
      item.setForeground(column, is_shaded ? on_shade : is_out_of_use ? brush_of(RowTone::Faint) : text_color);
      const auto tip = std::find_if(row.cell_tips.begin(), row.cell_tips.end(),
                                    [column](const TipData& one) { return one.column == column; });
      item.setToolTip(column, tip != row.cell_tips.end() ? tip->text : row.tip);
   }

   if (row.has_check)
   {
      item.setCheckState(0, row.checked ? Qt::Checked : Qt::Unchecked);
      item.setData(0, WAS_CHECKED_ROLE, row.checked);
      flags |= Qt::ItemIsUserCheckable;
   }

   item.setIcon(0, icon_of(row));
   item.setFlags(flags);
   item.setExpanded(row.is_group && row.open);
   item.setChildIndicatorPolicy(row.is_group ? QTreeWidgetItem::ShowIndicator
                                             : QTreeWidgetItem::DontShowIndicatorWhenChildless);
}

void RowList::fit_columns()
{
   for (int column = 0; column + 1 < columnCount(); column++)
   {
      const int wanted = std::max(sizeHintForColumn(column), header()->sectionSizeHint(column));
      setColumnWidth(column, std::min(wanted + COLUMN_MARGIN, WIDEST_COLUMN));
   }
}

void RowList::show_rows(const ElementData& element)
{
   const QScopedValueRollback guard(is_filling, true);
   const QPoint scrolled(horizontalScrollBar()->value(), verticalScrollBar()->value());
   QStringList wanted_titles;
   QStringList wanted;
   wanted.reserve(static_cast<qsizetype>(element.rows.size()));

   for (const ColumnData& column : element.columns)
   {
      wanted_titles.append(column.title);
   }

   for (const RowData& row : element.rows)
   {
      wanted.append(QString::number(row.depth) + QLatin1Char(' ') + row.key);
   }

   delegate->set_columns(element.columns);
   setSelectionMode(element.many ? ExtendedSelection : SingleSelection);
   const bool has_new_titles = is_empty || wanted_titles != titles;
   is_empty = false;

   if (has_new_titles)
   {
      titles = wanted_titles;
      setHeaderHidden(titles.isEmpty());
      setColumnCount(std::max(1, static_cast<int>(titles.size())));
      setHeaderLabels(titles.isEmpty() ? QStringList{QString()} : titles);
      updateGeometry();
   }

   // Every edit comes through here, also from the items' own signals: they are made anew only when they differ.
   const bool was_empty = items.isEmpty();
   const bool is_new = wanted != structure;

   if (is_new)
   {
      structure = wanted;
      build(element);
   }

   const bool can_drag = is_tree || element.drops_between;
   drops_between = element.drops_between;
   setDragDropMode(can_drag ? QAbstractItemView::InternalMove : QAbstractItemView::NoDragDrop);

   for (int column = 0; column < static_cast<int>(element.columns.size()); column++)
   {
      headerItem()->setToolTip(column, element.columns[static_cast<size_t>(column)].tip);
   }

   // A row that is as it was shown keeps its item's looks: filling each of a long list takes long.
   const bool is_known = !is_new && !is_touched && shown.size() == element.rows.size() &&
                         std::equal(shown_columns.begin(), shown_columns.end(), element.columns.begin(),
                                    element.columns.end());

   QSize largest;
   QHash<quint64, QIcon> kept;

   for (size_t at = 0; at < element.rows.size(); at++)
   {
      const RowData& row = element.rows[at];

      if (!is_known || shown[at] != row)
      {
         fill_item(*items.value(row.key), row, element);
      }

      if (row.picture != 0)
      {
         kept.insert(row.picture, pictures.value(row.picture));
      }
   }

   pictures = kept;
   shown = element.rows;
   shown_columns = element.columns;
   is_touched = false;

   for (const QIcon& icon : std::as_const(pictures))
   {
      largest = largest.expandedTo(icon.availableSizes().value(0));
   }

   const QSize small(SWATCH_SIZE, SWATCH_SIZE);

   if (const QSize wanted_icon = largest.isEmpty() ? small : largest.expandedTo(small); wanted_icon != iconSize())
   {
      setIconSize(wanted_icon);
      updateGeometry();
   }

   if (!titles.isEmpty() && (has_new_titles || (was_empty && !items.isEmpty())))
   {
      fit_columns();
   }

   if (is_new)
   {
      horizontalScrollBar()->setValue(scrolled.x());
      verticalScrollBar()->setValue(scrolled.y());
   }

   choose(element);
}

void RowList::choose(const ElementData& element)
{
   const QStringList keys = element.many ? element.value.split(KEY_MARK, Qt::SkipEmptyParts) : QStringList{element.value};
   QTreeWidgetItem* const chosen = items.value(keys.value(0));

   if (element.many)
   {
      if (value() != element.value)
      {
         clearSelection();

         if (chosen != nullptr && !keys.contains(key_of(currentItem())))
         {
            setCurrentItem(chosen);
         }

         for (const QString& key : keys)
         {
            if (QTreeWidgetItem* const item = items.value(key); item != nullptr)
            {
               item->setSelected(true);
            }
         }
      }
   }
   else if (chosen != nullptr && currentItem() != nullptr && hasFocus() && element.value == chosen_value)
   {
      // The page refused the row that the keys went to, such as a heading: they go on from there.
      if (!chosen->isSelected())
      {
         selectionModel()->select(indexFromItem(chosen), QItemSelectionModel::ClearAndSelect | QItemSelectionModel::Rows);
      }
   }
   else if (chosen != currentItem() || (chosen != nullptr && !chosen->isSelected()))
   {
      setCurrentItem(chosen);
   }

   chosen_value = element.value;

   if (element.reveal_request != revealed)
   {
      revealed = element.reveal_request;

      // A line of a log, or what is chosen.
      if (QTreeWidgetItem* const line = topLevelItem(element.reveal_line - 1); line != nullptr)
      {
         scrollToItem(line);
      }
      else if (chosen != nullptr)
      {
         scrollToItem(chosen, PositionAtCenter);
      }
   }
}

void RowList::set_actions(const ::rust::Vec<MenuData>& wanted)
{
   actions = wanted;
}

QKeySequence RowList::keys_of(ActionRole role)
{
   switch (role)
   {
   case ActionRole::Add:
      return Qt::Key_Insert;

   case ActionRole::Duplicate:
      return Qt::CTRL | Qt::Key_D;

   case ActionRole::Rename:
      return Qt::Key_F2;

   case ActionRole::Remove:
      return Qt::Key_Delete;

   case ActionRole::Up:
      return Qt::ALT | Qt::Key_Up;

   case ActionRole::Down:
      return Qt::ALT | Qt::Key_Down;

   default:
      return {};
   }
}

const MenuData* RowList::action_of(const QKeyEvent& keys) const
{
   if (state() == EditingState)
   {
      return nullptr;
   }

   const QKeySequence pressed(keys.keyCombination());
   const auto found = std::find_if(actions.begin(), actions.end(), [&pressed](const MenuData& action)
   {
      return action.enabled && keys_of(action.role) == pressed;
   });
   const bool is_cell_edited = found != actions.end() && found->role == ActionRole::Rename && currentIndex().isValid() &&
                               currentIndex().flags().testFlag(Qt::ItemIsEditable);
   return found == actions.end() || is_cell_edited ? nullptr : &*found;
}

bool RowList::event(QEvent* event)
{
   // While the list has the focus its keys go before the menus'.
   if (event->type() == QEvent::ShortcutOverride && action_of(*static_cast<const QKeyEvent*>(event)) != nullptr)
   {
      event->accept();
      return true;
   }

   return QTreeWidget::event(event);
}

void RowList::keyPressEvent(QKeyEvent* event)
{
   if (const MenuData* const action = action_of(*event); action != nullptr)
   {
      studio.press(QString(action->id));
      event->accept();
      return;
   }

   const bool is_enter = event->key() == Qt::Key_Return || event->key() == Qt::Key_Enter;

   if (is_enter && state() != EditingState && currentItem() != nullptr)
   {
      studio.activate_row(id, key_of(currentItem()));
      event->accept();
      return;
   }

   QTreeWidget::keyPressEvent(event);
}

bool RowList::viewportEvent(QEvent* event)
{
   // What is cut off can be read on hovering.
   if (event->type() == QEvent::ToolTip)
   {
      const auto* const help = static_cast<QHelpEvent*>(event);
      const QModelIndex index = indexAt(help->pos());
      const QString text = index.data().toString();

      if (index.isValid() && index.data(Qt::ToolTipRole).toString().isEmpty() &&
          visualRect(index).width() < sizeHintForIndex(index).width())
      {
         QToolTip::showText(help->globalPos(), text.toHtmlEscaped(), this);
         return true;
      }
   }

   return QTreeWidget::viewportEvent(event);
}

void RowList::changeEvent(QEvent* event)
{
   // The rows' colors are the scheme's.
   is_touched = is_touched || event->type() == QEvent::PaletteChange;
   QTreeWidget::changeEvent(event);
}

void RowList::add_actions(QMenu& menu, const QString& row)
{
   const QList<QAction*> own = menu.actions();
   bool is_first = true;

   for (const MenuData& action : actions)
   {
      // Below the rows there is nothing to change, only to add.
      const bool has_target = !row.isEmpty() || action.role == ActionRole::Add;
      const bool is_known = std::any_of(own.begin(), own.end(),
                                        [&action](const QAction* entry) { return entry->text() == action.label; });

      if (!has_target || is_known)
      {
         continue;
      }

      if (is_first && !own.isEmpty())
      {
         menu.addSeparator();
      }

      is_first = false;
      QAction* const entry = menu.addAction(lapis::icon_of(action.role), action.label);
      entry->setShortcut(keys_of(action.role));
      entry->setEnabled(action.enabled);
      connect(entry, &QAction::triggered, this, [this, id = action.id] { studio.press(id); }, Qt::QueuedConnection);
   }
}

void RowList::contextMenuEvent(QContextMenuEvent* event)
{
   const QString row = key_of(itemAt(event->pos()));
   const ::rust::Vec<MenuData> entries = studio.row_menu(id, row);

   QMenu menu;
   QString chosen;
   fill_menu(menu, entries, [&chosen](const QString& entry) { chosen = entry; });
   add_actions(menu, row);

   if (menu.isEmpty())
   {
      return;
   }

   menu.exec(event->globalPos());

   if (!chosen.isEmpty())
   {
      studio.choose_row_menu(id, row, chosen);
   }
}

void RowList::dropEvent(QDropEvent* event)
{
   // The core moves the row and shows the new list; the view must not move it as well.
   const QString moved = key_of(currentItem());
   const QString onto = key_of(itemAt(event->position().toPoint()));
   const DropIndicatorPosition place = dropIndicatorPosition();
   event->setDropAction(Qt::IgnoreAction);
   event->accept();

   if (drops_between && !onto.isEmpty() && (place == AboveItem || place == BelowItem))
   {
      studio.drop_beside(id, moved, onto, place == BelowItem);
   }
   else
   {
      studio.drop_row(id, moved, onto);
   }
}

} // namespace lapis
