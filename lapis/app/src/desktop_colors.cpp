#include "desktop_colors.h"

#include <KColorSchemeManager>
#include <KConfigGroup>
#include <KSharedConfig>
#include <kcolorscheme_version.h>

#include <QCoreApplication>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>

namespace lapis
{

namespace
{

/// Where the desktop portal tells what the user prefers.
const QString PORTAL = QStringLiteral("org.freedesktop.portal.Desktop");
const QString PORTAL_PATH = QStringLiteral("/org/freedesktop/portal/desktop");
const QString PORTAL_SETTINGS = QStringLiteral("org.freedesktop.portal.Settings");
const QString APPEARANCE = QStringLiteral("org.freedesktop.appearance");
const QString COLOR_SCHEME = QStringLiteral("color-scheme");

/// The portal's number for dark.
constexpr uint DARK = 1;

/// Milliseconds the portal has to answer.
constexpr int PATIENCE = 2000;

/// The name of the scheme for a desktop that only tells that it is dark.
const QString DARK_SCHEME = QStringLiteral("BreezeDark");

/// Set once a scheme is in use: by Plasma's integration, or by the manager.
constexpr const char* IN_USE = "KDE_COLOR_SCHEME_PATH";

/// Whether the application has a scheme of its own in its settings.
bool has_own_scheme()
{
   const KConfigGroup own(KSharedConfig::openConfig(QString(), KConfig::NoGlobals), QStringLiteral("UiSettings"));
   return !own.readEntry("ColorScheme", QString()).isEmpty();
}

KColorSchemeManager* make_manager([[maybe_unused]] QObject* parent)
{
#if KCOLORSCHEME_VERSION >= QT_VERSION_CHECK(6, 6, 0)
   return KColorSchemeManager::instance();
#else
   return new KColorSchemeManager(parent);
#endif
}

} // namespace

DesktopColors::DesktopColors(QObject* parent)
   : QObject(parent), is_served(has_own_scheme() || QCoreApplication::instance()->property(IN_USE).isValid()),
     manager(make_manager(this))
{
   if (is_served)
   {
      return;
   }

   // What the desktop wants is not this application's own choice.
   manager->setAutosaveChanges(false);
   settings = KConfigWatcher::create(KSharedConfig::openConfig(QStringLiteral("kdeglobals")));
   connect(settings.get(), &KConfigWatcher::configChanged, this, [this] { apply(); });
   apply();

   QDBusConnection bus = QDBusConnection::sessionBus();
   bus.connect(PORTAL, PORTAL_PATH, PORTAL_SETTINGS, QStringLiteral("SettingChanged"), this,
               SLOT(take_setting(QString, QString, QDBusVariant)));
   QDBusMessage question = QDBusMessage::createMethodCall(PORTAL, PORTAL_PATH, PORTAL_SETTINGS, QStringLiteral("Read"));
   question << APPEARANCE << COLOR_SCHEME;
   auto* const answer = new QDBusPendingCallWatcher(bus.asyncCall(question, PATIENCE), this);
   connect(answer, &QDBusPendingCallWatcher::finished, this, [this, answer]
   {
      if (const QDBusPendingReply<QDBusVariant> reply = *answer; reply.isValid())
      {
         take_setting(APPEARANCE, COLOR_SCHEME, reply.value());
      }

      answer->deleteLater();
   });
}

void DesktopColors::take_setting(const QString& group, const QString& key, const QDBusVariant& value)
{
   if (group != APPEARANCE || key != COLOR_SCHEME)
   {
      return;
   }

   // Old portals put the value into another one.
   QVariant wanted = value.variant();

   if (wanted.canConvert<QDBusVariant>())
   {
      wanted = wanted.value<QDBusVariant>().variant();
   }

   is_dark = wanted.toUInt() == DARK;
   apply();
}

void DesktopColors::apply()
{
   const KConfigGroup general(settings->config(), QStringLiteral("General"));
   const QString named = general.readEntry("ColorScheme", QString());
   const bool is_plasma = qEnvironmentVariable("XDG_CURRENT_DESKTOP").contains(QLatin1String("KDE"));
   const QString wanted = is_plasma && !named.isEmpty() ? named : is_dark ? DARK_SCHEME : QString();

   if (wanted != manager->activeSchemeId())
   {
      // Without a name the manager goes back to the usual colors.
#if KCOLORSCHEME_VERSION >= QT_VERSION_CHECK(6, 19, 0)
      manager->activateSchemeId(wanted);
#else
      manager->activateScheme(wanted.isEmpty() ? QModelIndex() : manager->indexForSchemeId(wanted));
#endif
   }
}

} // namespace lapis
