#include "canvas_widget.h"

#include "row_list.h"

#include <QDrag>
#include <QDragEnterEvent>
#include <QEvent>
#include <QKeyEvent>
#include <QMimeData>
#include <QMouseEvent>
#include <QPaintEvent>
#include <QPainter>
#include <QScrollArea>
#include <QScrollBar>

#include <algorithm>
#include <cmath>
#include <utility>

namespace lapis
{

namespace
{

/// Behind the picture: the Python editor's color.
constexpr QRgb BACKGROUND = 0xFF1E1E24;

/// Smallest size of a canvas that scrolls, pixels.
constexpr QSize SMALLEST(160, 120);

/// Width of frames, pixels.
constexpr int FRAME_WIDTH = 2;

/// Height of texts, pixels.
constexpr int TEXT_SIZE = 11;

/// Pixels a scroll bar's arrow moves the view by.
constexpr int SINGLE_STEP = 32;

/// Divides a length in the middle.
constexpr double HALF = 0.5;

/// The kind of data a drag between canvases has; the core knows what it carries.
const QString CARRIED = QStringLiteral("application/x-lapis-canvas");

/// Place of the carried picture beside the pointer, pixels.
constexpr QPoint CARRY_OFFSET(-12, -12);

/// A key as the core names it: "Left", "Delete" or "Ctrl+C".
QString key_name(const QKeyEvent& event)
{
   static const QHash<int, QString> names{
      {Qt::Key_Delete, QStringLiteral("Delete")},       {Qt::Key_Escape, QStringLiteral("Escape")},
      {Qt::Key_PageUp, QStringLiteral("PageUp")},       {Qt::Key_PageDown, QStringLiteral("PageDown")},
      {Qt::Key_Enter, QStringLiteral("Return")},
   };
   const Qt::KeyboardModifiers held = event.modifiers();
   QString name;
   name += held.testFlag(Qt::ControlModifier) ? QStringLiteral("Ctrl+") : QString();
   name += held.testFlag(Qt::AltModifier) ? QStringLiteral("Alt+") : QString();
   name += held.testFlag(Qt::ShiftModifier) ? QStringLiteral("Shift+") : QString();
   const QString plain = QKeySequence(event.key()).toString(QKeySequence::PortableText);
   return name + names.value(event.key(), plain);
}

QRectF rect_of(const Area& area)
{
   return {area.x, area.y, area.w, area.h};
}

/// Draws one thing.
void draw_one(QPainter& painter, const DrawData& draw, const QImage& sheet)
{
   const QRectF at = rect_of(draw.at);
   const QColor color = QColor::fromRgba(draw.paint);

   switch (draw.shape)
   {
   case DrawShape::Fill:
      painter.fillRect(at, color);
      break;

   case DrawShape::Picture:
      painter.setOpacity(draw.opacity);
      painter.drawImage(at, sheet, rect_of(draw.source));
      painter.setOpacity(1);
      break;

   case DrawShape::Line:
      painter.setPen(QPen(color, 1));
      painter.drawLine(at.topLeft(), at.topLeft() + QPointF(at.width(), at.height()));
      break;

   case DrawShape::Frame:
      painter.setPen(QPen(color, FRAME_WIDTH, Qt::SolidLine, Qt::SquareCap, Qt::MiterJoin));
      painter.drawRect(at);
      break;

   case DrawShape::Dashes:
      painter.setPen(QPen(color, FRAME_WIDTH, Qt::DashLine));
      painter.drawRect(at);
      break;

   case DrawShape::Text:
   {
      QFont font = painter.font();
      font.setPixelSize(draw.at.h > 0 ? qRound(draw.at.h) : TEXT_SIZE);
      painter.setFont(font);
      painter.setPen(color);
      painter.drawText(at.topLeft() + QPointF(0, painter.fontMetrics().ascent()), draw.text);
      break;
   }
   }
}

} // namespace

CanvasWidget::CanvasWidget(Studio& studio, QString id, bool grows, QWidget* parent)
   : QAbstractScrollArea(parent), studio(studio), id(std::move(id)), grows(grows)
{
   setSizePolicy(grows ? QSizePolicy::Expanding : QSizePolicy::Fixed,
                 grows ? QSizePolicy::Expanding : QSizePolicy::Fixed);
   setFocusPolicy(Qt::StrongFocus);
   setAcceptDrops(true);
   viewport()->setMouseTracking(true);
   viewport()->setAttribute(Qt::WA_OpaquePaintEvent);
   viewport()->setContextMenuPolicy(Qt::PreventContextMenu);
   setContextMenuPolicy(Qt::PreventContextMenu);
   horizontalScrollBar()->setSingleStep(SINGLE_STEP);
   verticalScrollBar()->setSingleStep(SINGLE_STEP);

   if (!grows)
   {
      setFrameShape(QFrame::NoFrame);
      setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
      setVerticalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
   }

   resize_content();
}

QSize CanvasWidget::sizeHint() const
{
   return grows ? SMALLEST : content;
}

QSize CanvasWidget::minimumSizeHint() const
{
   return sizeHint();
}

QPoint CanvasWidget::origin() const
{
   return {horizontalScrollBar()->value(), verticalScrollBar()->value()};
}

void CanvasWidget::load_sheet()
{
   const quint64 revision = studio.sheet_revision(id);

   if (revision == sheet_revision && !sheet.isNull())
   {
      return;
   }

   sheet_revision = revision;
   sheet = image_of(studio.sheet(id));
}

void CanvasWidget::resize_content()
{
   const QSize view = viewport()->size();
   const Area size = studio.canvas_size(id, view.width());
   const QSize wanted(static_cast<int>(std::ceil(size.w)), static_cast<int>(std::ceil(size.h)));

   if (wanted != content)
   {
      content = wanted;
      updateGeometry();
   }

   horizontalScrollBar()->setRange(0, std::max(0, content.width() - view.width()));
   horizontalScrollBar()->setPageStep(view.width());
   verticalScrollBar()->setRange(0, std::max(0, content.height() - view.height()));
   verticalScrollBar()->setPageStep(view.height());
}

void CanvasWidget::refresh()
{
   const ScrollData scroll = studio.take_scroll(id);
   const QPoint old = origin();
   const QSize old_content = content;
   resize_content();
   const QPointF middle(viewport()->width() * HALF, viewport()->height() * HALF);
   QPointF wanted(old);

   if (scroll.kind == ScrollKind::By)
   {
      wanted += QPointF(scroll.x, scroll.y);
   }
   else if (scroll.kind == ScrollKind::Scale)
   {
      wanted = (wanted + middle) * scroll.x - middle;
   }

   horizontalScrollBar()->setValue(qRound(wanted.x()));
   verticalScrollBar()->setValue(qRound(wanted.y()));
   show_wanted();
   const Area damage = studio.take_damage(id);

   if (content != old_content || origin() != old)
   {
      viewport()->update();
   }
   else if (damage.w > 0)
   {
      viewport()->update(rect_of(damage).translated(-QPointF(origin())).toAlignedRect());
   }
}

void CanvasWidget::show_wanted()
{
   const Area area = studio.take_wanted(id);

   if (area.w <= 0)
   {
      return;
   }

   // As little as needed; the start of what is larger than the view comes first.
   const auto follow = [](QScrollBar& bar, double start, double length)
   {
      const double last = start + length - bar.pageStep();
      bar.setValue(qRound(std::min(std::max<double>(bar.value(), last), start)));
   };
   follow(*horizontalScrollBar(), area.x, area.w);
   follow(*verticalScrollBar(), area.y, area.h);

   // A canvas that is shown whole is scrolled by what it stands in.
   const QRect inside = rect_of(area).translated(-QPointF(origin())).toAlignedRect() & viewport()->rect();

   for (QWidget* outer = parentWidget(); outer != nullptr && !grows; outer = outer->parentWidget())
   {
      if (auto* const scrolls = qobject_cast<QScrollArea*>(outer); scrolls != nullptr)
      {
         const QPoint middle = viewport()->mapTo(scrolls->widget(), inside.center());
         scrolls->ensureVisible(middle.x(), middle.y(), inside.width(), inside.height());
      }
   }
}

void CanvasWidget::paintEvent(QPaintEvent* event)
{
   load_sheet();
   QPainter painter(viewport());
   painter.fillRect(event->rect(), palette().window());
   painter.translate(-origin());

   // Whole canvas pixels, so that neighbouring repaints meet without a seam.
   const QRect wanted = event->rect().translated(origin()) & QRect(QPoint(0, 0), content);

   if (wanted.isEmpty())
   {
      return;
   }

   const Area region{static_cast<double>(wanted.x()), static_cast<double>(wanted.y()),
                     static_cast<double>(wanted.width()), static_cast<double>(wanted.height())};

   painter.fillRect(wanted, QColor::fromRgb(BACKGROUND));

   for (const DrawData& draw : studio.draw(id, region))
   {
      draw_one(painter, draw, sheet);
   }
}

void CanvasWidget::resizeEvent(QResizeEvent* event)
{
   QAbstractScrollArea::resizeEvent(event);
   resize_content();
   viewport()->update();
}

void CanvasWidget::scrollContentsBy(int /*dx*/, int /*dy*/)
{
   viewport()->update();
}

void CanvasWidget::mousePressEvent(QMouseEvent* event)
{
   const bool is_left = event->button() == Qt::LeftButton;

   if (!is_left && event->button() != Qt::RightButton)
   {
      return;
   }

   is_dragging = true;
   setFocus(Qt::MouseFocusReason);
   const QPointF at = event->position() + QPointF(origin());
   studio.hold_shift(id, event->modifiers().testFlag(Qt::ShiftModifier));
   studio.point(id, is_left ? PointerAction::PressLeft : PointerAction::PressRight, at.x(), at.y());
}

void CanvasWidget::mouseDoubleClickEvent(QMouseEvent* event)
{
   // The second press comes as a press too: a fast stroke paints like a slow one.
   mousePressEvent(event);

   if (event->button() == Qt::LeftButton)
   {
      const QPointF at = event->position() + QPointF(origin());
      studio.point(id, PointerAction::Double, at.x(), at.y());
   }
}

void CanvasWidget::mouseMoveEvent(QMouseEvent* event)
{
   if (is_dragging && event->buttons() == Qt::LeftButton && !viewport()->rect().contains(event->position().toPoint()))
   {
      carry();

      if (!is_dragging)
      {
         return;
      }
   }

   const QPointF at = event->position() + QPointF(origin());
   studio.point(id, PointerAction::Move, at.x(), at.y());
}

void CanvasWidget::mouseReleaseEvent(QMouseEvent* event)
{
   if (is_dragging && event->buttons() == Qt::NoButton)
   {
      is_dragging = false;
      studio.point(id, PointerAction::Release, 0, 0);
   }
}

void CanvasWidget::carry()
{
   const SheetData picture = studio.carried(id);

   if (picture.w <= 0)
   {
      return;
   }

   is_dragging = false;
   auto* const data = new QMimeData;
   data->setData(CARRIED, {});
   auto* const drag = new QDrag(this);
   drag->setMimeData(data);
   drag->setPixmap(QPixmap::fromImage(image_of(picture)));
   drag->setHotSpot(CARRY_OFFSET);
   drag->exec(Qt::CopyAction);
}

void CanvasWidget::dragEnterEvent(QDragEnterEvent* event)
{
   if (event->source() != nullptr && event->mimeData()->hasFormat(CARRIED))
   {
      event->acceptProposedAction();
   }
}

void CanvasWidget::dragMoveEvent(QDragMoveEvent* event)
{
   const QPointF at = event->position() + QPointF(origin());
   event->setAccepted(studio.carry_over(id, at.x(), at.y()));
}

void CanvasWidget::dragLeaveEvent(QDragLeaveEvent* event)
{
   event->accept();
   studio.carry_away(id);
}

void CanvasWidget::dropEvent(QDropEvent* event)
{
   event->acceptProposedAction();
   const QPointF at = event->position() + QPointF(origin());
   studio.drop_carried(id, at.x(), at.y());
}

void CanvasWidget::keyPressEvent(QKeyEvent* event)
{
   if (studio.key(id, key_name(*event)))
   {
      event->accept();
      return;
   }

   QAbstractScrollArea::keyPressEvent(event);
}

void CanvasWidget::wheelEvent(QWheelEvent* event)
{
   // The wheel scrolls; with Ctrl it zooms.
   if (!event->modifiers().testFlag(Qt::ControlModifier))
   {
      QAbstractScrollArea::wheelEvent(event);
      return;
   }

   event->accept();
   const int turned = event->angleDelta().y();

   if (turned != 0)
   {
      studio.zoom(id, turned > 0 ? 1 : -1);
   }
}

void CanvasWidget::focusOutEvent(QFocusEvent* event)
{
   QAbstractScrollArea::focusOutEvent(event);

   // Another window came up during a drag: nothing is painted.
   if (is_dragging && event->reason() == Qt::ActiveWindowFocusReason)
   {
      is_dragging = false;
      studio.point(id, PointerAction::Cancel, 0, 0);
   }
}

bool CanvasWidget::viewportEvent(QEvent* event)
{
   if (event->type() == QEvent::Leave && !is_dragging)
   {
      studio.point(id, PointerAction::Leave, 0, 0);
   }

   return QAbstractScrollArea::viewportEvent(event);
}

} // namespace lapis
