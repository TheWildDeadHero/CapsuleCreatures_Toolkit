/// @file
/// Dark or light as the desktop is.

#pragma once

#include <KConfigWatcher>

#include <QDBusVariant>
#include <QObject>

class KColorSchemeManager;

namespace lapis
{

/// Gives the application the desktop's color scheme, now and when it changes, where nothing else does: in Plasma its
/// own integration does it, and a scheme chosen for this application alone stays. The scheme comes from Plasma's
/// settings, or from the desktop portal's wish for dark or light.
class DesktopColors : public QObject
{
   Q_OBJECT

public:
   explicit DesktopColors(QObject* parent);

private Q_SLOTS:
   /// The portal's setting changed.
   void take_setting(const QString& group, const QString& key, const QDBusVariant& value);

private:
   /// Uses the scheme the desktop asks for.
   void apply();

   /// Whether something else gave the application a scheme before the manager was made: the manager gives one too.
   const bool is_served;
   KColorSchemeManager* const manager;
   KConfigWatcher::Ptr settings;

   /// Whether the portal tells that dark is wanted.
   bool is_dark = false;
};

} // namespace lapis
