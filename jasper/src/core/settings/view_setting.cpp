/// @file
/// See view_setting.h.
#include "settings/view_setting.h"

#include <sstream>

#include "text.h"

namespace jasper
{

namespace
{

constexpr const char* kView = "view";
constexpr const char* kHaikuView = "haiku";
constexpr const char* kPythonView = "python";
constexpr const char* kOpenWindows = "open windows";

std::string place_name(std::string_view window)
{
   return message("window ", window);
}

} // namespace

std::optional<StudioView> chosen_view(const UserSettings& settings)
{
   std::string chosen = settings.text(kView);

   if (chosen == kHaikuView)
   {
      return StudioView::Haiku;
   }

   return chosen == kPythonView ? std::optional(StudioView::Python) : std::nullopt;
}

void choose_view(UserSettings& settings, StudioView view)
{
   settings.set(kView, view == StudioView::Haiku ? kHaikuView : kPythonView);
}

std::optional<WindowPlace> window_place(const UserSettings& settings, std::string_view window)
{
   std::istringstream kept(settings.text(place_name(window)));
   WindowPlace place;

   // A window without a size would not be seen.
   return kept >> place.left >> place.top >> place.width >> place.height && place.width > 0 && place.height > 0
             ? std::optional(place)
             : std::nullopt;
}

void keep_window_place(UserSettings& settings, std::string_view window, const WindowPlace& place)
{
   settings.set(place_name(window), message(place.left, " ", place.top, " ", place.width, " ", place.height));
}

std::vector<std::string> open_windows(const UserSettings& settings)
{
   std::istringstream kept(settings.text(kOpenWindows));
   std::vector<std::string> pages;
   std::string page;

   while (kept >> page)
   {
      pages.push_back(page);
   }

   return pages;
}

void keep_open_windows(UserSettings& settings, const std::vector<std::string>& pages)
{
   settings.set(kOpenWindows, join(pages, " "));
}

} // namespace jasper
