/// @file
/// Tells the core's recorder what the user does and when the window answers.

#pragma once

#include "studio_bridge/src/lib.cxxqt.h"

#include <QObject>
#include <QTimer>

class QWidget;

namespace lapis
{

/// Works while the user records what makes the window wait (Help > Record performance).
class PerformanceWatch : public QObject
{
   Q_OBJECT

public:
   /// @param studio  the window's state
   /// @param window  the window the report is about, which owns this
   PerformanceWatch(Studio& studio, QWidget* window);

   /// Starts or stops with the recording.
   void follow();

   /// Gives the recorder what its report tells about Qt, the screens and the window.
   void note_display() const;

protected:
   bool eventFilter(QObject* watched, QEvent* event) override;

private:
   Studio& studio;
   QWidget* const window;
   QTimer timer;
};

} // namespace lapis
