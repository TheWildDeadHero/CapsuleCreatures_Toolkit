/// @file
/// The Studio window.

#pragma once

#include "studio_bridge/src/lib.cxxqt.h"

#include <KMainWindow>

#include <QElapsedTimer>
#include <QHash>
#include <QList>
#include <QStringList>
#include <QTimer>

class KHelpMenu;
class QAction;
class QComboBox;
class QLabel;
class QListWidget;
class QStackedWidget;
class QToolBar;

namespace lapis
{

class DesktopActions;
class PageArea;
class PerformanceWatch;
class SoundPlayer;

/// The Studio window: its menus, tool bar, pages and status bar.
class MainWindow : public KMainWindow
{
   Q_OBJECT

public:
   MainWindow();

   /// Opens what the command line names.
   /// @param program  the program's name
   /// @param words    the words after it
   void launch(const QString& program, ::rust::Vec<Line> words);

protected:
   void changeEvent(QEvent* event) override;
   void closeEvent(QCloseEvent* event) override;
   void dragEnterEvent(QDragEnterEvent* event) override;
   void dropEvent(QDropEvent* event) override;

private:
   /// Whether the window looks and works as Plasma's own applications.
   bool is_native() const;

   /// Shows the choice of a view instead of everything else.
   void show_welcome();

   /// Shows the window in a view.
   void use_view(const QString& view);

   /// Opens the settings.
   void open_settings();

   /// Asks for attention when a build ended while the user works elsewhere.
   void watch_build();

   /// Gives the page in front what the user typed into a field and did not leave yet.
   void commit();

   /// Shows everything again soon, once for all the changes until then.
   void refresh_later();

   /// Shows everything again.
   void refresh();

   /// Takes what the page gives once: sound, text for the clipboard; and starts or stops the clock.
   void take_results();

   /// Makes the page shown without a game.
   void build_start_page();

   /// Shows what a game can be opened with, and the files opened last.
   void show_start_page(const ::rust::Vec<MenuData>& entries);

   /// Makes the page list for a newly opened game.
   void build_pages();

   /// Shows the menus' texts and states, and makes the menus where they differ.
   void show_menus();

   /// Makes the menus.
   void build_menus(const ::rust::Vec<MenuData>& entries);

   /// Makes the Help menu.
   void build_help_menu();

   /// Shows what stands on the build's tool bar, and makes its lists and buttons where they differ.
   void show_build_tools();

   Studio studio;
   QStackedWidget* const body;
   QWidget* const start_page;
   QWidget* start_buttons = nullptr;
   QListWidget* recent_files = nullptr;
   SoundPlayer* const player;
   PerformanceWatch* const performance;

   /// Runs while something moves by itself.
   QTimer clock;
   QElapsedTimer time;
   PageArea* pages = nullptr;

   /// The view's name; empty until the user chose one.
   QString view;

   /// What the Plasma view has beside the Studio's own menus.
   DesktopActions* desktop = nullptr;

   /// What the command line names, until a view is chosen.
   QString launch_program;
   ::rust::Vec<Line> launch_words;
   bool is_building = false;
   QToolBar* const tools;
   QToolBar* const build_tools;
   QLabel* const status;
   KHelpMenu* help = nullptr;

   /// Starts and stops recording what makes the window wait.
   QAction* record = nullptr;
   QStringList menu_structure;
   QHash<QString, QAction*> actions;
   QStringList tool_structure;
   QMultiHash<QString, QAction*> tool_actions;

   /// The lists on the build's tool bar: the build types and the targets.
   QList<QComboBox*> tool_lists;
   quint64 opened = 0;
   bool is_refreshing_later = false;
};

} // namespace lapis
