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

   /// The path from a folder to a file, both absolute, with ".." where it climbs.
   public static func relative(_ path: String, to folder: String) -> String
   {
      let (target, base) = (full_path(path).split(separator: "/"), full_path(folder).split(separator: "/"))
      let shared = zip(target, base).prefix { $0 == $1 }.count
      let climbs = Array(repeating: Substring(".."), count: base.count - shared)
      let parts = climbs + target.dropFirst(shared)
      return parts.isEmpty ? "." : parts.joined(separator: "/")
   }

   /// Whether something is at a path.
   public static func exists(_ path: String) -> Bool { FileManager.default.fileExists(atPath: path) }

   /// Whether a folder is at a path.
   static func is_folder(_ path: String) -> Bool
   {
      var is_folder: ObjCBool = false
      return FileManager.default.fileExists(atPath: path, isDirectory: &is_folder) && is_folder.boolValue
   }

   /// Whether a file, not a folder, is at a path.
   static func is_file(_ path: String) -> Bool { exists(path) && !is_folder(path) }

   /// The full paths of what is in a folder, in order; none when it cannot be read.
   static func entries(in folder: String) -> [String]
   {
      let names = (try? FileManager.default.contentsOfDirectory(atPath: folder)) ?? []
      return names.sorted().map { join(folder, $0) }
   }

   /// The folders in a folder, in order; none when it cannot be read.
   static func folders(in folder: String) -> [String] { entries(in: folder).filter(is_folder) }

   /// Every file in a folder and the folders below it, in order.
   static func all_files(in folder: String) -> [String]
   {
      return entries(in: folder).flatMap { is_folder($0) ? all_files(in: $0) : [$0] }
   }

   /// A path with the links in it followed, as the paths of open files are compared.
   static func real_path(_ path: String) -> String
   {
      let full = full_path(path)

      guard let found = realpath(full, nil) else
      {
         // What is not there yet: its folder may be.
         return full == "/" ? full : join(real_path(folder(of: full)), name(of: full))
      }

      defer { free(found) }
      return String(cString: found)
   }

   /// A text file; bytes that are no UTF-8 are replaced.
   static func text(_ path: String) throws -> String
   {
      do
      {
         return String(decoding: try read(path), as: UTF8.self)
      }
      catch
      {
         throw DocumentError(exists(path) ? "\(path) cannot be read" : "\(path) is missing")
      }
   }

   /// The files under a folder and its folders whose names end in some letters, in order.
   static func files(under folder: String, ending: String) -> [String]
   {
      let names = (FileManager.default.enumerator(atPath: folder)?.compactMap { $0 as? String }) ?? []
      return names.filter { $0.hasSuffix(ending) }.sorted().map { join(folder, $0) }
   }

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
