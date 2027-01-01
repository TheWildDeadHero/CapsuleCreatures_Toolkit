#include "main_window.h"

#include "ask_dialog.h"
#include "form_view.h"
#include "performance.h"
#include "sound_player.h"

#include <KAboutData>
#include <KHelpMenu>
#include <KLocalizedString>
#include <KPageWidget>
#include <KPageWidgetItem>
#include <KTitleWidget>
#include <kxmlgui_version.h>

#include <QAbstractItemView>
#include <QAction>
#include <QClipboard>
#include <QCloseEvent>
#include <QDragEnterEvent>
#include <QDesktopServices>
#include <QDir>
#include <QFileInfo>
#include <QGuiApplication>
#include <QHelpEvent>
#include <QIcon>
#include <QHBoxLayout>
#include <QLabel>
#include <QLineEdit>
#include <QListWidget>
#include <QMenu>
#include <QMenuBar>
#include <QMimeData>
#include <QPushButton>
#include <QScreen>
#include <QScrollArea>
#include <QStackedWidget>
#include <QStatusBar>
#include <QToolBar>
#include <QToolButton>
#include <QToolTip>
#include <QUrl>
#include <QVBoxLayout>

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
      {QStringLiteral("edit.undo"), QStringLiteral("edit-undo")},
      {QStringLiteral("edit.redo"), QStringLiteral("edit-redo")},
      {QStringLiteral("build.start"), QStringLiteral("run-build")},
      {QStringLiteral("build.debug"), QStringLiteral("debug-run")},
      {QStringLiteral("build.stop"), QStringLiteral("process-stop")},
   };
   return names;
}

/// Before the names of the build's commands: they have a tool bar of their own.
const QString BUILD = QStringLiteral("build.");

/// The breeze icon of a page.
QString page_icon(const QString& id)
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
   return names.value(id, QStringLiteral("document-edit"));
}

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
void show_entry(QAction& action, const MenuData& entry)
{
   action.setText(entry.label);
   action.setEnabled(entry.enabled);
   action.setCheckable(entry.has_check);
   action.setChecked(entry.checked);
}

/// For the times in the performance report.
constexpr double NANOSECONDS_PER_MILLISECOND = 1e6;

const QString QUIT = QStringLiteral("file.quit");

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
      if (!is_refreshing_later && !forms.isEmpty())
      {
         forms[studio.current_page()]->update_values(studio.hover_elements());
      }

      take_results();
   });

   resize(START_SIZE.boundedTo(screen()->availableSize()));
   setAutoSaveSettings();
   refresh();
   QTimer::singleShot(0, this, [this] { studio.note_shown(); });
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
   studio.launch(program, std::move(words));
}

void MainWindow::commit()
{
   if (!forms.isEmpty())
   {
      forms[studio.current_page()]->commit();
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
   page_items.clear();
   forms.clear();
   pages = new KPageWidget(body);
   const ::rust::Vec<PageData> names = studio.pages();
   pages->setFaceType(names.size() > 1 ? KPageView::List : KPageView::Plain);

   for (const PageData& page : names)
   {
      auto* const form = new FormView(studio, true, pages);
      // A page that needs more room than a small window has scrolls as a whole.
      auto* const area = new QScrollArea(pages);
      area->setFrameShape(QFrame::NoFrame);
      area->setWidgetResizable(true);
      area->setWidget(form);
      auto* const item = new KPageWidgetItem(area, page.title);
      item->setHeaderVisible(false);
      item->setIcon(QIcon::fromTheme(page_icon(page.id)));
      pages->addPage(item);
      page_items.append(item);
      forms.append(form);
   }

   // A handful of pages needs no search.
   for (QLineEdit* const line : pages->findChildren<QLineEdit*>())
   {
      line->hide();
   }

   // The list of the pages has no tips of its own.
   if (page_list = pages->findChild<QAbstractItemView*>(); page_list != nullptr)
   {
      page_list->viewport()->installEventFilter(this);
   }

   body->addWidget(pages);
   body->setCurrentWidget(pages);
   connect(pages, &KPageWidget::currentPageChanged, this, [this](KPageWidgetItem* item)
   {
      const auto index = static_cast<int>(page_items.indexOf(item));

      if (index >= 0 && index != studio.current_page())
      {
         studio.show_page(index);
      }
   });
}

void MainWindow::show_page_labels(const ::rust::Vec<PageData>& labels)
{
   page_tips.clear();

   for (qsizetype index = 0; index < page_items.size(); index++)
   {
      const PageData& label = labels[static_cast<size_t>(index)];
      page_tips.append(label.tip);

      if (page_items[index]->name() != label.title)
      {
         page_items[index]->setName(label.title);
      }
   }
}

bool MainWindow::eventFilter(QObject* watched, QEvent* event)
{
   if (event->type() == QEvent::ToolTip && page_list != nullptr && watched == page_list->viewport())
   {
      const auto* const help = static_cast<const QHelpEvent*>(event);
      QToolTip::showText(help->globalPos(), page_tips.value(page_list->indexAt(help->pos()).row()), page_list);
      return true;
   }

   return KMainWindow::eventFilter(watched, event);
}

void MainWindow::show_menus()
{
   const ::rust::Vec<MenuData> entries = studio.menus();
   QStringList structure;

   for (const MenuData& entry : entries)
   {
      structure.append(entry.id + QLatin1Char('/') + (entry.child_count > 0 ? entry.label : QString()));
   }

   if (forms.isEmpty())
   {
      show_start_page(entries);
   }

   if (structure != menu_structure)
   {
      menu_structure = structure;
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

               if (entry.id != QUIT && !entry.id.startsWith(BUILD))
               {
                  tools->addAction(action);
               }
            }
         }
      };

      while (at < entries.size())
      {
         const MenuData& top = entries[at++];
         fill(*menuBar()->addMenu(top.label), top.child_count);
      }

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

   for (const MenuData& entry : studio.help())
   {
      show_entry(*record, entry);
   }

   for (const MenuData& entry : entries)
   {
      if (QAction* const action = actions.value(entry.id); action != nullptr)
      {
         show_entry(*action, entry);
      }
   }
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
         auto* const button = new QToolButton(build_tools);
         button->setDefaultAction(make(top, button));
         build_tools->addWidget(button);

         if (top.child_count == 0)
         {
            continue;
         }

         auto* const choices = new QMenu(button);

         for (int i = 0; i < top.child_count; i++)
         {
            const MenuData& entry = entries[at++];
            choices->addAction(entry.id.isEmpty() ? separator(choices) : make(entry, choices));
         }

         button->setMenu(choices);
         button->setPopupMode(QToolButton::MenuButtonPopup);
      }
   }

   build_tools->setVisible(!structure.isEmpty());

   for (const MenuData& entry : entries)
   {
      for (QAction* const action : tool_actions.values(entry.id))
      {
         show_entry(*action, entry);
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

   if (studio.opened() != opened)
   {
      opened = studio.opened();
      build_pages();
   }

   if (!forms.isEmpty())
   {
      const int page = studio.current_page();
      const ::rust::Vec<PageData> labels = studio.pages();
      show_page_labels(labels);
      pages->setCurrentPage(page_items[page]);
      const ::rust::Vec<ElementData> form = studio.form();
      QElapsedTimer passed;
      passed.start();
      forms[page]->show_form(form);
      studio.note_call(labels[static_cast<size_t>(page)].id + QStringLiteral(": show the form's controls"),
                       static_cast<double>(passed.nsecsElapsed()) / NANOSECONDS_PER_MILLISECOND);
   }

   performance->follow();

   setWindowTitle(studio.title());
   status->setText(studio.status());
   show_menus();
   show_build_tools();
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
