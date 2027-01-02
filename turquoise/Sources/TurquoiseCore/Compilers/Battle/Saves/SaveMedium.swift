/// What a console keeps saves on.
public struct SaveMedium
{
   private static let MEMORY = "gba_sram"
   private static let MEMORY_BYTES = 0x8000

   /// What the memory of the Game Boy Advance erases at once.
   private static let FLASH_UNIT = 0x1000

   /// The most copies of a save it keeps, and the copies a game needs so that a write cut short loses nothing.
   static let MAX_COPIES = 2
   static let NEEDED_COPIES = 2

   /// The name of the save's console, and the platform whose limits the game is compiled with.
   let name: String
   let platform: String

   /// Its bytes, and those it erases at once.
   let bytes: Int
   let unit: Int

   init(_ name: String) throws
   {
      let is_memory = name == SaveMedium.MEMORY
      self.name = name
      platform = is_memory ? BattlePlatform.DEFAULT_PLATFORM : name
      bytes = is_memory ? SaveMedium.MEMORY_BYTES : try BattlePlatform.limits(name).max_save_bytes
      unit = name == BattlePlatform.DEFAULT_PLATFORM ? SaveMedium.FLASH_UNIT : 1
   }

   /// The copies of a save it has room for.
   func copies(of size: Int) -> Int { min(SaveMedium.MAX_COPIES, bytes / ((size + unit - 1) / unit * unit)) }
}
