/// @file
/// The pages as Plasma's own applications would show them.

#pragma once

#include "page_area.h"

#include <QHash>

class QStackedWidget;

namespace lapis
{

class PlaceView;

/// Shows the place in front. The places that were shown before are kept, with their scroll positions and selections.
class NativeView : public PageArea
{
   Q_OBJECT

public:
   /// @param studio  the window's state, with a game open
   /// @param parent  parent widget
   NativeView(Studio& studio, QWidget* parent);

   void show_pages() override;
   void commit() override;
   void follow_mouse(const ::rust::Vec<ElementData>& elements) override;

   /// The place in front.
   PlaceView* front() const;

   /// Help about the place in front; empty where there is none.
   QString help() const;

private:
   Studio& studio;
   QStackedWidget* const stack;
   QHash<QString, PlaceView*> places;
   QString help_text;
};

} // namespace lapis
