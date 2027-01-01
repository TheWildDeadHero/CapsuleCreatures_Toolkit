/// @file
/// An area that only scrolls up and down.

#pragma once

#include <QEvent>
#include <QScrollArea>
#include <QScrollBar>

namespace lapis
{

/// An area that scrolls up and down only: it is never narrower than what it holds.
class ScrollColumn : public QScrollArea
{
public:
   using QScrollArea::QScrollArea;

   QSize minimumSizeHint() const override
   {
      const int bar = verticalScrollBar()->sizeHint().width();
      const int inside = widget() != nullptr ? widget()->minimumSizeHint().width() : 0;
      return {inside + bar, QScrollArea::minimumSizeHint().height()};
   }

   QSize sizeHint() const override
   {
      return QScrollArea::sizeHint().expandedTo(minimumSizeHint());
   }

protected:
   bool eventFilter(QObject* watched, QEvent* event) override
   {
      if (watched == widget() && event->type() == QEvent::LayoutRequest)
      {
         updateGeometry();
      }

      return QScrollArea::eventFilter(watched, event);
   }
};

} // namespace lapis
