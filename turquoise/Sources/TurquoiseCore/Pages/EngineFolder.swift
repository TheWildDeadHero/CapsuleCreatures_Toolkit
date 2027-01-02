import Foundation

/// Finds the engine the open game is built with. Its tables tell the editor the language of its scripts.
public enum EngineFolder
{
   /// Names an engine checkout that is used before all others.
   private static let VARIABLE = "CAPSULE_ENGINE"

   /// The engine's folder beside the toolkit, inside the CapsuleCreatures repository and on its own.
   private static let NAMES = ["engine", "CapsuleCreatures_Engine"]
   private static let DEFAULT_PAGE = "assets/text/ascii.codepage.json"

   /// The engine a file's game belongs to: the one a game is inside of, or one beside a folder the game is in.
   /// - Parameter shipped: the engine folder inside the application, or nil.
   public static func find(for file: String, shipped: String? = nil) throws -> String
   {
      var folder = Files.folder(of: file)
      var places = [ProcessInfo.processInfo.environment[VARIABLE]].compactMap { $0 }

      while true
      {
         places.append(folder)
         places += NAMES.map { Files.join(folder, $0) }

         if folder == "/"
         {
            break
         }

         folder = Files.folder(of: folder)
      }

      places += [shipped].compactMap { $0 }

      guard let found = places.first(where: { Files.exists(Files.join($0, ScriptMachine.MANIFEST)) }) else
      {
         throw DocumentError("The CapsuleCreatures engine was not found. Keep it in a folder named \"engine\" or " +
                             "\"CapsuleCreatures_Engine\" beside the game's folder, or name its place in \(VARIABLE).")
      }

      return found
   }

   /// The code page of games that name none.
   static func default_page(_ engine: String) throws -> CodePage
   {
      return try CodePage(JsonText.load(Files.join(engine, DEFAULT_PAGE)), Files.name(of: DEFAULT_PAGE))
   }
}
