import Foundation

/// What the editor remembers between sessions: the recent files, build folders and choices. It is a JSON file in the
/// user's own folder; a file that cannot be read or written only means that nothing is remembered.
public final class UserSettings
{
   /// Recent files kept.
   public static let RECENT_LIMIT = 10

   private static let RECENT = "recent files"
   private static let FOLDER = "CapsuleCreatures"
   private static let FILE = "studio.json"

   private let path: String?
   private var data: JsonObject

   /// - Parameter path: the file; nil: nothing is kept, as tests want it.
   public init(path: String? = nil)
   {
      self.path = path
      data = path.flatMap { try? JsonText.load($0) } ?? JsonObject()
   }

   /// The settings of the user who runs the program.
   public static func of_user() -> UserSettings
   {
      let folder = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
      return UserSettings(path: folder.map { Files.join(Files.join($0.path, FOLDER), FILE) })
   }

   /// A remembered value, or nil. Setting nil forgets it.
   public subscript(key: String) -> String?
   {
      get { data.text(key) }

      set
      {
         if let newValue
         {
            data[key] = .string(newValue)
         }
         else
         {
            data.remove(key)
         }

         save()
      }
   }

   /// The recently opened files that are still there, newest first.
   public var recent_files: [String]
   {
      return Array(data.texts(UserSettings.RECENT).filter(Files.exists).prefix(UserSettings.RECENT_LIMIT))
   }

   /// Puts a file at the top of the recent ones.
   public func remember_file(_ path: String)
   {
      let full = Files.full_path(path)
      let files = [full] + recent_files.filter { $0 != full }
      data[UserSettings.RECENT] = .strings(files.prefix(UserSettings.RECENT_LIMIT))
      save()
   }

   /// Empties the list of recent files.
   public func forget_files()
   {
      data.remove(UserSettings.RECENT)
      save()
   }

   private func save()
   {
      if let path
      {
         try? JsonText.save(path, .object(data))
      }
   }
}
