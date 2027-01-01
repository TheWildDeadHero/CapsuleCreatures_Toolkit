/// @file
/// One place of a game in the Plasma view: its tools, its panels and what is edited.

#pragma once

#include "studio_bridge/src/lib.cxxqt.h"

#include <QHash>
#include <QWidget>

class QDockWidget;
class QMainWindow;

namespace lapis
{

class FormView;

/// Shows a page that was taken apart. The user can move and close its panels; each place remembers where they are.
class PlaceView : public QWidget
{
   Q_OBJECT

public:
   /// @param studio  the window's state
   /// @param place   the place's name
   /// @param parent  parent widget
   PlaceView(Studio& studio, const QString& place, QWidget* parent);

   /// Keeps the places of the panels.
   ~PlaceView() override;

   /// Shows the page.
   void show_layout(const LayoutData& layout);

   /// Gives the page what the user typed into a field and did not leave yet.
   void commit();

   /// Shows new values of some elements.
   void update_values(const ::rust::Vec<ElementData>& elements);

   /// The panels, in the order the page gives them.
   QList<QDockWidget*> panels() const;

   /// Puts the panels back to where they were at first, and shows them all.
   void reset_panels();

private:
   /// A panel with its form.
   struct Panel
   {
      QString id;
      PaneDock dock;
      int width;
      QDockWidget* widget;
      FormView* form;
   };

   /// Makes the panels.
   void build_panels(const ::rust::Vec<PaneData>& panes);

   /// Puts the panels to their first places.
   void place_panels();

   /// Keeps where the panels are.
   void save_panels() const;

   /// Makes a form in the desktop's own layout.
   FormView* make_form(QWidget* parent) const;

   Studio& studio;
   const QString place;
   QWidget* const strip;
   FormView* const tools;
   QMainWindow* const inside;
   FormView* main = nullptr;
   FormView* foot = nullptr;
   std::vector<Panel> known;
};

} // namespace lapis
