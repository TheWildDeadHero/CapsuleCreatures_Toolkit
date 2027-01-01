/// @file
/// The sidebar of the Plasma view: every place of the game, to find and to go to.

#pragma once

#include "studio_bridge/src/lib.cxxqt.h"

#include <QHash>
#include <QStringList>
#include <QWidget>

class QLineEdit;
class QTreeWidget;
class QTreeWidgetItem;

namespace lapis
{

/// Lists the pages and the parts of each below it, with a field that filters them.
class Navigation : public QWidget
{
   Q_OBJECT

public:
   /// @param studio  the window's state
   /// @param parent  parent widget
   Navigation(Studio& studio, QWidget* parent);

   /// Shows the places and the one in front.
   void show_places();

   /// Puts the cursor into the filter.
   void start_filter();

   QSize sizeHint() const override;

protected:
   bool eventFilter(QObject* watched, QEvent* event) override;

private:
   /// Makes the entries.
   void build(const ::rust::Vec<PlaceData>& places);

   /// Shows the entries that hold the text of the filter.
   void filter(const QString& text);

   /// The entry Return goes to: the one with this title, else one that begins with it, else the first that is left.
   [[nodiscard]] QTreeWidgetItem* best_match(const QString& text) const;

   /// Scrolls to the place in front.
   void reveal_front();

   /// Goes to an entry's place.
   void go_to(const QTreeWidgetItem* item);

   Studio& studio;
   QLineEdit* const search;
   QTreeWidget* const tree;
   QStringList structure;
   QHash<QString, QTreeWidgetItem*> items;

   /// The pages that were open before something was filtered.
   QStringList open_pages;
   bool is_filtered = false;

   /// The place shown last.
   QString front;

   /// True while the entries are being filled: their signals are not the user's.
   bool is_filling = false;
};

} // namespace lapis
