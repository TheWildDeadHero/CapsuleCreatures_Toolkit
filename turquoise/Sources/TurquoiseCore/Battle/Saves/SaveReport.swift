/// The size of the game's saves beside the medium that keeps them (Structure > Storage).
public struct SaveReport
{
   public let text: String

   /// Whether a save does not fit, or only once, or its size is unknown.
   public let is_over: Bool

   /// - Parameter platform: the console, or nil for the engine's default; "gba_sram" is the Game Boy Advance with
   /// memory
   ///   in place of flash.
   public init(_ project: BattleProject, for platform: String? = nil) throws
   {
      let medium = try SaveMedium(platform ?? BattlePlatform.DEFAULT_PLATFORM)

      do
      {
         let battle: CompiledBattle

         do
         {
            battle = try project.compiled(for: medium.platform)
         }
         catch
         {
            throw DocumentError("the battle data does not compile: \(words(for: error))")
         }

         let sections = SaveSections(battle, try TestSave.banks(project))
         let size = sections.image_bytes
         let copies = medium.copies(of: size)
         text = "save image \(size) of \(medium.bytes) B (boxes \(sections.boxes_bytes) B, script " +
                "\(sections.script_bytes) B; \(copies) copies, \(medium.name))"
         is_over = size > medium.bytes || copies < SaveMedium.NEEDED_COPIES
      }
      catch
      {
         text = words(for: error)
         is_over = true
      }
   }
}
