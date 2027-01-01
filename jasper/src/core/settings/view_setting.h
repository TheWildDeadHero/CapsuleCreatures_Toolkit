/// @file
/// How the user wants the Studio arranged, and where its windows stood: kept with the other settings.
#pragma once

#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "settings/user_settings.h"

namespace jasper
{

/// How the application is arranged.
enum class StudioView
{
   Haiku,    ///< A project window, and a window for each page.
   Python,   ///< Everything in one window, as in the Python editor.
};

/// The arrangement chosen, or nothing while the user has not been asked.
std::optional<StudioView> chosen_view(const UserSettings& settings);
void choose_view(UserSettings& settings, StudioView view);

/// A window's place on the screen, in pixels.
struct WindowPlace
{
   int left = 0;
   int top = 0;
   int width = 0;
   int height = 0;

   bool operator==(const WindowPlace&) const = default;
};

/// Where a window stood when it was last closed, or nothing.
/// @param window  the window's name, such as its page's id
std::optional<WindowPlace> window_place(const UserSettings& settings, std::string_view window);
void keep_window_place(UserSettings& settings, std::string_view window, const WindowPlace& place);

/// The pages whose windows were open last, by id.
std::vector<std::string> open_windows(const UserSettings& settings);
void keep_open_windows(UserSettings& settings, const std::vector<std::string>& pages);

} // namespace jasper
