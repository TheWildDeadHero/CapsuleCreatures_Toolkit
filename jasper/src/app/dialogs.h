/// @file
/// The questions the editor asks. None of them waits: the answer is handed to a function that runs in the window that
/// asked. A cancelled question calls nothing.
#pragma once

#include <functional>
#include <string>
#include <vector>

#include <Window.h>

#include "compilers/colors.h"

namespace jasper::app::dialogs
{

/// What to do with unsaved changes.
enum class SaveAnswer
{
   Cancel,
   Discard,
   Save,
};

/// Dialogs appear over this window from now on, also when another one asks. It must live until another is named.
void set_front(BWindow& window);

/// Where a dialog appears: the frame of the window in front, or of the one that asks.
BRect front_frame(const BWindow& owner);

/// Shows a message.
void tell(const std::string& title, const std::string& text);

/// Asks whether to go ahead.
void confirm(BWindow& owner, const std::string& title, const std::string& question, const std::string& action,
             std::function<void()> then);

/// Asks what to do with unsaved changes (this one also reports Cancel).
void ask_to_save(BWindow& owner, std::function<void(SaveAnswer)> then);

/// Asks for a name; never hands over an empty one.
void ask_name(BWindow& owner, const std::string& title, const std::string& label, const std::string& start,
              std::function<void(std::string)> then);

/// Asks for one of some choices; hands over its index.
void ask_choice(BWindow& owner, const std::string& title, const std::string& label,
                const std::vector<std::string>& choices, std::function<void(int)> then);

/// Asks for any number of some names.
void ask_names(BWindow& owner, const std::string& title, const std::string& label,
               const std::vector<std::string>& names, const std::vector<std::string>& ticked,
               std::function<void(std::vector<std::string>)> then);

/// Asks for a color.
void ask_color(BWindow& owner, const std::string& title, Rgb start, std::function<void(Rgb)> then);

} // namespace jasper::app::dialogs
