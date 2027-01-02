import Foundation

/// Finds the toolkit's own files: the templates of new games, and the Python editor plugins run in.
public enum ToolkitFolder
{
   /// Names a toolkit checkout that is used before all others.
   private static let VARIABLE = "CAPSULE_TOOLKIT"

   /// The Python package in a toolkit, and a file of it that every version has.
   static let PACKAGE = "capsule_studio"
   private static let MARK = "templates/blank/template.json"

   /// Where the package's folder is in a checkout.
   private static let EDITOR = "editor"

   /// The folder that holds the package, or nil when the toolkit is not there.
   /// - Parameter shipped: the toolkit folder inside the application, or nil.
   static func find(shipped: String? = nil) -> String?
   {
      let given = ProcessInfo.processInfo.environment[VARIABLE]
      var places = [given, shipped].compactMap { $0 }

      for start in [Bundle.main.bundlePath, FileManager.default.currentDirectoryPath]
      {
         var folder = Files.full_path(start)

         while folder != "/"
         {
            places.append(folder)
            folder = Files.folder(of: folder)
         }
      }

      return places.lazy.flatMap { [$0, Files.join($0, EDITOR)] }.first {
         Files.exists(Files.join($0, "\(PACKAGE)/\(MARK)"))
      }
   }

   /// A file of the package. Throws when the toolkit is not there.
   static func file(_ relative: String, shipped: String? = nil) throws -> String
   {
      guard let folder = find(shipped: shipped) else
      {
         throw DocumentError("The toolkit's files were not found. Name the folder of the toolkit in \(VARIABLE).")
      }

      return Files.join(folder, "\(PACKAGE)/\(relative)")
   }
}
