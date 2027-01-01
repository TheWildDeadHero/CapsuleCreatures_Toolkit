/// @file
/// The application: starts the window and passes it the files it is asked to open.
#include <Application.h>
#include <Entry.h>

#include "studio_window.h"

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
      window_->fit_to_screen();
      window_->Show();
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
   StudioWindow* window_;
};

} // namespace

int main()
{
   StudioApplication().Run();
   return 0;
}
