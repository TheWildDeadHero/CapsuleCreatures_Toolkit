import Foundation

/// The file operations the core needs, with paths as text.
public enum Files
{
   /// A path made absolute, with "." and ".." worked out.
   public static func full_path(_ path: String) -> String
   {
      let base = path.hasPrefix("/") ? path : FileManager.default.currentDirectoryPath + "/" + path
      var parts: [Substring] = []

      for part in base.split(separator: "/") where part != "."
      {
         if part == ".."
         {
            _ = parts.popLast()
         }
         else
         {
            parts.append(part)
         }
      }

      return "/" + parts.joined(separator: "/")
   }

   /// The folder a file is in.
   public static func folder(of path: String) -> String
   {
      return full_path(path + "/..")
   }

   /// A path's last part.
   public static func name(of path: String) -> String
   {
      return path.split(separator: "/").last.map(String.init) ?? path
   }

   /// A path given relative to a folder (an absolute one stays as it is).
   public static func join(_ folder: String, _ relative: String) -> String
   {
      return full_path(relative.hasPrefix("/") ? relative : folder + "/" + relative)
   }

   /// Whether something is at a path.
   public static func exists(_ path: String) -> Bool { FileManager.default.fileExists(atPath: path) }

   /// Reads a whole file.
   public static func read(_ path: String) throws -> [UInt8]
   {
      return [UInt8](try Data(contentsOf: URL(fileURLWithPath: path)))
   }

   /// Writes a file through a temporary one, so a failed write never leaves half a file behind. Missing folders are
   /// created.
   public static func write(_ path: String, _ content: [UInt8]) throws
   {
      try FileManager.default.createDirectory(atPath: folder(of: path), withIntermediateDirectories: true)
      try Data(content).write(to: URL(fileURLWithPath: path), options: .atomic)
   }

   /// When a file was last changed, or nil when it cannot be read.
   public static func changed(_ path: String) -> Date?
   {
      return try? FileManager.default.attributesOfItem(atPath: path)[.modificationDate] as? Date
   }
}
