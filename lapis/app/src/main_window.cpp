#include "main_window.h"

#include "ask_dialog.h"
#include "native/desktop_actions.h"
#include "native/native_view.h"
#include "performance.h"
#include "python_view.h"
#include "settings_dialog.h"
#include "sound_player.h"
#include "view_chooser.h"

#include <KAboutData>
#include <KHelpMenu>
#include <KLocalizedString>
#include <KStandardAction>
#include <KTitleWidget>
#include <kxmlgui_version.h>

#include <QAction>
#include <QApplication>
#include <QClipboard>
#include <QCloseEvent>
#include <QComboBox>
#include <QDragEnterEvent>
#include <QDesktopServices>
#include <QDir>
#include <QFileInfo>
#include <QGuiApplication>
#include <QIcon>
#include <QHBoxLayout>
#include <QLabel>
#include <QListWidget>
#include <QMenu>
#include <QMenuBar>
#include <QMimeData>
#include <QPushButton>
#include <QScreen>
#include <QStackedWidget>
#include <QStatusBar>
#include <QToolBar>
#include <QToolButton>
#include <QUrl>
#include <QVBoxLayout>

#include <algorithm>
#include <utility>

namespace lapis
{

namespace
{

/// Size the window opens at the first time, pixels.
constexpr QSize START_SIZE(1440, 900);

/// Milliseconds between two looks at the clock while something moves.
constexpr int TICK = 16;

/// Size of the list of files on the start page, pixels.
constexpr QSize RECENT_SIZE(560, 200);

/// Room between the parts of the start page, pixels.
constexpr int START_SPACING = 12;

/// Before the place of a file in the menu of files opened last.
const QString RECENT = QStringLiteral("file.recent.");

/// The breeze icons of the commands; those with an icon are on the tool bar too, but for Quit.
const QHash<QString, QString>& icons()
{
   static const QHash<QString, QString> names{
      {QStringLiteral("file.new"), QStringLiteral("document-new")},
      {QStringLiteral("file.open"), QStringLiteral("document-open")},
      {QStringLiteral("file.save"), QStringLiteral("document-save-all")},
      {QStringLiteral("file.quit"), QStringLiteral("application-exit")},
      {QStringLiteral("go.back"), QStringLiteral("go-previous")},
      {QStringLiteral("go.forward"), QStringLiteral("go-next")},
      {QStringLiteral("edit.undo"), QStringLiteral("edit-undo")},
      {QStringLiteral("edit.redo"), QStringLiteral("edit-redo")},
      {QStringLiteral("build.start"), QStringLiteral("run-build")},
      {QStringLiteral("build.test"), QStringLiteral("debug-run")},
      {QStringLiteral("build.stop"), QStringLiteral("process-stop")},
   };
   return names;
}

/// Before the names of the build's commands: they have a tool bar of their own.
const QString BUILD = QStringLiteral("build.");

/// What a file is called in a list: its folder, or the game's for a manifest in the game's folder "reference".
QString game_name(const QFileInfo& file)
{
   QDir folder = file.dir();

   if (folder.dirName() == QStringLiteral("reference"))
   {
      folder.cdUp();
   }

   return folder.dirName();
}

/// A line between entries.
QAction* separator(QObject* parent)
{
   auto* const line = new QAction(parent);
   line->setSeparator(true);
   return line;
}

/// Shows an entry's text, state and check mark.
/// @param has_ellipsis  whether a question that follows is told with an ellipsis, as KDE's applications do
void show_entry(QAction& action, const MenuData& entry, bool has_ellipsis)
{
   action.setText(has_ellipsis ? QString(entry.label).replace(QLatin1String("..."), i18n("…")) : entry.label);
   action.setEnabled(entry.enabled);
   action.setCheckable(entry.has_check);
   action.setChecked(entry.checked);
}

const QString QUIT = QStringLiteral("file.quit");
const QString START_BUILD = QStringLiteral("build.start");

/// The settings of the window in each view: the tool bars stand apart.
const QString NATIVE_WINDOW = QStringLiteral("PlasmaWindow");
const QString PYTHON_WINDOW = QStringLiteral("MainWindow");

} // namespace

MainWindow::MainWindow()
   : body(new QStackedWidget(this)), start_page(new QWidget(this)), player(new SoundPlayer(this, [this](const QString& problem) { studio.sound_failed(problem); })),
     performance(new PerformanceWatch(studio, this)),
     tools(new QToolBar(i18n("Main Toolbar"), this)), build_tools(new QToolBar(i18n("Build Toolbar"), this)),
     status(new QLabel(this))
{
   setObjectName(QStringLiteral("MainWindow"));
   setAcceptDrops(true);
   setCentralWidget(body);
   body->addWidget(start_page);
   build_start_page();

   time.start();
   clock.setInterval(TICK);
   connect(&clock, &QTimer::timeout, this, [this] { studio.tick(static_cast<quint64>(time.elapsed())); });

   tools->setObjectName(QStringLiteral("mainToolBar"));
   tools->setToolButtonStyle(Qt::ToolButtonTextBesideIcon);
   addToolBar(tools);
   build_tools->setObjectName(QStringLiteral("buildToolBar"));
   build_tools->setToolButtonStyle(Qt::ToolButtonTextBesideIcon);
   addToolBar(build_tools);
   status->setTextFormat(Qt::PlainText);
   statusBar()->addWidget(status, 1);

   connect(&studio, &Studio::changed, this, &MainWindow::refresh_later);
   connect(&studio, &Studio::hovered, this, [this]
   {
      if (!is_refreshing_later && pages != nullptr)
      {
         pages->follow_mouse(studio.hover_elements());
      }

      take_results();
   });

   resize(START_SIZE.boundedTo(screen()->availableSize()));

   if (const QString chosen = studio.use_chosen_view(); chosen.isEmpty())
   {
      show_welcome();
   }
   else
   {
      use_view(chosen);
      refresh();
   }

   QTimer::singleShot(0, this, [this] { studio.note_shown(); });
}

bool MainWindow::is_native() const
{
   return view == NATIVE_VIEW;
}

void MainWindow::show_welcome()
{
   auto* const welcome = new WelcomePage(body);
   body->addWidget(welcome);
   body->setCurrentWidget(welcome);
   menuBar()->hide();
   tools->hide();
   build_tools->hide();
   statusBar()->hide();
   setWindowTitle(studio.title());

   connect(welcome, &WelcomePage::started, this, [this, welcome](const QString& chosen)
   {
      welcome->deleteLater();
      body->setCurrentWidget(start_page);
      menuBar()->show();
      tools->show();
      statusBar()->show();
      studio.choose_view(chosen);
      use_view(chosen);
      refresh();
      studio.launch(launch_program, std::move(launch_words));
   });
}

void MainWindow::use_view(const QString& chosen)
{
   if (view == chosen)
   {
      return;
   }

   if (!view.isEmpty())
   {
      commit();
      saveAutoSaveSettings();
   }

   view = chosen;
   delete std::exchange(pages, nullptr);
   menuBar()->clear();
   tools->clear();
   actions.clear();
   menu_structure.clear();
   delete std::exchange(desktop, nullptr);

   if (is_native())
   {
      desktop = new DesktopActions(*this, studio);
   }

   setAutoSaveSettings(is_native() ? NATIVE_WINDOW : PYTHON_WINDOW);

   if (opened != 0)
   {
      build_pages();
   }
}

void MainWindow::open_settings()
{
   configure(view, this, [this](const QString& chosen)
   {
      if (chosen != view)
      {
         commit();
         studio.choose_view(chosen);
         use_view(chosen);
         refresh_later();
      }
   });
}

void MainWindow::watch_build()
{
   const ::rust::Vec<MenuData> entries = studio.tools();
   const bool builds = std::any_of(entries.begin(), entries.end(), [](const MenuData& entry)
   {
      return entry.id == START_BUILD && !entry.enabled;
   });

   if (is_building && !builds && is_native())
   {
      QApplication::alert(this);
   }

   is_building = builds;
}

void MainWindow::build_start_page()
{
   auto* const title = new KTitleWidget(start_page);
   title->setText(i18n("Open a game or a world"));
   title->setComment(i18n("A game's reference/project.json, or a world.json. Dropping the file here works too."));
   start_buttons = new QWidget(start_page);
   auto* const buttons = new QHBoxLayout(start_buttons);
   buttons->setContentsMargins(0, 0, 0, 0);

   auto* const heading = new QLabel(i18n("Opened recently"), start_page);
   recent_files = new QListWidget(start_page);
   recent_files->setFixedSize(RECENT_SIZE);
   recent_files->setTextElideMode(Qt::ElideMiddle);
   heading->setBuddy(recent_files);
   connect(recent_files, &QListWidget::itemActivated, this,
           [this](const QListWidgetItem* item) { studio.command(item->data(Qt::UserRole).toString()); });

   auto* const middle = new QVBoxLayout;
   middle->setSpacing(START_SPACING);
   middle->addWidget(title);
   middle->addWidget(start_buttons, 0, Qt::AlignLeft);
   middle->addSpacing(START_SPACING);
   middle->addWidget(heading);
   middle->addWidget(recent_files);

   auto* const across = new QHBoxLayout;
   across->addStretch();
   across->addLayout(middle);
   across->addStretch();
   auto* const layout = new QVBoxLayout(start_page);
   layout->addStretch();
   layout->addLayout(across);
   layout->addStretch();
}

void MainWindow::show_start_page(const ::rust::Vec<MenuData>& entries)
{
   qDeleteAll(start_buttons->findChildren<QPushButton*>(Qt::FindDirectChildrenOnly));
   recent_files->clear();
   bool is_first = true;

   // The first menu is File: what can be done without a game is on the page too.
   for (size_t at = 1; at < entries.size() && !entries[at].id.isEmpty(); at++)
   {
      const MenuData& entry = entries[at];

      if (entry.id.startsWith(RECENT))
      {
         const QFileInfo file(entry.label);
         auto* const item = new QListWidgetItem(
            QIcon::fromTheme(QStringLiteral("text-json"), QIcon::fromTheme(QStringLiteral("text-x-generic"))),
            i18nc("a file's folder and its path", "%1    %2", game_name(file), entry.label), recent_files);
         item->setData(Qt::UserRole, entry.id);
         item->setToolTip(entry.label);
      }
      else if (entry.enabled && entry.child_count == 0)
      {
         auto* const button = new QPushButton(QIcon::fromTheme(icons().value(entry.id)), entry.label, start_buttons);
         button->setDefault(is_first);
         is_first = false;
         connect(button, &QPushButton::clicked, this, [this, id = entry.id] { studio.command(id); });
         start_buttons->layout()->addWidget(button);
      }
   }

   if (recent_files->count() == 0)
   {
      auto* const item = new QListWidgetItem(i18n("Nothing opened yet: files you open are listed here"), recent_files);
      item->setFlags(Qt::NoItemFlags);
   }
   else
   {
      recent_files->setCurrentRow(0);
   }
}

void MainWindow::take_results()
{
   if (const SoundData sound = studio.take_sound(); sound.is_change)
   {
      player->change(sound);
   }

   for (const Line& copied : studio.take_copied())
   {
      QGuiApplication::clipboard()->setText(copied.text);
   }

   for (const Line& file : studio.take_opened())
   {
      QDesktopServices::openUrl(QUrl::fromLocalFile(file.text));
   }

   if (const bool moves = studio.is_moving(); moves != clock.isActive())
   {
      moves ? clock.start() : clock.stop();
   }
}

void MainWindow::launch(const QString& program, ::rust::Vec<Line> words)
{
   if (view.isEmpty())
   {
      launch_program = program;
      launch_words = std::move(words);
      return;
   }

   studio.launch(program, std::move(words));
}

void MainWindow::commit()
{
   if (pages != nullptr)
   {
      pages->commit();
   }
}

void MainWindow::refresh_later()
{
   // Never at once: the change may come from a control that the new form no longer holds.
   if (!is_refreshing_later)
   {
      is_refreshing_later = true;
      QMetaObject::invokeMethod(this, &MainWindow::refresh, Qt::QueuedConnection);
   }
}

void MainWindow::build_pages()
{
   delete pages;
   pages = nullptr;

   if (opened == 0)
   {
      return;
   }

   if (is_native())
   {
      pages = new NativeView(studio, body);
   }
   else
   {
      pages = new PythonView(studio, body);
   }

   body->addWidget(pages);
   body->setCurrentWidget(pages);
}

void MainWindow::show_menus()
{
   const ::rust::Vec<MenuData> entries = studio.menus();
   QStringList structure;

   for (const MenuData& entry : entries)
   {
      structure.append(entry.id + QLatin1Char('/') + (entry.child_count > 0 ? entry.label : QString()));
   }

   if (pages == nullptr)
   {
      show_start_page(entries);
   }

   if (structure != menu_structure)
   {
      menu_structure = structure;
      build_menus(entries);
   }

   for (const MenuData& entry : studio.help())
   {
      show_entry(*record, entry, is_native());
   }

   for (const MenuData& entry : entries)
   {
      if (QAction* const action = actions.value(entry.id); action != nullptr)
      {
         show_entry(*action, entry, is_native());
      }
   }
}

void MainWindow::build_menus(const ::rust::Vec<MenuData>& entries)
{
   if (desktop != nullptr)
   {
      desktop->clear();
   }

   menuBar()->clear();
   tools->clear();
   actions.clear();
   size_t at = 0;

   const std::function<void(QMenu&, int)> fill = [&](QMenu& menu, int count)
   {
      for (int i = 0; i < count; i++)
      {
         const MenuData& entry = entries[at++];

         if (entry.id.isEmpty())
         {
            menu.addSeparator();
            continue;
         }

         if (entry.child_count > 0)
         {
            fill(*menu.addMenu(entry.label), entry.child_count);
            continue;
         }

         QAction* const action = menu.addAction(entry.label);
         action->setShortcut(QKeySequence(entry.shortcut));
         connect(action, &QAction::triggered, this, [this, id = entry.id]
         {
            commit();
            studio.command(id);
         });
         actions.insert(entry.id, action);

         if (const QString icon = icons().value(entry.id); !icon.isEmpty())
         {
            action->setIcon(QIcon::fromTheme(icon));

            if (desktop == nullptr && entry.id != QUIT && !entry.id.startsWith(BUILD))
            {
               tools->addAction(action);
            }
         }

         // The files opened last change their places.
         if (desktop != nullptr && !entry.id.startsWith(RECENT))
         {
            desktop->add(entry.id, *action);
         }
      }
   };

   while (at < entries.size())
   {
      const MenuData& top = entries[at++];
      fill(*menuBar()->addMenu(top.label), top.child_count);
   }

   if (desktop != nullptr)
   {
      desktop->complete(*tools, [this] { open_settings(); });
   }
   else
   {
      QMenu* const settings = menuBar()->addMenu(i18n("Settings"));
      QAction* const open = settings->addAction(QIcon::fromTheme(QStringLiteral("configure")),
                                                i18n("Configure CapsuleCreatures Studio..."));
      connect(open, &QAction::triggered, this, &MainWindow::open_settings);
   }

   build_help_menu();
}

void MainWindow::build_help_menu()
{
   delete help;
#if KXMLGUI_VERSION >= QT_VERSION_CHECK(6, 9, 0)
   help = new KHelpMenu(this);
#else
   help = new KHelpMenu(this, KAboutData::applicationData(), false);
#endif
   QMenu* const help_menu = help->menu();
   QAction* const first = help_menu->actions().value(0);

   for (const MenuData& entry : studio.help())
   {
      record = new QAction(entry.label, help_menu);
      record->setToolTip(entry.tip);
      connect(record, &QAction::triggered, this, [this, id = entry.id]
      {
         commit();
         performance->note_display();
         studio.command(id);
      });
      help_menu->insertAction(first, record);
   }

   help_menu->insertSeparator(first);
   menuBar()->addMenu(help_menu);
}

void MainWindow::show_build_tools()
{
   const ::rust::Vec<MenuData> entries = studio.tools();
   QStringList structure;

   for (const MenuData& entry : entries)
   {
      structure.append(entry.id);
   }

   if (structure != tool_structure)
   {
      tool_structure = structure;
      build_tools->clear();
      tool_lists.clear();
      tool_actions.clear();

      const auto make = [this](const MenuData& entry, QObject* parent)
      {
         auto* const action = new QAction(QIcon::fromTheme(icons().value(entry.id)), entry.label, parent);
         connect(action, &QAction::triggered, this, [this, id = entry.id]
         {
            commit();
            studio.command(id);
         });
         tool_actions.insert(entry.id, action);
         return action;
      };

      for (size_t at = 0; at < entries.size();)
      {
         const MenuData& top = entries[at++];

         if (top.child_count == 0)
         {
            auto* const button = new QToolButton(build_tools);
            button->setDefaultAction(make(top, button));
            button->setToolButtonStyle(build_tools->toolButtonStyle());
            build_tools->addWidget(button);
            continue;
         }

         // An entry with others inside is a list of which one is chosen.
         auto* const list = new QComboBox(build_tools);
         list->setAccessibleName(top.label);
         list->setSizeAdjustPolicy(QComboBox::AdjustToContents);

         for (int i = 0; i < top.child_count; i++)
         {
            const MenuData& entry = entries[at++];
            list->addItem(entry.label, entry.id);
            list->setItemData(i, entry.tip, Qt::ToolTipRole);
         }

         connect(list, &QComboBox::activated, this, [this, list]
         {
            commit();
            studio.command(list->currentData().toString());
         });
         build_tools->addWidget(list);
         tool_lists.append(list);
      }
   }

   build_tools->setVisible(!structure.isEmpty());

   for (QComboBox* const list : std::as_const(tool_lists))
   {
      const auto chosen = std::find_if(entries.begin(), entries.end(), [list](const MenuData& entry)
      {
         return entry.checked && list->findData(entry.id) >= 0;
      });

      if (chosen != entries.end())
      {
         list->setCurrentIndex(list->findData(chosen->id));
         list->setToolTip(chosen->tip.isEmpty() ? list->accessibleName() : chosen->tip);
      }
   }

   for (const MenuData& entry : entries)
   {
      for (QAction* const action : tool_actions.values(entry.id))
      {
         show_entry(*action, entry, is_native());
         action->setToolTip(entry.tip.isEmpty() ? entry.label : entry.tip);
      }
   }
}

void MainWindow::changeEvent(QEvent* event)
{
   if (event->type() == QEvent::ActivationChange && isActiveWindow())
   {
      studio.come_to_front();
   }

   KMainWindow::changeEvent(event);
}

void MainWindow::refresh()
{
   is_refreshing_later = false;

   if (studio.is_closed())
   {
      close();
      return;
   }

   // Before a view is chosen there is nothing else to show.
   if (view.isEmpty())
   {
      return;
   }

   if (studio.opened() != opened)
   {
      opened = studio.opened();
      build_pages();
   }

   if (pages != nullptr)
   {
      pages->show_pages();
   }

   performance->follow();

   setWindowTitle(studio.title());
   status->setText(studio.status());
   show_menus();
   show_build_tools();

   if (desktop != nullptr)
   {
      const auto* const shown = static_cast<NativeView*>(pages);
      desktop->show_sidebar(shown != nullptr);
      desktop->show_place(shown != nullptr ? shown->front() : nullptr, shown != nullptr ? shown->help() : QString());
   }

   watch_build();
   take_results();

   if (const QuestionData question = studio.take_question(); !question.id.isEmpty())
   {
      ask(studio, question, this);
   }
}

void MainWindow::closeEvent(QCloseEvent* event)
{
   if (studio.is_closed())
   {
      KMainWindow::closeEvent(event);
      return;
   }

   event->ignore();
   commit();
   studio.request_close();
}

void MainWindow::dragEnterEvent(QDragEnterEvent* event)
{
   if (event->mimeData()->hasUrls() && event->mimeData()->urls().constFirst().isLocalFile())
   {
      event->acceptProposedAction();
   }
}

void MainWindow::dropEvent(QDropEvent* event)
{
   event->acceptProposedAction();
   studio.request_open(event->mimeData()->urls().constFirst().toLocalFile());
}

} // namespace lapis
