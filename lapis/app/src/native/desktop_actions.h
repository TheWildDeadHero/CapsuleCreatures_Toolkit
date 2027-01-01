/// @file
/// What the menus and the tool bar of the Plasma view have beside the Studio's own commands.

#pragma once

#include "studio_bridge/src/lib.cxxqt.h"

#include <QObject>

#include <functional>

class KActionCollection;
class KContextualHelpButton;
class KMainWindow;
class QAction;
class QDockWidget;
class QMenu;
class QToolBar;

namespace lapis
{

class Navigation;
class PlaceView;

/// Adds the View and Settings menus, the keys the user can change, the command finder and the sidebar's commands.
class DesktopActions : public QObject
{
   Q_OBJECT

public:
   /// @param window  the window with the menus
   /// @param studio  its state
   DesktopActions(KMainWindow& window, Studio& studio);

   /// Takes the sidebar out of the window.
   ~DesktopActions() override;

   /// Forgets every action and menu, before the menus are made anew.
   void clear();

   /// Takes a command of the Studio, so that the user can change its keys. Its keys are the default ones.
   void add(const QString& id, QAction& action);

   /// Adds the menus that the Studio's own ones don't have, and puts the commands used most on the tool bar.
   /// @param configure  opens the settings
   void complete(QToolBar& tools, const std::function<void()>& configure);

   /// Shows or hides the sidebar: it is there once a game is open, unless the user closed it.
   void show_sidebar(bool has_game);

   /// Shows the places in the sidebar, and the help of the one in front.
   void show_place(PlaceView* front, const QString& help);

private:
   /// The menu with the panels of the place in front, and with the sidebar.
   void add_view_menu();
   void add_settings_menu(const std::function<void()>& configure);

   /// Makes an action of its own.
   QAction* make(const QString& name, const QString& icon, const QString& text, const QKeySequence& keys,
                 const std::function<void()>& done);

   /// Opens the list in which every command and every place can be found.
   void find_command();

   KMainWindow& window;
   Studio& studio;
   KActionCollection* const collection;
   QDockWidget* const sidebar;
   Navigation* const navigation;
   KContextualHelpButton* help_button = nullptr;
   QAction* help_action = nullptr;
   QAction* sidebar_action = nullptr;

   /// The place in front.
   PlaceView* place = nullptr;
};

} // namespace lapis
