import Foundation

/// Paths as manifests write them: "/" between the parts, relative to a folder.
enum PlainPath
{
   private static let DRIVE = Pattern("^[A-Za-z]:")
   private static let UP = ".."
   private static let HERE = "."

   static func parts(_ path: String) -> [String]
   {
      return path.split(separator: "/").map(String.init).filter { $0 != HERE }
   }

   static func is_absolute(_ path: String) -> Bool { path.hasPrefix("/") }

   /// A file's name without its ending.
   static func stem(_ path: String) -> String
   {
      let name = Files.name(of: path)
      return name.lastIndex(of: ".").flatMap { $0 == name.startIndex ? nil : String(name[..<$0]) } ?? name
   }

   /// Whether a path goes out of a folder on its way.
   static func climbs(_ path: String) -> Bool { parts(path).contains(UP) }

   /// Whether a path is relative, stays inside its folder and is written the short way.
   static func is_plain(_ path: String) -> Bool
   {
      let short = parts(path).joined(separator: "/")
      return !is_absolute(path) && !climbs(path) && path == (short.isEmpty ? HERE : short)
   }

   /// Whether a path is absolute on any system the toolkit runs on, such as "C:/x".
   static func is_absolute_anywhere(_ path: String) -> Bool
   {
      let path = path.replacingOccurrences(of: "\\", with: "/")
      return is_absolute(path) || DRIVE.start(of: path) != nil
   }

   /// Whether a path is a folder or something in it.
   static func is_inside(_ path: String, _ folder: String) -> Bool
   {
      return path == folder || path.hasPrefix(folder == "/" ? folder : folder + "/")
   }

   /// Puts paths in the order of their parts, as a list of files is sorted.
   static func sorted(_ paths: [String]) -> [String]
   {
      return paths.map { ($0, $0.split(separator: "/").map { Array($0.unicodeScalars) }) }
         .sorted { $0.1.lexicographicallyPrecedes($1.1) { $0.lexicographicallyPrecedes($1) } }.map(\.0)
   }
}
