/// The programs a build needs, and what this computer lacks of them.
struct BuildTools
{
   private static let CMAKE = "cmake"
   private static let CMAKE_MIN = (3, 24)
   private static let VERSION = Pattern(#"(\d+)\.(\d+)"#)
   private static let VERSION_SECONDS = 20.0

   private static let COMPILER = "CXX"
   private static let COMPILERS = ["c++", "g++", "clang++", "cl"]

   /// Tells CMake how many files to compile at once.
   private static let JOBS = "CMAKE_BUILD_PARALLEL_LEVEL"

   private static let DEVKITPRO = "DEVKITPRO"
   private static let DEVKITPRO_FOLDER = "/opt/devkitpro"
   private static let KALLISTI = "KOS_ENVIRON"
   private static let KALLISTI_FILE = "/opt/toolchains/dc/kos/environ.sh"

   let host: BuildHost

   /// devkitPro's folder.
   var devkitpro: String
   {
      return host.value(BuildTools.DEVKITPRO) ?? BuildTools.DEVKITPRO_FOLDER
   }

   private func missing_cmake() -> String?
   {
      let (major, minor) = BuildTools.CMAKE_MIN
      let wanted = "CMake \(major).\(minor) or newer"

      guard let cmake = host.find(BuildTools.CMAKE) else
      {
         return "\(wanted) (cmake on PATH)"
      }

      let output = try? Programs.run(cmake, ["--version"], seconds: BuildTools.VERSION_SECONDS).output

      guard let found = output.flatMap(BuildTools.VERSION.first) else
      {
         return "\(wanted) (found unknown)"
      }

      let version = (Int(found[1] ?? "") ?? 0, Int(found[2] ?? "") ?? 0)
      return version < (major, minor) ? "\(wanted) (found \(found[0] ?? ""))" : nil
   }

   private func missing_compiler() -> String?
   {
      let given = host.value(BuildTools.COMPILER)?.split(separator: " ").first.map(String.init)

      if given.flatMap(host.find) != nil || BuildTools.COMPILERS.contains(where: { host.find($0) != nil })
      {
         return nil
      }

      return "a C++20 compiler (\(BuildTools.COMPILERS.joined(separator: ", ")) on PATH, or \(BuildTools.COMPILER))"
   }

   private func missing_gba() -> [String]
   {
      let kit = devkitpro
      let arm = host.value("DEVKITARM") ?? Files.join(kit, "devkitARM")
      let library = host.value("LIBGBA") ?? Files.join(kit, "libgba")
      let tools = Files.join(kit, "tools/bin")

      return [
         Files.is_file(Files.join(arm, "bin/arm-none-eabi-g++")) ? nil
            : "devkitARM (looked in \(arm); set \(BuildTools.DEVKITPRO))",
         Files.is_file(Files.join(library, "lib/libgba.a")) ? nil : "libgba (looked in \(library); set LIBGBA)",
         Files.is_file(Files.join(tools, "gbafix")) ? nil : "gbafix (looked in \(tools))"].compactMap { $0 }
   }

   private func missing_dreamcast() -> [String]
   {
      let file = host.value(BuildTools.KALLISTI) ?? BuildTools.KALLISTI_FILE
      return Files.is_file(file) ? [] : ["KallistiOS (no \(file); set \(BuildTools.KALLISTI))"]
   }

   /// What this computer lacks to build for a system.
   func missing(for target: BuildTarget) -> [String]
   {
      let cmake = [missing_cmake()].compactMap { $0 }

      switch target.run
      {
         case .native:
            return cmake + [missing_compiler()].compactMap { $0 }

         case .gba:
            return cmake + missing_gba()

         case .dreamcast:
            return cmake + missing_dreamcast()
      }
   }

   /// The environment variables a build gets besides the user's own.
   var environment: [String: String]
   {
      return host.environment[BuildTools.JOBS] == nil ? [BuildTools.JOBS: String(host.cores)] : [:]
   }

   /// What CMake is told of devkitPro when it would not find it itself.
   var devkitpro_option: String?
   {
      return devkitpro != BuildTools.DEVKITPRO_FOLDER && host.environment[BuildTools.DEVKITPRO] == nil
             ? "-D\(BuildTools.DEVKITPRO)=\(devkitpro)" : nil
   }
}
