#include "sound_player.h"

#include <KLocalizedString>

#include <QAudioDevice>
#include <QAudioSink>
#include <QMediaDevices>

#include <utility>

namespace lapis
{

namespace
{

/// What a failure of the output is called.
QString text_of(QAudio::Error error)
{
   switch (error)
   {
   case QAudio::OpenError:
      return i18n("The sound output could not be opened");

   case QAudio::IOError:
      return i18n("The sound output stopped taking the sound");

   default:
      return i18n("The sound output failed");
   }
}

} // namespace

SoundPlayer::SoundPlayer(QObject* parent, std::function<void(const QString&)> failed)
   : QObject(parent), failed(std::move(failed))
{
}

SoundPlayer::~SoundPlayer()
{
   stop();
}

void SoundPlayer::stop()
{
   if (sink != nullptr)
   {
      sink->disconnect(this);
      sink->stop();
      sink.reset();
   }

   samples.close();
}

void SoundPlayer::change(const SoundData& sound)
{
   stop();
   const QAudioDevice output = QMediaDevices::defaultAudioOutput();

   if (sound.samples.empty() || sound.rate <= 0)
   {
      return;
   }

   if (output.isNull())
   {
      failed(i18n("No sound output was found"));
      return;
   }

   QAudioFormat format;
   format.setSampleRate(sound.rate);
   format.setChannelCount(sound.channels);
   format.setSampleFormat(QAudioFormat::Int16);
   samples.setData(reinterpret_cast<const char*>(sound.samples.data()),
                   static_cast<qsizetype>(sound.samples.size() * sizeof(sound.samples[0])));
   samples.open(QIODevice::ReadOnly);
   sink = std::make_unique<QAudioSink>(output, format);
   connect(sink.get(), &QAudioSink::stateChanged, this, [this](QAudio::State state)
   {
      // Running dry at the end of the sound is no failure.
      if (const QAudio::Error error = sink != nullptr ? sink->error() : QAudio::NoError;
          state == QAudio::StoppedState && error != QAudio::NoError && error != QAudio::UnderrunError)
      {
         failed(text_of(error));
      }
   });
   sink->start(&samples);
}

} // namespace lapis
