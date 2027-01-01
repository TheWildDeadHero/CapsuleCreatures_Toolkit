/// @file
/// See studio_window.h.
#include "studio_window.h"

#include <algorithm>

#include <Application.h>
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
#include "errors.h"
#include "page_item.h"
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

/// Files the menu of recent ones lists.
constexpr int32 kRecentFiles = 10;

/// Microseconds a line stays in the status bar, and how often its end is told.
constexpr bigtime_t kSaidFor = 6'000'000;
constexpr int32 kOnce = 1;

constexpr uint32 kChooseFile = 'jOpn';
constexpr uint32 kNewGame = 'jNew';
constexpr uint32 kOpenSample = 'jSam';
constexpr uint32 kAddWorld = 'jAdd';
constexpr uint32 kViewData = 'jDat';
constexpr uint32 kSave = 'jSav';
constexpr uint32 kSavePage = 'jSvP';
constexpr uint32 kShowPage = 'jShw';

constexpr uint32 kRefresh = 'jRef';
constexpr uint32 kForgetSaid = 'jFor';
constexpr uint32 kPageChosen = 'jPag';
constexpr uint32 kMenuUsed = 'jMnu';

/// Field with the number of a menu entry, or of a page.
constexpr const char* kEntry = "entry";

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

} // namespace

StudioWindow::StudioWindow() :
   BWindow(BRect(), kAppName, B_TITLED_WINDOW, B_ASYNCHRONOUS_CONTROLS | B_AUTO_UPDATE_SIZE_LIMITS), host_(*this),
   studio_(&host_, ProgramFiles::in(data_folder()), settings_file()), dispatch_([this](std::function<void()> work)
   {
      send_task(BMessenger(this), [work = std::move(work)](const BMessage&) { work(); });
   }),
   menus_(new BMenuBar("menus")), page_list_(new BListView("pages")), page_place_(new BView("page place", 0)),
   build_buttons_(new NodeView(dispatch_)), build_log_(new NodeView(dispatch_)),
   status_(new BStringView("status", ""))
{
   status_->SetTruncation(B_TRUNCATE_END);
   status_->SetExplicitMinSize(BSize(0, B_SIZE_UNSET));
   status_->SetExplicitMaxSize(BSize(B_SIZE_UNLIMITED, B_SIZE_UNSET));
   page_place_->SetLayout(new BCardLayout());

   // A page that needs more height than there is must not push the status bar out of the window.
   page_place_->SetExplicitMinSize(BSize(B_SIZE_UNSET, 0));
   build_buttons_->SetExplicitMaxSize(BSize(B_SIZE_UNLIMITED, B_SIZE_UNSET));
   build_log_->Hide();
   add_menus();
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

   float unit = be_plain_font->StringWidth("m");
   GetLayout()->SetExplicitMinSize(BSize(kSmallestWidth * unit, kSmallestHeight * unit));
   ResizeTo(kStartWidth * unit, kStartHeight * unit);
   refresh();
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

void StudioWindow::add_pages()
{
   for (const std::unique_ptr<StudioPage>& page : studio_.pages())
   {
      page_list_->AddItem(new PageItem(page->title().c_str()));
   }

   page_list_->SetSelectionMessage(new BMessage(kPageChosen));
   page_list_->SetExplicitMinSize(BSize(character_width(kPageListWidth), B_SIZE_UNSET));
   page_list_->SetExplicitMaxSize(BSize(character_width(kPageListWidth), B_SIZE_UNLIMITED));

   // One page needs no list.
   if (studio_.pages().size() == 1)
   {
      page_list_->Hide();
   }
}

void StudioWindow::add_menus()
{
   recent_menu_ = new BMenu("Open recent");
   add_world_item_ = new BMenuItem("Add world to game" B_UTF8_ELLIPSIS, new BMessage(kAddWorld));
   auto* page_menu = new BMenu("Go to page");

   for (size_t i = 0; i < studio_.pages().size(); i++)
   {
      auto* shown = new BMessage(kShowPage);
      shown->AddInt32(kEntry, static_cast<int32>(i));
      page_menu->AddItem(new BMenuItem(studio_.pages()[i]->title().c_str(), shown, static_cast<char>('1' + i)));
   }

   save_page_item_ = new BMenuItem("Save", new BMessage(kSavePage), 'S');
   save_item_ = new BMenuItem("Save all", new BMessage(kSave), 'S', B_SHIFT_KEY);
   undo_item_ = new BMenuItem("Undo", new BMessage(B_UNDO), 'Z');
   redo_item_ = new BMenuItem("Redo", new BMessage(B_REDO), 'Z', B_SHIFT_KEY);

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
         .AddItem(page_menu)
         .AddSeparator()
         .AddItem("Quit", B_QUIT_REQUESTED, 'Q')
      .End()
      .AddMenu("Edit")
         .AddItem(undo_item_)
         .AddItem(redo_item_)
      .End();
}

void StudioWindow::fit_to_screen()
{
   BRect screen = BScreen(this).Frame();
   ResizeTo(std::min(Frame().Width(), screen.Width()), std::min(Frame().Height(), screen.Height()));
   CenterOnScreen();
   MoveOnScreen(B_MOVE_IF_PARTIALLY_OFFSCREEN);
}

void StudioWindow::DispatchMessage(BMessage* message, BHandler* target)
{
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
   if (dynamic_cast<BTextView*>(CurrentFocus()) != nullptr)
   {
      undo_item_->SetEnabled(true);
   }
}

void StudioWindow::MenusEnded()
{
   undo_item_->SetEnabled(studio_.page().undo_label().has_value());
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

   case kForgetSaid:
      status_->SetText("");
      break;

   case kFileChosen:
      host_.file_chosen(*message);
      break;

   case kShowPage:
      page_list_->Select(message->GetInt32(kEntry, 0));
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
   {
      size_t entry = static_cast<size_t>(message->GetInt32(kEntry, 0));

      if (entry < menu_clicks_.size())
      {
         after_entries(menu_clicks_[entry]);
      }

      break;
   }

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
   if (!is_closing_ && studio_.dirty())
   {
      settle_changes([this]
      {
         is_closing_ = true;
         PostMessage(B_QUIT_REQUESTED);
      });
      return false;
   }

   // The application ends with its window.
   be_app->PostMessage(B_QUIT_REQUESTED);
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
   refresh_later();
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
   std::string file = studio_.file() ? studio_.file()->filename().string() : "";
   SetTitle(message(file, is_dirty ? " *" : "", file.empty() ? "" : " - ", kAppName).c_str());
   save_item_->SetEnabled(is_dirty);
   save_page_item_->SetEnabled(studio_.page().dirty());
   mark_changed_pages();
   add_world_item_->SetEnabled(studio_.has_game());

   std::optional<std::string> undo = studio_.page().undo_label();
   std::optional<std::string> redo = studio_.page().redo_label();
   undo_item_->SetEnabled(undo.has_value());
   redo_item_->SetEnabled(redo.has_value());
   undo_item_->SetLabel(("Undo " + undo.value_or("")).c_str());
   redo_item_->SetLabel(("Redo " + redo.value_or("")).c_str());
   add_recent_files();
   show_page();
   show_page_menus();
   show_build();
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
      build.is_shown() ? build_log_->Show() : build_log_->Hide();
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
   std::vector<PageMenu> menus = studio_.page().menus();
   menus.push_back(studio_.build().menu());
   menus.push_back(studio_.help_menu());
   menu_clicks_.clear();

   for (const PageMenu& menu : menus)
   {
      note_clicks(menu.entries);
   }

   // Menus that look the same stay: the user may have one open.
   bool is_same = std::equal(menus.begin(), menus.end(), shown_menus_.begin(), shown_menus_.end(),
                             [](const PageMenu& a, const PageMenu& b)
   {
      return a.title == b.title && looks_same(a.entries, b.entries);
   });

   if (is_same)
   {
      return;
   }

   for (BMenuItem* menu : page_menus_)
   {
      menus_->RemoveItem(menu);
      delete menu;
   }

   page_menus_.clear();
   shown_menus_ = std::move(menus);
   filled_entries_ = 0;

   for (const PageMenu& page_menu : shown_menus_)
   {
      auto* menu = new BMenu(page_menu.title.c_str());
      fill_menu(*menu, page_menu.entries);
      page_menus_.push_back(new BMenuItem(menu));
      menus_->AddItem(page_menus_.back());
   }
}

void StudioWindow::note_clicks(const std::vector<MenuEntry>& entries)
{
   for (const MenuEntry& entry : entries)
   {
      if (!entry.entries.empty())
      {
         note_clicks(entry.entries);
      }
      else if (!entry.label.empty())
      {
         menu_clicks_.push_back(entry.click);
      }
   }
}

void StudioWindow::fill_menu(BMenu& menu, const std::vector<MenuEntry>& entries)
{
   for (const MenuEntry& entry : entries)
   {
      if (entry.label.empty())
      {
         menu.AddSeparatorItem();
         continue;
      }

      BMenuItem* item;

      if (entry.entries.empty())
      {
         // The number is the entry's place in menu_clicks_, which note_clicks() fills in the same order.
         auto* used = new BMessage(kMenuUsed);
         used->AddInt32(kEntry, filled_entries_++);
         bool has_shift = entry.shortcut >= 'A' && entry.shortcut <= 'Z';
         item = new BMenuItem(entry.label.c_str(), used, entry.shortcut, has_shift ? B_SHIFT_KEY : 0);
      }
      else
      {
         auto* inside = new BMenu(entry.label.c_str());
         fill_menu(*inside, entry.entries);
         item = new BMenuItem(inside);
      }

      item->SetMarked(entry.is_ticked);
      item->SetEnabled(entry.is_enabled);
      menu.AddItem(item);
   }
}

void StudioWindow::say(const std::string& line)
{
   status_->SetText(line.c_str());

   // A new line gets its whole time: the older line's runner ends here.
   BMessage forget(kForgetSaid);
   said_ = std::make_unique<BMessageRunner>(BMessenger(this), &forget, kSaidFor, kOnce);
}

} // namespace jasper::app
