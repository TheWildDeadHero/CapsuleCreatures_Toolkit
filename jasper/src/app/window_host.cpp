/// @file
/// See window_host.h.
#include "window_host.h"

#include <algorithm>
#include <cstring>
#include <string_view>

#include <Bitmap.h>
#include <Button.h>
#include <Clipboard.h>
#include <Entry.h>
#include <LayoutBuilder.h>
#include <MessageRunner.h>
#include <Path.h>
#include <Roster.h>
#include <TranslationUtils.h>

#include "dialogs.h"
#include "errors.h"
#include "maps/image_bitmap.h"
#include "panels/node_view.h"
#include "sound_output.h"
#include "tasks.h"
#include "text.h"

namespace jasper::app
{

namespace
{

using Paths = std::vector<std::filesystem::path>;

constexpr uint32 kAccept = 'jAcc';

/// Characters a form is wide at least.
constexpr float kFormWidth = 46;

/// Ending of the pictures the core reads.
constexpr const char* kPngEnding = "png";

/// Microseconds in a second.
constexpr double kMicroseconds = 1'000'000;

/// Shows folders and files with certain endings.
class EndingFilter : public BRefFilter
{
public:
   explicit EndingFilter(const std::vector<std::string>& extensions) : extensions_(extensions)
   {
   }

   bool Filter(const entry_ref* ref, BNode* node, struct stat_beos*, const char*) override
   {
      return node->IsDirectory() || node->IsSymLink() || extensions_.empty() ||
             std::ranges::any_of(extensions_, [&](const std::string& extension)
      {
         return std::string_view(ref->name).ends_with("." + extension);
      });
   }

private:
   std::vector<std::string> extensions_;
};

/// A dialog that shows a panel. The dialog has a thread of its own but the panel belongs to the page's window: what the
/// user does goes there as a task, and what the panel shows then comes back as one.
class PanelDialog : public BWindow
{
public:
   PanelDialog(BWindow& owner, const std::string& title, std::shared_ptr<Panel> form, const std::string& action,
               std::function<void()> then) :
      BWindow(BRect(), title.c_str(), B_TITLED_WINDOW_LOOK, B_MODAL_APP_WINDOW_FEEL,
              B_NOT_ZOOMABLE | B_ASYNCHRONOUS_CONTROLS | B_AUTO_UPDATE_SIZE_LIMITS | B_CLOSE_ON_ESCAPE),
      owner_(&owner), form_(std::move(form)), then_(std::move(then)),
      // Every task holds the panel, so it is still there when the dialog has closed.
      content_(new NodeView([target = BMessenger(&owner), panel = form_](std::function<void()> work)
      {
         send_task(target, [panel, work = std::move(work)](const BMessage&) { work(); });
      }))
   {
      auto* accept = new BButton("accept", action.c_str(), new BMessage(kAccept));
      auto* cancel = new BButton("cancel", "Cancel", new BMessage(B_QUIT_REQUESTED));
      content_->show(expanded(form_->view()));
      content_->SetExplicitMinSize(BSize(std::max(character_width(kFormWidth), content_->MinSize().width),
                                         B_SIZE_UNSET));

      BLayoutBuilder::Group<>(this, B_VERTICAL)
         .SetInsets(B_USE_WINDOW_SPACING)
         .Add(content_)
         .AddGroup(B_HORIZONTAL)
            .AddGlue()
            .Add(cancel)
            .Add(accept)
         .End();

      SetDefaultButton(accept);
      CenterIn(dialogs::front_frame(owner));
      form_->on_change = [here = BMessenger(this), panel = form_.get(), content = content_]
      {
         send_task(here, [content, node = expanded(panel->view())](const BMessage&) { content->show(node); });
      };
   }

   void MessageReceived(BMessage* message) override
   {
      switch (message->what)
      {
      case kRunTask:
         run_task(*message);
         break;

      case kAccept:
         // What was typed goes first.
         content_->commit();
         send_task(owner_, [panel = form_, then = then_](const BMessage&)
         {
            panel->on_change = nullptr;
            then();
         });
         PostMessage(B_QUIT_REQUESTED);
         break;

      default:
         BWindow::MessageReceived(message);
         break;
      }
   }

private:
   BMessenger owner_;
   std::shared_ptr<Panel> form_;
   std::function<void()> then_;
   NodeView* content_;
};

/// Work that waits. A cancelled one still gets its message, which then does nothing.
class DelayedWork : public WaitingWork
{
public:
   explicit DelayedWork(std::function<void()> work) : work_(std::move(work))
   {
   }

   void cancel() override
   {
      work_ = nullptr;
   }

   void run()
   {
      if (std::function<void()> work = std::exchange(work_, nullptr))
      {
         work();
      }
   }

private:
   std::function<void()> work_;
};

} // namespace

struct WindowHost::FileDialog
{
   EndingFilter filter;
   FileQuestion question;
   std::function<void(Paths)> then;
   std::unique_ptr<BFilePanel> panel;
};

WindowHost::WindowHost(BWindow& window) : window_(window)
{
}

WindowHost::~WindowHost()
{
   collect_helpers(true);
}

void WindowHost::collect_helpers(bool is_last)
{
   std::erase_if(helpers_, [is_last](Helper& helper)
   {
      bool is_over = is_last || *helper.is_done;

      if (is_over)
      {
         helper.thread.join();
      }

      return is_over;
   });
}

void WindowHost::work_beside(std::function<void()> work, std::function<void()> then)
{
   collect_helpers(false);
   auto is_done = std::make_shared<std::atomic<bool>>(false);
   std::thread thread([work = std::move(work), then = std::move(then), is_done, window = BMessenger(&window_)]
   {
      work();
      send_task(window, [then](const BMessage&) { then(); });
      *is_done = true;
   });
   helpers_.push_back({std::move(thread), is_done});
}

void WindowHost::tell(const std::string& title, const std::string& message)
{
   dialogs::tell(title, message);
}

void WindowHost::confirm(const std::string& title, const std::string& question, const std::string& action,
                         std::function<void()> then)
{
   dialogs::confirm(window_, title, question, action, std::move(then));
}

void WindowHost::ask_text(const std::string& title, const std::string& label, const std::string& start,
                          std::function<void(std::string)> then)
{
   dialogs::ask_name(window_, title, label, start, std::move(then));
}

void WindowHost::ask_color(const std::string& title, Rgb start, std::function<void(Rgb)> then)
{
   dialogs::ask_color(window_, title, start, std::move(then));
}

void WindowHost::show_form(const std::string& title, std::shared_ptr<Panel> form, const std::string& action,
                           std::function<void()> then)
{
   (new PanelDialog(window_, title, std::move(form), action, std::move(then)))->Show();
}

/// What goes on with a single file, as it is asked for any number.
static std::function<void(Paths)> with_first(std::function<void(std::filesystem::path)> then)
{
   return [then = std::move(then)](const Paths& paths) { then(paths.front()); };
}

void WindowHost::ask_file(file_panel_mode mode, uint32 kind, bool is_several, const FileQuestion& question,
                          std::function<void(Paths)> then)
{
   files_ = std::make_unique<FileDialog>(FileDialog{EndingFilter(question.extensions), question, std::move(then), {}});
   BMessenger here(&window_);
   BMessage chosen(kFileChosen);

   // Above a form that asks for the file.
   constexpr bool kModal = true;
   files_->panel = std::make_unique<BFilePanel>(mode, &here, nullptr, kind, is_several, &chosen, &files_->filter,
                                                kModal);

   if (!question.folder.empty())
   {
      files_->panel->SetPanelDirectory(question.folder.c_str());
   }

   if (mode == B_SAVE_PANEL)
   {
      files_->panel->SetSaveText(question.name.c_str());
   }

   files_->panel->Window()->SetTitle(question.title.c_str());
   files_->panel->Show();
}

void WindowHost::open_file(const FileQuestion& question, std::function<void(std::filesystem::path)> then)
{
   ask_file(B_OPEN_PANEL, B_FILE_NODE, false, question, with_first(std::move(then)));
}

void WindowHost::open_files(const FileQuestion& question, std::function<void(Paths)> then)
{
   ask_file(B_OPEN_PANEL, B_FILE_NODE, true, question, std::move(then));
}

void WindowHost::save_file(const FileQuestion& question, std::function<void(std::filesystem::path)> then)
{
   ask_file(B_SAVE_PANEL, B_FILE_NODE, false, question, with_first(std::move(then)));
}

void WindowHost::choose_folder(const FileQuestion& question, std::function<void(std::filesystem::path)> then)
{
   ask_file(B_OPEN_PANEL, B_DIRECTORY_NODE, false, question, with_first(std::move(then)));
}

void WindowHost::file_chosen(const BMessage& message)
{
   entry_ref ref;
   Paths paths;

   if (files_ == nullptr || !files_->then)
   {
      return;
   }

   // A dialog that opens gives the file; one that saves gives the folder and a name.
   for (int32 i = 0; message.FindRef("refs", i, &ref) == B_OK; i++)
   {
      paths.emplace_back(BPath(&ref).Path());
   }

   if (paths.empty() && message.FindRef("directory", &ref) == B_OK)
   {
      std::filesystem::path& path = paths.emplace_back(BPath(&ref).Path());
      path /= message.GetString("name", "");

      if (!path.has_extension() && !files_->question.extensions.empty())
      {
         path += "." + files_->question.extensions.front();
      }
   }

   if (!paths.empty())
   {
      std::exchange(files_->then, nullptr)(std::move(paths));
   }
}

void WindowHost::copy_text(const std::string& text)
{
   if (be_clipboard->Lock())
   {
      be_clipboard->Clear();
      be_clipboard->Data()->AddData("text/plain", B_MIME_TYPE, text.data(), static_cast<ssize_t>(text.size()));
      be_clipboard->Commit();
      be_clipboard->Unlock();
   }
}

std::shared_ptr<WaitingWork> WindowHost::play_sound(const PlayableSound& sound)
{
   return std::make_shared<SoundOutput>(sound);
}

void WindowHost::open_outside(const std::filesystem::path& path)
{
   entry_ref ref;
   status_t status = get_ref_for_path(path.c_str(), &ref);

   if (status == B_OK)
   {
      status = be_roster->Launch(&ref);
   }

   if (status != B_OK && status != B_ALREADY_RUNNING)
   {
      throw FileError(message("can't open ", path.filename().string(), ": ", strerror(status)));
   }
}

std::vector<std::string> WindowHost::picture_endings() const
{
   return {kPngEnding, "bmp", "gif", "jpg", "jpeg", "ppm"};
}

PixelImage WindowHost::read_picture(const std::filesystem::path& path) const
{
   // The engine's own reader keeps the colors of a PNG file as its tools see them.
   if (lowered(path.extension().string()) == message(".", kPngEnding))
   {
      return PanelHost::read_picture(path);
   }

   std::unique_ptr<BBitmap> read(BTranslationUtils::GetBitmap(path.c_str()));
   std::optional<PixelImage> picture = read != nullptr ? to_pixels(*read) : std::nullopt;

   if (!picture)
   {
      throw DocumentError(message(path.filename().string(), " is no picture of a known kind"));
   }

   return *std::move(picture);
}

std::shared_ptr<WaitingWork> WindowHost::later(double seconds, std::function<void()> work)
{
   auto waiting = std::make_shared<DelayedWork>(std::move(work));
   constexpr int32 kOnce = 1;
   std::unique_ptr<BMessage> due(new_task_message([waiting](const BMessage&) { waiting->run(); }));
   BMessageRunner::StartSending(BMessenger(&window_), due.get(), static_cast<bigtime_t>(seconds * kMicroseconds),
                                kOnce);
   return waiting;
}

} // namespace jasper::app
