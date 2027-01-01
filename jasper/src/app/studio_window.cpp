/// @file
/// See studio_window.h.
#include "studio_window.h"

#include <algorithm>
#include <utility>

#include <Application.h>
#include <Autolock.h>
#include <CardLayout.h>
#include <FindDirectory.h>
#include <LayoutBuilder.h>
#include <Menu.h>
#include <MenuBar.h>
#include <Path.h>
#include <Roster.h>
#include <Screen.h>
#include <TextView.h>

#include "data_window.h"
#include "dialogs.h"
#include "collections.h"
#include "errors.h"
#include "icons.h"
#include "page_item.h"
#include "panels/icon_names.h"
#include "studio_commands.h"
#include "tasks.h"
#include "text.h"

namespace jasper::app
{

namespace
{

constexpr const char* kAppName = "CapsuleCreatures Studio";

/// Size the window opens at where the screen has room for it, and the smallest one at which the tools, both panes and a
/// useful part of the map fit. In widths of the letter m, so they grow with the font.
constexpr float kStartWidth = 110;
constexpr float kStartHeight = 68;
constexpr float kSmallestWidth = 72;
constexpr float kSmallestHeight = 48;

/// How the page and the build log share the height.
constexpr float kPageShare = 3;
constexpr float kLogShare = 1;

/// Lines of the build log the project's window grows by.
constexpr float kLogLines = 14;

/// The buttons that open the pages: how many stand in a row, and the size of their icons.
constexpr int32 kPageColumns = 3;
constexpr int32 kPageIcon = 32;

/// The name the main window's place is kept under. It must differ from every page's id, and "project" is one.
constexpr const char* kMainWindow = "main";

/// Files the menu of recent ones lists.
constexpr int32 kRecentFiles = 10;

constexpr uint32 kPageChosen = 'jPag';
/// Characters the list of pages is wide.
constexpr float kPageListWidth = 13;

/// The file with what the program remembers, in the user's folder of settings.
constexpr const char* kSettingsFile = "ProjectJasper/settings.json";

/// The folder beside the program with the files it needs.
constexpr const char* kDataFolder = "data";

std::filesystem::path data_folder()
{
   app_info program;
   return be_app->GetAppInfo(&program) == B_OK
             ? std::filesystem::path(BPath(&program.ref).Path()).parent_path() / kDataFolder
             : std::filesystem::path(kDataFolder);
}

std::filesystem::path settings_file()
{
   BPath folder;

   // Without the folder nothing is remembered.
   return find_directory(B_USER_SETTINGS_DIRECTORY, &folder) == B_OK
             ? std::filesystem::path(folder.Path()) / kSettingsFile
             : std::filesystem::path();
}

/// Shows or hides a view.
void set_shown(BView& view, bool is_shown)
{
   if (view.IsHidden(&view) == is_shown)
   {
      is_shown ? view.Show() : view.Hide();
   }
}

} // namespace

StudioWindow::StudioWindow() :
   BWindow(BRect(), kAppName, B_TITLED_WINDOW, B_ASYNCHRONOUS_CONTROLS | B_AUTO_UPDATE_SIZE_LIMITS), host_(*this),
   studio_(&host_, ProgramFiles::in(data_folder()), settings_file()), dispatch_([this](std::function<void()> work)
   {
      send_task(BMessenger(this), [work = std::move(work)](const BMessage&) { work(); });
   }),
   menus_(new BMenuBar("menus")), page_list_(new BListView("pages")), page_place_(new BView("page place", 0)),
   page_grid_(new BGridView("page buttons")), build_buttons_(new NodeView(dispatch_)),
   build_log_(new NodeView(dispatch_)), status_(new StatusLine())
{
   page_place_->SetLayout(new BCardLayout());
   build_buttons_->SetExplicitMaxSize(BSize(B_SIZE_UNLIMITED, B_SIZE_UNSET));
   build_log_->Hide();
   add_pages();

   BLayoutBuilder::Group<>(this, B_VERTICAL, 0)
      .Add(menus_)
      .AddGroup(B_HORIZONTAL)
         .SetInsets(B_USE_SMALL_SPACING, B_USE_SMALL_SPACING, B_USE_SMALL_SPACING, 0)
         .Add(build_buttons_)
         .AddGlue()
      .End()
      .AddSplit(B_VERTICAL)
         .SetInsets(B_USE_SMALL_SPACING)
         .AddGroup(B_HORIZONTAL, B_USE_DEFAULT_SPACING, kPageShare)
            .Add(page_list_)
            .Add(page_grid_)
            .Add(page_place_)
         .End()
         .Add(build_log_, kLogShare)
      .End()
      .AddGroup(B_HORIZONTAL)
         .SetInsets(B_USE_SMALL_SPACING, 0)
         .Add(status_)
      .End();

   studio_.on_change = [this] { refresh_later(); };
   studio_.on_status = [this](const std::string& line) { say(line); };
   studio_.games().on_settle = [this](std::function<void()> then) { settle_changes(std::move(then)); };
   studio_.games().on_show_data = [this](JsonFile file)
   {
      (new DataWindow(*this, std::move(file)))->Show();
   };
   studio_.games().on_opened = [this](const std::filesystem::path& file) { note_opened(file); };
   dialogs::set_front(*this);
}

StudioWindow::~StudioWindow()
{
   // The controls look at the pages until they are gone, so they go first.
   studio_.on_change = nullptr;
   studio_.on_status = nullptr;

   for (auto& [id, view] : page_views_)
   {
      view->RemoveSelf();
      delete view;
   }

   for (NodeView* view : {build_buttons_, build_log_})
   {
      view->RemoveSelf();
      delete view;
   }
}

std::optional<StudioView> StudioWindow::chosen()
{
   return chosen_view(studio_.settings());
}

bool StudioWindow::is_haiku() const
{
   return shown_view_ == StudioView::Haiku;
}

void StudioWindow::start(StudioView view)
{
   choose_view(studio_.settings(), view);
   arrange(view);
   Show();
}

void StudioWindow::arrange(StudioView view)
{
   shown_view_ = view;
   studio_.show_pages_beside(is_haiku());
   front_page_ = studio_.page().id();
   add_menus();

   // The project's window is as small as what is in it.
   float unit = be_plain_font->StringWidth("m");
   float line = be_plain_font->Size() * kLogLines;
   GetLayout()->SetExplicitMinSize(is_haiku() ? BSize(B_SIZE_UNSET, B_SIZE_UNSET)
                                              : BSize(kSmallestWidth * unit, kSmallestHeight * unit));

   // A page that needs more height than there is must not push the status bar out of the window.
   page_place_->SetExplicitMinSize(BSize(B_SIZE_UNSET, is_haiku() ? B_SIZE_UNSET : 0));
   build_log_->SetExplicitMinSize(BSize(B_SIZE_UNSET, is_haiku() ? line : B_SIZE_UNSET));
   refresh();
   place();
}

void StudioWindow::change_view(StudioView view)
{
   if (view == shown_view_)
   {
      return;
   }

   {
      BAutolock guard(lock_);
      keep_place();
      choose_view(studio_.settings(), view);
   }

   end_page_windows();
   BAutolock guard(lock_);

   // A view that is not shown any more would stay behind the changes.
   for (auto& [id, shown] : page_views_)
   {
      shown->RemoveSelf();
      delete shown;
   }

   page_views_.clear();
   arrange(view);

   if (is_haiku() && studio_.file())
   {
      open_last_pages();
   }
}

void StudioWindow::end_page_windows()
{
   std::map<std::string, PageWindow*> ending;

   {
      BAutolock guard(lock_);
      ending = std::exchange(page_windows_, {});
      dialogs::set_front(*this);
   }

   for (auto& [id, window] : ending)
   {
      window->end();
   }
}

void StudioWindow::open_page(StudioPage& page)
{
   PageWindow*& window = page_windows_[page.id()];

   if (window == nullptr)
   {
      window = new PageWindow(studio_, page, lock_, dispatch_, BMessenger(this));
      window->on_closed = [this] { note_open_windows(); };
      window->on_front = [this, id = page.id()]
      {
         front_page_ = id;
         note_open_windows();
         studio_.show_page(id);
      };
   }

   front_page_ = page.id();
   window->come_to_front();
}

void StudioWindow::open_last_pages()
{
   std::vector<std::string> last = open_windows(studio_.settings());

   if (last.empty())
   {
      last.push_back(studio_.page().id());
   }

   for (const std::unique_ptr<StudioPage>& page : studio_.pages())
   {
      if (contains(last, page->id()))
      {
         open_page(*page);
      }
   }
}

void StudioWindow::note_open_windows()
{
   std::vector<std::string> open;

   for (const auto& [id, window] : page_windows_)
   {
      if (window->is_open())
      {
         open.push_back(id);
      }
   }

   keep_open_windows(studio_.settings(), open);
}

void StudioWindow::add_pages()
{
   for (size_t i = 0; i < studio_.pages().size(); i++)
   {
      std::string title = studio_.pages()[i]->title();
      page_list_->AddItem(new PageItem(title.c_str()));

      auto* shown = new BMessage(kShowPage);
      shown->AddInt32(kEntry, static_cast<int32>(i));
      auto* button = new BButton(title.c_str(), title.c_str(), shown);
      button->SetExplicitMaxSize(BSize(B_SIZE_UNLIMITED, B_SIZE_UNLIMITED));
      show_icon(*button, icon_of_page(title), kPageIcon);
      int32 place = static_cast<int32>(i);
      page_grid_->GridLayout()->AddView(button, place % kPageColumns, place / kPageColumns);
      page_buttons_.push_back(button);
   }

   page_list_->SetSelectionMessage(new BMessage(kPageChosen));
   page_list_->SetExplicitMinSize(BSize(character_width(kPageListWidth), B_SIZE_UNSET));
   page_list_->SetExplicitMaxSize(BSize(character_width(kPageListWidth), B_SIZE_UNLIMITED));
}

void StudioWindow::add_menus()
{
   page_menus_.reset();
   menus_->RemoveItems(0, menus_->CountItems(), true);
   recent_menu_ = new BMenu("Open recent");
   add_world_item_ = new BMenuItem("Add world to game" B_UTF8_ELLIPSIS, new BMessage(kAddWorld));
   save_page_item_ = new BMenuItem("Save", new BMessage(kSavePage), 'S');
   save_item_ = new BMenuItem("Save all", new BMessage(kSave), 'S', B_SHIFT_KEY);
   undo_item_ = new BMenuItem("Undo", new BMessage(B_UNDO), 'Z');
   redo_item_ = new BMenuItem("Redo", new BMessage(B_REDO), 'Z', B_SHIFT_KEY);
   page_menu_ = new BMenu(is_haiku() ? "Window" : "Go to page");

   for (size_t i = 0; i < studio_.pages().size(); i++)
   {
      auto* shown = new BMessage(kShowPage);
      shown->AddInt32(kEntry, static_cast<int32>(i));
      page_menu_->AddItem(new BMenuItem(studio_.pages()[i]->title().c_str(), shown, static_cast<char>('1' + i)));
   }

   auto* view_menu = new BMenu("View");
   view_menu->SetRadioMode(true);

   for (StudioView view : {StudioView::Haiku, StudioView::Python})
   {
      auto* set = new BMessage(kSetView);
      set->AddInt32(kEntry, static_cast<int32>(view));
      auto* item = new BMenuItem(view == StudioView::Haiku ? "A window for each page" : "Python editor's layout", set);
      item->SetMarked(view == shown_view_);
      view_menu->AddItem(item);
   }

   BLayoutBuilder::Menu<>(menus_)
      .AddMenu("File")
         .AddItem("New game" B_UTF8_ELLIPSIS, kNewGame, 'N')
         .AddItem("Open" B_UTF8_ELLIPSIS, kChooseFile, 'O')
         .AddItem(recent_menu_)
         .AddItem("Open a sample" B_UTF8_ELLIPSIS, kOpenSample)
         .AddItem(add_world_item_)
         .AddItem("Open data file (read-only)" B_UTF8_ELLIPSIS, kViewData)
         .AddSeparator()
         .AddItem(save_page_item_)
         .AddItem(save_item_)
         .AddSeparator()
         .AddItem("Quit", B_QUIT_REQUESTED, 'Q')
      .End()
      .AddMenu("Edit")
         .AddItem(undo_item_)
         .AddItem(redo_item_)
      .End()
      .AddItem(view_menu);

   // The pages have these entries in their own windows.
   if (is_haiku())
   {
      BMenuItem* edit = undo_item_->Menu()->Superitem();
      menus_->RemoveItem(edit);
      delete edit;
      undo_item_ = nullptr;
      redo_item_ = nullptr;
      save_page_item_->Menu()->RemoveItem(save_page_item_);
      delete std::exchange(save_page_item_, nullptr);
      menus_->AddItem(page_menu_);
   }
   else
   {
      menus_->SubmenuAt(0)->AddItem(page_menu_, menus_->SubmenuAt(0)->IndexOf(save_item_) + 1);
   }

   page_menus_ = std::make_unique<PageMenus>(*menus_, menus_->CountItems());
}

void StudioWindow::place()
{
   BRect screen = BScreen(this).Frame();
   std::optional<WindowPlace> before = is_haiku() ? window_place(studio_.settings(), kMainWindow) : std::nullopt;

   if (is_haiku())
   {
      ResizeToPreferred();
   }
   else
   {
      float unit = be_plain_font->StringWidth("m");
      ResizeTo(std::min(kStartWidth * unit, screen.Width()), std::min(kStartHeight * unit, screen.Height()));
   }

   if (before)
   {
      MoveTo(static_cast<float>(before->left), static_cast<float>(before->top));
   }
   else if (is_haiku())
   {
      MoveTo(first_corner(screen, 0));
   }
   else
   {
      CenterOnScreen();
   }

   MoveOnScreen(B_MOVE_IF_PARTIALLY_OFFSCREEN);
}

void StudioWindow::keep_place()
{
   if (is_haiku())
   {
      BRect frame = Frame();
      keep_window_place(studio_.settings(), kMainWindow,
                        {static_cast<int>(frame.left), static_cast<int>(frame.top), frame.IntegerWidth(),
                         frame.IntegerHeight()});
   }
}

void StudioWindow::DispatchMessage(BMessage* message, BHandler* target)
{
   // These two end the pages' windows, which need the lock for that. They take it themselves where they need it.
   if (message->what == B_QUIT_REQUESTED || message->what == kSetView)
   {
      BWindow::DispatchMessage(message, target);
      return;
   }

   BAutolock guard(lock_);

   // A menu entry can't have a function key, so the window watches for it.
   if (message->what == B_KEY_DOWN && message->GetInt32("key", 0) == B_F5_KEY)
   {
      bool is_stop = (message->GetInt32("modifiers", 0) & B_SHIFT_KEY) != 0;
      after_entries([this, is_stop] { is_stop ? studio_.build().stop_build() : studio_.build().build_and_debug(); });
      return;
   }

   BWindow::DispatchMessage(message, target);
}

void StudioWindow::MenusBeginning()
{
   // What is typed in a field is not in the page yet: undo enters it first, then takes it back. This is called for the
   // keyboard shortcuts too.
   if (undo_item_ != nullptr && dynamic_cast<BTextView*>(CurrentFocus()) != nullptr)
   {
      undo_item_->SetEnabled(true);
   }
}

void StudioWindow::MenusEnded()
{
   BAutolock guard(lock_);

   if (undo_item_ != nullptr)
   {
      undo_item_->SetEnabled(studio_.page().undo_label().has_value());
   }
}

void StudioWindow::MessageReceived(BMessage* message)
{
   switch (message->what)
   {
   case kRunTask:
      run_task(*message);
      break;

   case kChooseFile:
      after_entries([this] { studio_.games().choose_file(); });
      break;

   case kNewGame:
      after_entries([this] { studio_.games().new_game(); });
      break;

   case kOpenSample:
      after_entries([this] { studio_.games().open_sample(); });
      break;

   case kViewData:
      after_entries([this] { studio_.games().view_data_file(); });
      break;

   case kAddWorld:
      after_entries([this] { studio_.games().add_world(); });
      break;

   // From the file panel, the menu of recent files, the application, or files dropped on the window.
   case B_REFS_RECEIVED:
   case B_SIMPLE_DATA:
   {
      entry_ref file;

      if (message->FindRef("refs", &file) == B_OK)
      {
         after_entries([this, path = BPath(&file)] { studio_.games().open(path.Path()); });
      }

      break;
   }

   case kSave:
      after_entries([this] { save([this] { studio_.save_all(); }); });
      break;

   case kSavePage:
      after_entries([this]
      {
         save([this] { studio_.page().save(); });
         refresh_later();
      });
      break;

   case B_UNDO:
      after_entries([this] { studio_.page().undo(); });
      break;

   case B_REDO:
      after_entries([this] { studio_.page().redo(); });
      break;

   case kRefresh:
      is_refresh_due_ = false;
      refresh();
      break;

   case kFileChosen:
      host_.file_chosen(*message);
      break;

   case kShowPage:
   {
      int32 index = message->GetInt32(kEntry, 0);

      if (is_haiku() && studio_.file())
      {
         open_page(*studio_.pages()[static_cast<size_t>(index)]);
      }
      else if (!is_haiku())
      {
         page_list_->Select(index);
      }

      break;
   }

   case kShowProject:
      Activate();
      break;

   case kSetView:
      change_view(static_cast<StudioView>(message->GetInt32(kEntry, 0)));
      break;

   case kPageChosen:
   {
      int32 index = page_list_->CurrentSelection();

      if (index >= 0)
      {
         after_entries([this, index] { studio_.show_page(studio_.pages()[static_cast<size_t>(index)]->id()); });
      }

      break;
   }

   case kMenuUsed:
      if (std::function<void()> click = page_menus_->click_of(*message))
      {
         after_entries(std::move(click));
      }

      break;

   default:
      BWindow::MessageReceived(message);
      break;
   }
}

void StudioWindow::after_entries(std::function<void()> work)
{
   auto shown = page_views_.find(studio_.page().id());

   if (shown != page_views_.end())
   {
      shown->second->commit();
   }

   // The fields' entries are on their way as tasks already, so the work comes after them.
   dispatch_(std::move(work));
}

bool StudioWindow::QuitRequested()
{
   {
      BAutolock guard(lock_);

      if (!is_closing_ && studio_.dirty())
      {
         settle_changes([this]
         {
            is_closing_ = true;
            PostMessage(B_QUIT_REQUESTED);
         });
         return false;
      }

      is_closing_ = true;
      keep_place();
   }

   // The pages' windows look at the Studio, so they end first. The application ends with this one.
   end_page_windows();
   be_app->PostMessage(kStudioClosed);
   return true;
}

void StudioWindow::note_opened(const std::filesystem::path& file)
{
   entry_ref ref;

   if (get_ref_for_path(file.c_str(), &ref) == B_OK)
   {
      be_roster->AddToRecentDocuments(&ref, kSignature);
   }

   // The controls show what was open before: they start again.
   for (auto& [id, view] : page_views_)
   {
      view->RemoveSelf();
      delete view;
   }

   page_views_.clear();
   front_page_ = studio_.page().id();
   refresh_later();

   bool is_one_open = std::ranges::any_of(page_windows_, [](const auto& window) { return window.second->is_open(); });

   if (is_haiku() && !is_one_open)
   {
      open_last_pages();
   }
}

void StudioWindow::settle_changes(std::function<void()> then)
{
   if (!studio_.dirty())
   {
      then();
      return;
   }

   dialogs::ask_to_save(*this, [this, then = std::move(then)](dialogs::SaveAnswer answer)
   {
      if (answer == dialogs::SaveAnswer::Discard ||
          (answer == dialogs::SaveAnswer::Save && save([this] { studio_.save_all(); })))
      {
         then();
      }
   });
}

void StudioWindow::add_recent_files()
{
   recent_menu_->RemoveItems(0, recent_menu_->CountItems(), true);
   BMessage recent;
   be_roster->GetRecentDocuments(&recent, kRecentFiles, static_cast<const char*>(nullptr), kSignature);
   entry_ref file;

   for (int32 i = 0; recent.FindRef("refs", i, &file) == B_OK; i++)
   {
      if (BEntry(&file).Exists())
      {
         auto* opened = new BMessage(B_REFS_RECEIVED);
         opened->AddRef("refs", &file);
         recent_menu_->AddItem(new BMenuItem(BPath(&file).Path(), opened));
      }
   }

   recent_menu_->SetTargetForItems(this);
   recent_menu_->Superitem()->SetEnabled(recent_menu_->CountItems() > 0);
}

bool StudioWindow::save(const std::function<void()>& work)
{
   try
   {
      work();
      say("Saved");
      return true;
   }
   catch (const StudioError& e)
   {
      dialogs::tell("Not saved", e.what());
      return false;
   }
}

void StudioWindow::refresh_later()
{
   if (!is_refresh_due_)
   {
      is_refresh_due_ = true;
      PostMessage(kRefresh);
   }
}

void StudioWindow::refresh()
{
   bool is_dirty = studio_.dirty();

   // The Python editor names the file.
   std::string name = is_haiku() || !studio_.file() ? studio_.name() : studio_.file()->filename().string();
   SetTitle(message(name, is_dirty ? " *" : "", name.empty() ? "" : " - ", kAppName).c_str());
   save_item_->SetEnabled(is_dirty);
   add_world_item_->SetEnabled(studio_.has_game());
   add_recent_files();

   if (is_haiku())
   {
      show_page_buttons();
   }
   else
   {
      save_page_item_->SetEnabled(studio_.page().dirty());
      std::optional<std::string> undo = studio_.page().undo_label();
      std::optional<std::string> redo = studio_.page().redo_label();
      undo_item_->SetEnabled(undo.has_value());
      redo_item_->SetEnabled(redo.has_value());
      undo_item_->SetLabel(("Undo " + undo.value_or("")).c_str());
      redo_item_->SetLabel(("Redo " + redo.value_or("")).c_str());
      mark_changed_pages();
   }

   // Without a game the project's window shows how to open one.
   bool has_page = !is_haiku() || !studio_.file();
   set_shown(*page_list_, !is_haiku() && studio_.pages().size() > 1);
   set_shown(*page_grid_, !has_page);
   set_shown(*page_place_, has_page);
   page_menu_->Superitem()->SetEnabled(!is_haiku() || studio_.file());

   if (has_page)
   {
      show_page();
   }

   show_page_menus();
   show_build();
}

void StudioWindow::show_page_buttons()
{
   for (size_t i = 0; i < page_buttons_.size(); i++)
   {
      const StudioPage& page = *studio_.pages()[i];
      std::string title = page.title() + (page.dirty() ? " *" : "");

      if (title != page_buttons_[i]->Label())
      {
         page_buttons_[i]->SetLabel(title.c_str());
      }
   }

   for (auto& [id, window] : page_windows_)
   {
      window->refresh_later();
   }

   // A page may bring another one to the front.
   if (studio_.file() && studio_.page().id() != front_page_)
   {
      open_page(studio_.page());
   }
}

void StudioWindow::mark_changed_pages()
{
   for (size_t i = 0; i < studio_.pages().size(); i++)
   {
      const StudioPage& page = *studio_.pages()[i];
      std::string title = page.title() + (page.dirty() ? " *" : "");
      auto* item = static_cast<BStringItem*>(page_list_->ItemAt(static_cast<int32>(i)));

      if (title != item->Text())
      {
         item->SetText(title.c_str());
         page_list_->InvalidateItem(static_cast<int32>(i));
      }
   }
}

void StudioWindow::show_build()
{
   BuildPanel& build = studio_.build();
   build_buttons_->show(expanded(build.buttons()));

   if (build.is_shown())
   {
      build_log_->show(expanded(build.view()));
   }

   if (build.is_shown() == build_log_->IsHidden(build_log_))
   {
      set_shown(*build_log_, build.is_shown());

      // The project's window grows for the log, and shrinks again.
      if (is_haiku())
      {
         ResizeToPreferred();
      }
   }
}

void StudioWindow::show_page()
{
   StudioPage& page = studio_.page();
   NodeView*& view = page_views_[page.id()];

   if (view == nullptr)
   {
      view = new NodeView(dispatch_);
      page_place_->AddChild(view);
   }

   Recorder::Clock::time_point start = Recorder::Clock::now();
   Node content = expanded(page.view());
   Recorder::Clock::time_point built = Recorder::Clock::now();
   view->show(content);
   studio_.recorder().note(page.id(), built - start, Recorder::Clock::now() - built);
   auto* cards = static_cast<BCardLayout*>(page_place_->GetLayout());
   int32 card = cards->IndexOfView(view);

   if (cards->VisibleIndex() != card)
   {
      cards->SetVisibleItem(card);
      constexpr bool kWithDescendants = true;
      view->InvalidateLayout(kWithDescendants);
   }

   for (size_t i = 0; i < studio_.pages().size(); i++)
   {
      if (studio_.pages()[i].get() == &page && page_list_->CurrentSelection() != static_cast<int32>(i))
      {
         page_list_->Select(static_cast<int32>(i));
      }
   }
}

void StudioWindow::show_page_menus()
{
   std::vector<PageMenu> menus = is_haiku() ? std::vector<PageMenu>() : studio_.page().menus();
   menus.push_back(studio_.build().menu());
   menus.push_back(studio_.help_menu());
   page_menus_->show(std::move(menus));
}

void StudioWindow::say(const std::string& line)
{
   status_->say(line);

   // The user looks at the page's window.
   if (auto front = page_windows_.find(front_page_); front != page_windows_.end())
   {
      front->second->say(line);
   }
}

} // namespace jasper::app
