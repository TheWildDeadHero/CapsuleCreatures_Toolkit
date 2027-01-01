/// @file
/// See platform_limits.h.
#include "compilers/battles/platform_limits.h"

#include "compilers/battles/checks.h"
#include "text.h"

namespace jasper::battles
{

namespace
{

/// The platform that counts when none is named: the strictest.
constexpr const char* kDefaultPlatform = "gba";

constexpr PlatformLimits kHandheld = {
   .max_stats = 10, .max_record_bytes = 100, .max_party_size = 6, .max_battler_resources = 4, .max_move_resources = 2,
   .max_passive_slots = 4, .max_pockets = 8, .max_bag_slots = 256, .max_save_bytes = 65536, .max_boxes = 16,
   .max_box_slots = 512, .max_storage_bytes = 36864, .max_combine_inputs = 4, .max_nursery_slots = 4,
   .max_nurseries = 4, .max_call_lists = 4, .max_call_methods = 16, .max_contacts = 128};

} // namespace

constexpr PlatformLimits PlatformLimits::kUsual = {
   .max_stats = 32, .max_record_bytes = 256, .max_party_size = 8, .max_battler_resources = 8, .max_move_resources = 4,
   .max_passive_slots = 8, .max_pockets = 16, .max_bag_slots = 1024, .max_save_bytes = 262144, .max_boxes = 32,
   .max_box_slots = 2048, .max_storage_bytes = 131072, .max_combine_inputs = 8, .max_nursery_slots = 8,
   .max_nurseries = 8, .max_call_lists = 8, .max_call_methods = 32, .max_contacts = 512};

const std::vector<std::string>& PlatformLimits::platforms()
{
   static const std::vector<std::string> kPlatforms = {"desktop", "headless", "gba", "dreamcast", "default"};
   return kPlatforms;
}

PlatformLimits PlatformLimits::of(const std::optional<std::string>& platform)
{
   std::string name = platform.value_or(kDefaultPlatform);

   if (!contains(platforms(), name))
   {
      refuse("unknown platform ", quote(name), " (platforms: ", join(platforms(), ", "), ")");
   }

   return name == kDefaultPlatform ? kHandheld : kUsual;
}

} // namespace jasper::battles
