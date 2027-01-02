/// What a target platform's engine holds (the engine's tools/build_settings.py).
public struct BattlePlatform
{
   public var max_stats = 32
   public var max_record_bytes = 256
   public var max_party_size = 8
   public var max_battler_resources = 8
   public var max_move_resources = 4
   public var max_passive_slots = 8
   public var max_pockets = 16
   public var max_bag_slots = 1024
   public var max_save_bytes = 262144
   public var max_boxes = 32
   public var max_box_slots = 2048
   public var max_storage_bytes = 131072
   public var max_combine_inputs = 8
   public var max_nursery_slots = 8
   public var max_nurseries = 8
   public var max_call_lists = 8
   public var max_call_methods = 32
   public var max_contacts = 512

   /// Platform names a build may give.
   public static let PLATFORMS = ["desktop", "headless", "gba", "dreamcast", "default"]

   /// The platform whose limits apply when none is named: the strictest.
   public static let DEFAULT_PLATFORM = "gba"

   /// Every platform but the Game Boy Advance.
   static let ROOMY = BattlePlatform()

   static let GBA = BattlePlatform(
      max_stats: 10, max_record_bytes: 100, max_party_size: 6, max_battler_resources: 4, max_move_resources: 2,
      max_passive_slots: 4, max_pockets: 8, max_bag_slots: 256, max_save_bytes: 65536, max_boxes: 16,
      max_box_slots: 512, max_storage_bytes: 36864, max_combine_inputs: 4, max_nursery_slots: 4, max_nurseries: 4,
      max_call_lists: 4, max_call_methods: 16, max_contacts: 128)

   /// A platform's limits.
   public static func limits(_ name: String = DEFAULT_PLATFORM) throws -> BattlePlatform
   {
      guard PLATFORMS.contains(name) else
      {
         throw ManifestError("unknown platform \(JsonText.repr(name)) (platforms: " +
                             "\(PLATFORMS.joined(separator: ", ")))")
      }

      return name == DEFAULT_PLATFORM ? GBA : ROOMY
   }
}
