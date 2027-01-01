#include "desktop_colors.h"
#include "main_window.h"

#include <KAboutData>
#include <KIconTheme>
#include <KLocalizedString>

#include <QApplication>
#include <QFileInfo>
#include <QIcon>
#include <QTextStream>

#include <algorithm>
#include <utility>

int main(int argc, char** argv)
{
   // Breeze icons also outside a Plasma session.
   KIconTheme::initTheme();
   const QApplication application(argc, argv);
   KLocalizedString::setApplicationDomain(TRANSLATION_DOMAIN);

   KAboutData about(QStringLiteral("projectlapis"), i18n("CapsuleCreatures Studio"),
                    QStringLiteral(LAPIS_VERSION), i18n("Edits CapsuleCreatures games"), KAboutLicense::MPL_V2);
   about.setDesktopFileName(QStringLiteral("org.capsulecreatures.lapis"));
   KAboutData::setApplicationData(about);
   QApplication::setWindowIcon(QIcon::fromTheme(QStringLiteral("applications-development")));

   // Dark or light as the desktop, also outside a Plasma session.
   const lapis::DesktopColors colors(nullptr);

   // Qt took the words that are its own.
   const QStringList arguments = QApplication::arguments();
   const QString program = QFileInfo(arguments.value(0)).fileName();
   ::rust::Vec<lapis::Line> words;

   for (const QString& word : arguments.sliced(std::min<qsizetype>(1, arguments.size())))
   {
      words.push_back(lapis::Line{word});
   }

   if (const lapis::LaunchData launch = lapis::read_launch(program, words); !launch.shows_window)
   {
      QTextStream(launch.status == 0 ? stdout : stderr) << launch.text << Qt::endl;
      return launch.status;
   }

   // A KDE main window deletes itself when it closes.
   auto* const window = new lapis::MainWindow;
   window->show();
   window->launch(program, std::move(words));

   return QApplication::exec();
}
