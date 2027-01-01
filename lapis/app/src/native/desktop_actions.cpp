#include "native/desktop_actions.h"

#include "native/navigation.h"
#include "native/place_view.h"
#include "page_area.h"

#include <KActionCollection>
#include <KCommandBar>
#include <KConfigGroup>
#include <KContextualHelpButton>
#include <KHamburgerMenu>
#include <KLocalizedString>
#include <KMainWindow>
#include <KSharedConfig>
#include <KShortcutsDialog>
#include <KStandardAction>
#include <KToggleAction>

#include <QAction>
#include <QDockWidget>
#include <QIcon>
#include <QMenu>
#include <QMenuBar>
#include <QStatusBar>
#include <QToolBar>

namespace lapis
{

namespace
{

/// The commands on the tool bar; an empty name stands for a line between them.
const QStringList& tool_names()
{
   static const QStringList names{
      QStringLiteral("go.back"),   QStringLiteral("go.forward"), QString(),
      QStringLiteral("file.save"), QStringLiteral("edit.undo"),  QStringLiteral("edit.redo"),
   };
   return names;
}

/// The command on the tool bar that shows its text, as the one a beginner looks for.
const QString SAVE = QStringLiteral("file.save");

/// The place of the View menu in the menu bar: after File and Edit.
constexpr qsizetype VIEW_PLACE = 2;

/// The settings of this view.
KConfigGroup settings()
{
   return KSharedConfig::openConfig()->group(QStringLiteral("PlasmaView"));
}

const QString SHOW_SIDEBAR = QStringLiteral("ShowSidebar");

/// Collects what a menu and those inside it can do now.
void collect(const QMenu& menu, QList<QAction*>& found)
{
   for (QAction* const action : menu.actions())
   {
      if (const QMenu* const inner = action->menu(); inner != nullptr)
      {
         collect(*inner, found);
      }
      else if (!action->isSeparator() && action->isEnabled())
      {
         found.append(action);
      }
   }
}

} // namespace

DesktopActions::DesktopActions(KMainWindow& window, Studio& studio)
   : QObject(&window), window(window), studio(studio), collection(new KActionCollection(this)),
     sidebar(new QDockWidget(i18n("Pages"), &window)), navigation(new Navigation(studio, sidebar))
{
   collection->addAssociatedWidget(&window);
   sidebar->setObjectName(QStringLiteral("sidebar"));
   sidebar->setFeatures(QDockWidget::NoDockWidgetFeatures);
   sidebar->setTitleBarWidget(new QWidget(sidebar));
   sidebar->setWidget(navigation);
   window.addDockWidget(Qt::LeftDockWidgetArea, sidebar);
   sidebar->hide();
}

DesktopActions::~DesktopActions()
{
   // The window owns it.
   delete sidebar;
}

void DesktopActions::clear()
{
   collection->clear();
   qDeleteAll(window.menuBar()->findChildren<QMenu*>(Qt::FindDirectChildrenOnly));
   help_button = nullptr;
   help_action = nullptr;
   sidebar_action = nullptr;
}

void DesktopActions::add(const QString& id, QAction& action)
{
   const QKeySequence keys = action.shortcut();
   collection->addAction(id, &action);
   KActionCollection::setDefaultShortcut(&action, keys);
}

QAction* DesktopActions::make(const QString& name, const QString& icon, const QString& text, const QKeySequence& keys,
                              const std::function<void()>& done)
{
   auto* const action = new QAction(QIcon::fromTheme(icon), text, collection);
   collection->addAction(name, action);
   KActionCollection::setDefaultShortcut(action, keys);
   connect(action, &QAction::triggered, this, done);
   return action;
}

void DesktopActions::add_view_menu()
{
   auto* const view = new QMenu(i18n("View"), window.menuBar());
   sidebar_action = make(QStringLiteral("view.sidebar"), QStringLiteral("view-sidetree"), i18n("Show Sidebar"), Qt::Key_F9,
                         [this]
   {
      settings().writeEntry(SHOW_SIDEBAR, sidebar_action->isChecked());
      sidebar->setVisible(sidebar_action->isChecked());
   });
   sidebar_action->setCheckable(true);
   sidebar_action->setChecked(settings().readEntry(SHOW_SIDEBAR, true));
   view->addAction(sidebar_action);

   // The panels are other ones in each place.
   auto* const panels = view->addMenu(QIcon::fromTheme(QStringLiteral("dialog-layers")), i18n("Panels"));
   connect(view, &QMenu::aboutToShow, panels, [this, panels]
   {
      panels->clear();
      const QList<QDockWidget*> shown = place == nullptr ? QList<QDockWidget*>() : place->panels();

      for (const QDockWidget* const panel : shown)
      {
         panels->addAction(panel->toggleViewAction());
      }

      panels->addSeparator();
      panels->addAction(i18n("Reset Panels"), this, [this] { place->reset_panels(); });
      panels->setEnabled(!shown.isEmpty());
   });

   const QList<QAction*> others = window.menuBar()->actions();
   window.menuBar()->insertMenu(others.value(VIEW_PLACE), view);
}

void DesktopActions::add_settings_menu(const std::function<void()>& configure)
{
   auto* const menu = new QMenu(i18n("Settings"), window.menuBar());
   QMenuBar* const bar = window.menuBar();
   KToggleAction* const show_menus = KStandardAction::showMenubar(bar, &QWidget::setVisible, collection);
   show_menus->setChecked(bar->isVisibleTo(&window));
   menu->addAction(show_menus);
   KToggleAction* const show_status = KStandardAction::showStatusbar(window.statusBar(), &QWidget::setVisible, collection);
   show_status->setChecked(window.statusBar()->isVisibleTo(&window));
   menu->addAction(show_status);
   menu->addSeparator();
   menu->addAction(KStandardAction::keyBindings(this, [this]
   {
      KShortcutsDialog::showDialog(collection, KShortcutsEditor::LetterShortcutsAllowed, &window);
   }, collection));
   menu->addAction(KStandardAction::preferences(this, configure, collection));
   bar->addMenu(menu);
}

void DesktopActions::complete(QToolBar& tools, const std::function<void()>& configure)
{
   add_view_menu();
   add_settings_menu(configure);

   for (const QString& name : tool_names())
   {
      QAction* const action = name.isEmpty() ? tools.addSeparator() : collection->action(name);

      if (action == nullptr || name.isEmpty())
      {
         continue;
      }

      // Everybody knows the other ones by their icons.
      action->setPriority(name == SAVE ? QAction::NormalPriority : QAction::LowPriority);
      tools.addAction(action);
   }

   help_button = new KContextualHelpButton(&tools);
   help_action = tools.addWidget(help_button);
   help_action->setVisible(false);

   // Found also where the menu bar is hidden.
   QAction* const finder = make(QStringLiteral("help.find"), QStringLiteral("search"), i18n("Find Action…"),
                                Qt::CTRL | Qt::ALT | Qt::Key_I, [this] { find_command(); });
   QAction* const filter = make(QStringLiteral("go.filter"), QStringLiteral("view-filter"), i18n("Find Page…"),
                                Qt::CTRL | Qt::Key_K, [this]
   {
      if (!sidebar_action->isChecked())
      {
         sidebar_action->trigger();
      }

      navigation->start_filter();
   });

   if (const QAction* const back = collection->action(QStringLiteral("go.back")); back != nullptr)
   {
      for (QMenu* const menu : window.menuBar()->findChildren<QMenu*>(Qt::FindDirectChildrenOnly))
      {
         if (menu->actions().contains(back))
         {
            menu->insertAction(menu->actions().constFirst(), filter);
            menu->insertSeparator(menu->actions().value(1));
         }
      }
   }

   for (QMenu* const menu : window.menuBar()->findChildren<QMenu*>(Qt::FindDirectChildrenOnly))
   {
      if (menu->actions().contains(collection->action(QStringLiteral("edit.undo"))))
      {
         menu->addSeparator();
         menu->addAction(finder);
      }
   }

   KHamburgerMenu* const all = KStandardAction::hamburgerMenu(nullptr, nullptr, collection);
   all->setMenuBar(window.menuBar());
   all->setShowMenuBarAction(collection->action(KStandardAction::name(KStandardAction::ShowMenubar)));
   tools.addAction(all);
   collection->readSettings();
}

void DesktopActions::find_command()
{
   auto* const finder = new KCommandBar(&window);
   QList<KCommandBar::ActionGroup> groups;
   QList<QAction*> places;
   QString page;

   for (const PlaceData& entry : studio.places())
   {
      if (!entry.is_part)
      {
         page = entry.title;
      }

      const QString name = entry.is_part ? i18nc("a page and a part of it", "%1 > %2", page, entry.title) : entry.title;
      auto* const go = new QAction(page_icon(entry.page), name, finder);
      connect(go, &QAction::triggered, this, [this, id = entry.id] { studio.go_to(id); });
      places.append(go);
   }

   groups.append(KCommandBar::ActionGroup{i18n("Go to"), places});

   for (const QAction* const top : window.menuBar()->actions())
   {
      if (const QMenu* const menu = top->menu(); menu != nullptr)
      {
         QList<QAction*> found;
         collect(*menu, found);
         groups.append(KCommandBar::ActionGroup{KLocalizedString::removeAcceleratorMarker(top->text()), found});
      }
   }

   finder->setActions(groups);
   finder->show();
}

void DesktopActions::show_sidebar(bool has_game)
{
   sidebar->setVisible(has_game && settings().readEntry(SHOW_SIDEBAR, true));

   if (sidebar_action != nullptr)
   {
      sidebar_action->setEnabled(has_game);
   }
}

void DesktopActions::show_place(PlaceView* front, const QString& help)
{
   place = front;
   navigation->show_places();

   if (help_button != nullptr)
   {
      help_button->setContextualHelpText(help.toHtmlEscaped());
      help_action->setVisible(!help.isEmpty());
   }
}

} // namespace lapis
