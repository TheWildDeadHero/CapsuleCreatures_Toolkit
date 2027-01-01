/// @file
/// What the engine holds on a platform.
#pragma once

#include <optional>
#include <string>
#include <vector>

namespace jasper::battles
{

struct PlatformLimits
{
   int max_stats;                 ///< Per creature.
   int max_record_bytes;         ///< The largest creature record.
   int max_party_size;
   int max_battler_resources;      ///< Hit points included.
   int max_move_resources;
   int max_passive_slots;
   int max_pockets;
   int max_bag_slots;
   int max_save_bytes;
   int max_boxes;
   int max_box_slots;           ///< Of all boxes.
   int max_storage_bytes;     ///< Of all boxes.
   int max_combine_inputs;         ///< Creatures of a combination.
   int max_nursery_slots;
   int max_nurseries;
   int max_call_lists;
   int max_call_methods;
   int max_contacts;

   /// The limits of every platform but the strictest one.
   static const PlatformLimits kUsual;

   /// The platforms a build may name.
   static const std::vector<std::string>& platforms();

   /// The limits of a platform, or of the strictest one when none is named; throws ManifestError.
   static PlatformLimits of(const std::optional<std::string>& platform);
};

} // namespace jasper::battles
