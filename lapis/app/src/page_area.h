/// @file
/// What shows the pages of an open game.

#pragma once

#include "studio_bridge/src/lib.cxxqt.h"

#include <QWidget>

namespace lapis
{

/// Shows the pages of an open game. Each view of the Studio has its own.
class PageArea : public QWidget
{
   Q_OBJECT

public:
   using QWidget::QWidget;

   /// Shows the page in front, and what there is to go to.
   virtual void show_pages() = 0;

   /// Gives the page in front what the user typed into a field and did not leave yet.
   virtual void commit() = 0;

   /// Shows new values of the elements that follow the mouse.
   virtual void follow_mouse(const ::rust::Vec<ElementData>& elements) = 0;
};

/// The breeze icon of a page.
QIcon page_icon(const QString& page);

} // namespace lapis
