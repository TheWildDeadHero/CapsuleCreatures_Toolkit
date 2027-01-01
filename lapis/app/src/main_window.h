/// @file
/// The Studio window.

#pragma once

#include "studio_bridge/src/lib.cxxqt.h"

#include <KMainWindow>

#include <QElapsedTimer>
#include <QHash>
#include <QStringList>
#include <QTimer>

class KHelpMenu;
class KPageWidget;
class KPageWidgetItem;
class QAbstractItemView;
class QAction;
class QLabel;
class QListWidget;
class QStackedWidget;
class QToolBar;

namespace lapis
{

class FormView;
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
   bool eventFilter(QObject* watched, QEvent* event) override;

private:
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

   /// Shows the pages' titles, with a star where there are unsaved changes, and keeps their tips.
   void show_page_labels(const ::rust::Vec<PageData>& labels);

   /// Shows the menus' texts and states, and makes the menus where they differ.
   void show_menus();

   /// Shows what stands on the build's tool bar, and makes its buttons where they differ.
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
   KPageWidget* pages = nullptr;
   QList<KPageWidgetItem*> page_items;
   QStringList page_tips;
   QAbstractItemView* page_list = nullptr;
   QList<FormView*> forms;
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
   quint64 opened = 0;
   bool is_refreshing_later = false;
};

} // namespace lapis
