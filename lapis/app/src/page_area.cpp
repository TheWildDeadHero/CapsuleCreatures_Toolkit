#include "page_area.h"

#include <QHash>
#include <QIcon>

namespace lapis
{

QIcon page_icon(const QString& page)
{
   static const QHash<QString, QString> names{
      {QStringLiteral("world"), QStringLiteral("map-flat")},
      {QStringLiteral("assets"), QStringLiteral("folder-pictures")},
      {QStringLiteral("scripts"), QStringLiteral("text-x-script")},
      {QStringLiteral("battle"), QStringLiteral("applications-games")},
      {QStringLiteral("project"), QStringLiteral("configure")},
      {QStringLiteral("build"), QStringLiteral("run-build")},
      {QStringLiteral("audio"), QStringLiteral("folder-music")},
      {QStringLiteral("bestiary"), QStringLiteral("view-list-details")},
   };
   return QIcon::fromTheme(names.value(page, QStringLiteral("document-edit")));
}

} // namespace lapis
