/// @file
/// See icons.h.
#include "icons.h"

#include <string>

#include <Application.h>
#include <Autolock.h>
#include <ControlLook.h>
#include <IconUtils.h>
#include <Locker.h>
#include <Resources.h>

namespace jasper::app
{

namespace
{

/// Type of the icons in the resources: Haiku's vector format.
constexpr type_code kVectorIcon = 'VICN';

/// Size of the icons on buttons.
constexpr int32 kButtonIcon = 16;

/// Every window has its own thread, and the resources are shared without a lock of their own.
BLocker& resources_lock()
{
   static BLocker lock("icons");
   return lock;
}

} // namespace

std::unique_ptr<BBitmap> draw_icon(std::string_view name, int32 size)
{
   if (name.empty())
   {
      return nullptr;
   }

   BAutolock guard(resources_lock());
   BResources* resources = BApplication::AppResources();

   if (resources == nullptr)
   {
      return nullptr;
   }

   size_t length = 0;
   const void* data = resources->LoadResource(kVectorIcon, std::string(name).c_str(), &length);

   if (data == nullptr)
   {
      return nullptr;
   }

   auto picture = std::make_unique<BBitmap>(BRect(BPoint(0, 0), be_control_look->ComposeIconSize(size)), B_RGBA32);

   if (picture->InitCheck() != B_OK ||
       BIconUtils::GetVectorIcon(static_cast<const uint8*>(data), length, picture.get()) != B_OK)
   {
      return nullptr;
   }

   return picture;
}

void show_icon(BButton& button, std::string_view name)
{
   // The button keeps a copy.
   button.SetIcon(draw_icon(name, kButtonIcon).get());
}

} // namespace jasper::app
