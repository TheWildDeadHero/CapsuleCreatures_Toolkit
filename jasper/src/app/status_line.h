/// @file
/// The line at the bottom of a window that says what just happened.
#pragma once

#include <memory>
#include <string>

#include <MessageRunner.h>
#include <StringView.h>

namespace jasper::app
{

/// Shows a line for a while. Any thread may hand it one.
class StatusLine : public BStringView
{
public:
   StatusLine();

   void MessageReceived(BMessage* message) override;

   /// Shows a line from now on, until it is old.
   void say(const std::string& line);

private:
   std::unique_ptr<BMessageRunner> forget_;   ///< Empties the line after a while.
};

} // namespace jasper::app
