/// @file
/// See status_line.h.
#include "status_line.h"

#include <Messenger.h>

namespace jasper::app
{

namespace
{

/// Microseconds a line stays, and how often its end is told.
constexpr bigtime_t kSaidFor = 6'000'000;
constexpr int32 kOnce = 1;

constexpr uint32 kSay = 'jSay';
constexpr uint32 kForget = 'jFor';
constexpr const char* kLine = "line";

} // namespace

StatusLine::StatusLine() : BStringView("status", "")
{
   SetTruncation(B_TRUNCATE_END);
   SetExplicitMinSize(BSize(0, B_SIZE_UNSET));
   SetExplicitMaxSize(BSize(B_SIZE_UNLIMITED, B_SIZE_UNSET));
}

void StatusLine::say(const std::string& line)
{
   BMessage said(kSay);
   said.AddString(kLine, line.c_str());
   BMessenger(this).SendMessage(&said);
}

void StatusLine::MessageReceived(BMessage* message)
{
   switch (message->what)
   {
   case kSay:
   {
      SetText(message->GetString(kLine, ""));

      // A new line gets its whole time: the older line's runner ends here.
      BMessage forget(kForget);
      forget_ = std::make_unique<BMessageRunner>(BMessenger(this), &forget, kSaidFor, kOnce);
      break;
   }

   case kForget:
      SetText("");
      break;

   default:
      BStringView::MessageReceived(message);
      break;
   }
}

} // namespace jasper::app
