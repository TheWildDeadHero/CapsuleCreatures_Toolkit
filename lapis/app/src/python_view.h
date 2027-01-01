/// @file
/// The pages in the Python editor's layout.

#pragma once

#include "page_area.h"

#include <QList>
#include <QStringList>

class KPageWidget;
class KPageWidgetItem;
class QAbstractItemView;

namespace lapis
{

class FormView;

/// Shows the pages beside a list of them, each as the Python editor lays it out.
class PythonView : public PageArea
{
   Q_OBJECT

public:
   /// @param studio  the window's state, with a game open
   /// @param parent  parent widget
   PythonView(Studio& studio, QWidget* parent);

   void show_pages() override;
   void commit() override;
   void follow_mouse(const ::rust::Vec<ElementData>& elements) override;

protected:
   bool eventFilter(QObject* watched, QEvent* event) override;

private:
   /// Shows the pages' titles, with a star where there are unsaved changes, and keeps their tips.
   void show_labels(const ::rust::Vec<PageData>& labels);

   Studio& studio;
   KPageWidget* const pages;
   QAbstractItemView* page_list = nullptr;
   QList<KPageWidgetItem*> items;
   QStringList tips;
   QList<FormView*> forms;
};

} // namespace lapis
