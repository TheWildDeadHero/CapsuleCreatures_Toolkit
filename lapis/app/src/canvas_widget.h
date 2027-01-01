/// @file
/// Shows a canvas of the core.

#pragma once

#include "studio_bridge/src/lib.cxxqt.h"

#include <QAbstractScrollArea>
#include <QImage>

namespace lapis
{

/// Draws one of the core's canvases and passes the mouse on. Only the visible part is drawn, and the scroll bars work
/// at any time, also during a drag. What a
/// drag carries out of it can be dropped on the page's other canvases.
class CanvasWidget : public QAbstractScrollArea
{
   Q_OBJECT

public:
   /// @param studio  the window's state
   /// @param id      the canvas's name on its page
   /// @param grows   whether it takes the room that is left and scrolls; else it is as large as its picture
   /// @param parent  parent widget
   CanvasWidget(Studio& studio, QString id, bool grows, QWidget* parent);

   /// Draws again what changed since the last call.
   void refresh();

   QSize sizeHint() const override;
   QSize minimumSizeHint() const override;

protected:
   void paintEvent(QPaintEvent* event) override;
   void resizeEvent(QResizeEvent* event) override;
   void scrollContentsBy(int dx, int dy) override;
   void mousePressEvent(QMouseEvent* event) override;
   void mouseMoveEvent(QMouseEvent* event) override;
   void mouseReleaseEvent(QMouseEvent* event) override;
   void mouseDoubleClickEvent(QMouseEvent* event) override;
   void keyPressEvent(QKeyEvent* event) override;
   void dragEnterEvent(QDragEnterEvent* event) override;
   void dragMoveEvent(QDragMoveEvent* event) override;
   void dragLeaveEvent(QDragLeaveEvent* event) override;
   void dropEvent(QDropEvent* event) override;
   void wheelEvent(QWheelEvent* event) override;
   void focusOutEvent(QFocusEvent* event) override;
   bool viewportEvent(QEvent* event) override;

   /// Brings into view what the page asks for.
   void show_wanted();

private:
   /// Reads the canvas's size again and sets the scroll bars.
   void resize_content();

   /// Starts a drag to another canvas if the core has something to carry.
   void carry();

   /// Reads the sheet again if it changed.
   void load_sheet();

   /// The canvas's place of the viewport's top-left corner.
   QPoint origin() const;

   Studio& studio;
   const QString id;
   const bool grows;
   QSize content;
   QImage sheet;
   quint64 sheet_revision = 0;
   bool is_dragging = false;
};

} // namespace lapis
