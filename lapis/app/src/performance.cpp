#include "performance.h"

#include <kcoreaddons_version.h>

#include <QApplication>
#include <QEvent>
#include <QScreen>
#include <QStyle>
#include <QWidget>

namespace lapis
{

namespace
{

/// Milliseconds between two looks at whether the window answers; the core's TICK_MS.
constexpr int TICK = 10;

/// What the report calls an event of the user; empty for all others.
QString kind_of(const QEvent& event)
{
   switch (event.type())
   {
   case QEvent::MouseButtonPress:
      return QStringLiteral("mouse press");
   case QEvent::MouseButtonRelease:
      return QStringLiteral("mouse release");
   case QEvent::MouseMove:
      return QStringLiteral("mouse move");
   case QEvent::Wheel:
      return QStringLiteral("wheel");
   case QEvent::KeyPress:
      return QStringLiteral("key");
   default:
      return {};
   }
}

} // namespace

PerformanceWatch::PerformanceWatch(Studio& studio, QWidget* window) : QObject(window), studio(studio), window(window)
{
   timer.setTimerType(Qt::PreciseTimer);
   timer.setInterval(TICK);
   connect(&timer, &QTimer::timeout, this, [this] { this->studio.note_tick(); });
}

void PerformanceWatch::follow()
{
   if (const bool records = studio.is_recording(); records != timer.isActive())
   {
      if (records)
      {
         timer.start();
         qApp->installEventFilter(this);
      }
      else
      {
         timer.stop();
         qApp->removeEventFilter(this);
      }
   }
}

void PerformanceWatch::note_display() const
{
   ::rust::Vec<Line> lines;
   const auto add = [&lines](const QString& text) { lines.push_back(Line{text}); };
   add(QStringLiteral("Qt %1, KDE Frameworks %2")
          .arg(QLatin1String(qVersion()), QStringLiteral(KCOREADDONS_VERSION_STRING)));
   add(QStringLiteral("platform plugin: %1; style: %2")
          .arg(QGuiApplication::platformName(), QApplication::style()->name()));

   for (const QScreen* const screen : QGuiApplication::screens())
   {
      const QSize size = screen->size();
      add(QStringLiteral("screen %1: %2x%3 logical, scale %4, %5 Hz")
             .arg(screen->name())
             .arg(size.width())
             .arg(size.height())
             .arg(screen->devicePixelRatio())
             .arg(screen->refreshRate(), 0, 'f', 0));
   }

   add(QStringLiteral("window: %1x%2, scale %3").arg(window->width()).arg(window->height()).arg(window->devicePixelRatioF()));
   studio.note_display(std::move(lines));
}

bool PerformanceWatch::eventFilter(QObject* watched, QEvent* event)
{
   if (const QString kind = kind_of(*event); !kind.isEmpty() && watched->isWidgetType())
   {
      const QString name = watched->objectName();
      const QString type = QString::fromLatin1(watched->metaObject()->className());
      studio.note_input(kind, name.isEmpty() ? type : QStringLiteral("%1 %2").arg(type, name));
   }

   return QObject::eventFilter(watched, event);
}

} // namespace lapis
