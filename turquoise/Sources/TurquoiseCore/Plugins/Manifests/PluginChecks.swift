import Foundation

/// What can be said about a game's plugins without running them: in the order the editor's Python loads them, and with
/// its words.
struct PluginChecks
{
   /// The plugin interfaces of this editor, and the first one with connectors.
   private static let APIS = 1...3
   private static let CONNECTOR_API = 3

   private static let WHEEL = "-py3-none-any.whl"
   private static let WHEELS = "wheels"
   private static let NATIVE = [".so", ".pyd", ".dylib", ".dll", ".a", ".lib", ".o"]
   private static let NATIVE_PART = ".so."
   private static let CACHE = "__pycache__"

   /// Where the toolkit's own version is, and how it is written.
   private static let VERSION_FILE = "capsule_studio/__init__.py"
   private static let VERSION = Pattern(#"__calver__ = "([0-9.]+)""#)

   /// The version of the editor the plugins would run in, or nil when it isn't known.
   let studio: String?

   /// The plugins found good, in the order of the list.
   private(set) var plugins: [PluginManifest] = []

   init(studio: String?) { self.studio = studio }

   /// The version of a toolkit, or nil.
   static func version(of toolkit: String?) -> String?
   {
      let text = toolkit.flatMap { try? Files.text(Files.join($0, VERSION_FILE)) }
      return text.flatMap(VERSION.first)?.text(1)
   }

   /// Checks the next plugin of the list. A plugin that throws would not load.
   mutating func add(_ folder: String, is_own: Bool = false) throws
   {
      let plugin = try PluginManifest.read(folder, is_own: is_own)

      func refuse(_ words: String) -> DocumentError { DocumentError("plugin \(plugin.id): \(words)") }

      if let first = plugins.first(where: { $0.id == plugin.id })
      {
         throw refuse("loaded twice (\(first.folder) and \(plugin.folder))")
      }

      let apis = PluginChecks.APIS

      guard apis.contains(plugin.api) else
      {
         throw refuse("written for plugin API \(plugin.api); this studio has API \(apis.upperBound) (it loads " +
                      "plugins written for API \(apis.lowerBound) to \(apis.upperBound))")
      }

      if let studio, let wanted = plugin.requires_studio, try !CalendarVersion(studio).satisfies(wanted)
      {
         throw refuse("needs capsule-studio \(wanted); this is \(studio)")
      }

      let missing = plugin.requires_plugins.filter { id in !plugins.contains { $0.id == id } }

      guard missing.isEmpty else
      {
         throw refuse("needs plugin(s) \(missing.joined(separator: ", ")) (list them first)")
      }

      guard plugin.connector == nil || plugin.api >= PluginChecks.CONNECTOR_API else
      {
         throw refuse("has a connector, which needs plugin API \(PluginChecks.CONNECTOR_API) (plugin.json \"api\" is " +
                      "\(plugin.api))")
      }

      try PluginChecks.check_files(plugin).map { throw refuse($0) }

      for wheel in plugin.wheels
      {
         let path = Files.join(plugin.folder, "\(PluginChecks.WHEELS)/\(wheel)")

         guard wheel.hasSuffix(PluginChecks.WHEEL), Files.is_file(path) else
         {
            throw refuse("pure_python_deps \(JsonText.repr(wheel)) must be a py3-none-any wheel in wheels/")
         }
      }

      plugins.append(plugin)
   }

   /// Plugins are pure Python: finds the first file that is not.
   private static func check_files(_ plugin: PluginManifest) -> String?
   {
      for path in PlainPath.sorted(Files.all_files(in: plugin.folder))
      {
         let shown = Files.relative(path, to: plugin.folder)
         let name = Files.name(of: path)

         if PlainPath.parts(path).contains(CACHE)
         {
            continue
         }

         let lower = name.lowercased()

         if NATIVE.contains(where: lower.hasSuffix) || lower.contains(NATIVE_PART)
         {
            return "\(shown) is a native binary; plugins are pure Python only"
         }

         if name.hasSuffix(".whl"), !name.hasSuffix(WHEEL)
         {
            return "\(shown) is not a py3-none-any wheel; plugins take pure-Python packages only"
         }
      }

      return nil
   }
}
