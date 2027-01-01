/// @file
/// A list, tree or table of the core's rows.

#pragma once

#include "studio_bridge/src/lib.cxxqt.h"

#include <QIcon>
#include <QTreeWidget>

namespace lapis
{

class CellDelegate;

/// Fills a menu from the core's entries.
/// @param menu     the menu
/// @param entries  every entry followed by those of its submenu
/// @param chosen   called with the id of the entry the user chose
void fill_menu(QMenu& menu, const ::rust::Vec<MenuData>& entries, const std::function<void(const QString&)>& chosen);

/// Turns RGBA pixels into an image of its own.
QImage image_of(const SheetData& data);

/// Shows an element's rows and passes on what the user does with them.
class RowList : public QTreeWidget
{
   Q_OBJECT

public:
   /// @param studio  the window's state
   /// @param id      the element's name on its page
   /// @param parent  parent widget
   RowList(Studio& studio, QString id, QWidget* parent);

   /// Shows an element's rows. Items stay as they are where only their texts changed; the scroll bars never move.
   void show_rows(const ElementData& element);

   /// The chosen row's key, or the chosen rows' where several can be chosen.
   QString value() const;

   QSize sizeHint() const override;

   /// Sets what can be done to the list: each is the press of a button of the page.
   void set_actions(const ::rust::Vec<MenuData>& wanted);

   /// The keys that do an action while the list has the focus; none for most roles.
   static QKeySequence keys_of(ActionRole role);

protected:
   bool event(QEvent* event) override;
   void changeEvent(QEvent* event) override;
   void contextMenuEvent(QContextMenuEvent* event) override;
   void dropEvent(QDropEvent* event) override;
   void keyPressEvent(QKeyEvent* event) override;
   bool viewportEvent(QEvent* event) override;

private:
   /// Makes the items anew.
   void build(const ElementData& element);

   /// Shows a row's cells.
   void fill_item(QTreeWidgetItem& item, const RowData& row, const ElementData& element);

   /// The icon in front of a row's first text.
   QIcon icon_of(const RowData& row);

   /// Chooses the element's rows.
   void choose(const ElementData& element);

   /// Gives the columns widths that fit what is in them.
   void fit_columns();

   /// The user changed a cell.
   void cell_changed(QTreeWidgetItem* item, int column);

   /// The action that keys stand for, if it can be done now.
   const MenuData* action_of(const QKeyEvent& keys) const;

   /// Adds the actions to a context menu, but for those that the page's own entries name.
   void add_actions(QMenu& menu, const QString& row);

   static QString key_of(const QTreeWidgetItem* item);

   Studio& studio;
   const QString id;
   CellDelegate* const delegate;
   QStringList structure;
   QStringList titles;

   /// What can be done to the list.
   ::rust::Vec<MenuData> actions;

   /// True until an element is shown the first time.
   bool is_empty = true;
   QHash<QString, QTreeWidgetItem*> items;

   /// The rows and columns shown last.
   ::rust::Vec<RowData> shown;
   ::rust::Vec<ColumnData> shown_columns;

   /// Whether the items can look different from the rows shown last: the user opened one or changed a cell.
   bool is_touched = false;

   /// The icons of the pictures shown, by their names.
   QHash<quint64, QIcon> pictures;
   quint64 revealed = 0;

   /// Whether rows are below others, and whether they can be dropped between others.
   bool is_tree = false;
   bool drops_between = false;

   /// The value that the page gave last.
   QString chosen_value;

   /// True while the items are being filled: their signals are not the user's.
   bool is_filling = false;
};

} // namespace lapis
