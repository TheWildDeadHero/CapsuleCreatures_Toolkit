/// @file
/// Plays the core's sounds.

#pragma once

#include "studio_bridge/src/lib.cxxqt.h"

#include <QAudioFormat>
#include <QBuffer>
#include <QObject>

#include <functional>
#include <memory>

class QAudioSink;

namespace lapis
{

/// Plays one sound at a time on the desktop's output.
class SoundPlayer : public QObject
{
public:
   /// @param parent  the object that owns it
   /// @param failed  called with the reason when a sound cannot be played
   SoundPlayer(QObject* parent, std::function<void(const QString&)> failed);
   ~SoundPlayer() override;

   /// Plays a sound instead of what plays now, or stops.
   void change(const SoundData& sound);

private:
   void stop();

   const std::function<void(const QString&)> failed;
   QBuffer samples;
   std::unique_ptr<QAudioSink> sink;
};

} // namespace lapis
