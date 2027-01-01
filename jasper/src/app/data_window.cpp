/// @file
/// See data_window.h.
#include "data_window.h"

#include <LayoutBuilder.h>

#include "tasks.h"

namespace jasper::app
{

namespace
{

/// The window's first size, in widths of the letter m.
constexpr float kWidth = 70;
constexpr float kHeight = 50;

} // namespace

DataWindow::DataWindow(const BWindow& owner, JsonFile file) :
   BWindow(BRect(), JsonFilePanel::kTitle, B_TITLED_WINDOW, B_ASYNCHRONOUS_CONTROLS | B_AUTO_UPDATE_SIZE_LIMITS),
   host_(*this), panel_(std::move(file)), view_(new NodeView([this](std::function<void()> work)
   {
      send_task(BMessenger(this), [work = std::move(work)](const BMessage&) { work(); });
   }))
{
   BLayoutBuilder::Group<>(this, B_VERTICAL)
      .SetInsets(B_USE_WINDOW_SPACING)
      .Add(view_);

   panel_.set_host(&host_);
   panel_.on_change = [this] { show_file(); };
   show_file();

   float unit = be_plain_font->StringWidth("m");
   ResizeTo(kWidth * unit, kHeight * unit);
   CenterIn(owner.Frame());
}

DataWindow::~DataWindow()
{
   // Its controls look at the panel, so they go first.
   view_->RemoveSelf();
   delete view_;
}

void DataWindow::MessageReceived(BMessage* message)
{
   switch (message->what)
   {
   case kRunTask:
      run_task(*message);
      break;

   case kFileChosen:
      host_.file_chosen(*message);
      break;

   default:
      BWindow::MessageReceived(message);
      break;
   }
}

void DataWindow::show_file()
{
   view_->show(expanded(panel_.view()));
}

} // namespace jasper::app
