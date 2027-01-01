/// @file
/// What the user is asked before the application opens for the first time.
#pragma once

#include <RadioButton.h>
#include <Window.h>

#include "settings/view_setting.h"

namespace jasper::app
{

/// Tells the application which view was chosen, in the field "view".
inline constexpr uint32 kViewChosen = 'jVch';
inline constexpr const char* kViewField = "view";

/// Offers the two views. Closing it without a choice ends the application.
class ViewChoiceWindow : public BWindow
{
public:
   ViewChoiceWindow();

   void MessageReceived(BMessage* message) override;
   bool QuitRequested() override;

private:
   BRadioButton* haiku_;
   BRadioButton* python_;
   bool is_chosen_ = false;
};

} // namespace jasper::app
