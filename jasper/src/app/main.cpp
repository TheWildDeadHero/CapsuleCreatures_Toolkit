/// @file
/// The application: starts the window and passes it the files it is asked to open.
#include <Application.h>
#include <Entry.h>

#include "studio_window.h"
#include "view_choice_window.h"

namespace
{

using namespace jasper::app;

class StudioApplication : public BApplication
{
public:
   StudioApplication() : BApplication(kSignature), window_(new StudioWindow())
   {
   }

   void ReadyToRun() override
   {
      if (std::optional<jasper::StudioView> view = window_->chosen())
      {
         start(*view);
      }
      else
      {
         (new ViewChoiceWindow())->Show();
      }
   }

   void MessageReceived(BMessage* message) override
   {
      switch (message->what)
      {
      case kViewChosen:
         start(static_cast<jasper::StudioView>(message->GetInt32(kViewField, 0)));
         break;

      case kStudioClosed:
         is_closed_ = true;
         PostMessage(B_QUIT_REQUESTED);
         break;

      default:
         BApplication::MessageReceived(message);
         break;
      }
   }

   /// The main window asks about unsaved changes and ends the others, so it is asked first.
   bool QuitRequested() override
   {
      if (is_started_ && !is_closed_)
      {
         BMessenger(window_).SendMessage(B_QUIT_REQUESTED);
         return false;
      }

      return BApplication::QuitRequested();
   }

   /// Files opened with the application, from Tracker.
   void RefsReceived(BMessage* message) override
   {
      BMessenger(window_).SendMessage(message);
   }

   /// Files named on the command line.
   void ArgvReceived(int32 count, char** arguments) override
   {
      entry_ref file;

      // The first argument is the program itself.
      if (count > 1 && get_ref_for_path(arguments[1], &file) == B_OK)
      {
         BMessage opened(B_REFS_RECEIVED);
         opened.AddRef("refs", &file);
         BMessenger(window_).SendMessage(&opened);
      }
   }

private:
   void start(jasper::StudioView view)
   {
      is_started_ = true;
      window_->start(view);
   }

   StudioWindow* window_;
   bool is_started_ = false;
   bool is_closed_ = false;
};

} // namespace

int main()
{
   StudioApplication().Run();
   return 0;
}
