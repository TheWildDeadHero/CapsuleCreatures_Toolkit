import Foundation

/// A plugin's plugin.json: who it is, what it needs and which Python modules it brings.
struct PluginManifest
{
   static let FILE = "plugin.json"
   private static let SCHEMA = "capsule.plugin/1"
   private static let KEYS = ["schema", "id", "version", "api", "requires", "extension", "connector",
                              "pure_python_deps",
                              "title", "cli", "editor"]
   private static let ID = Pattern(#"[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)+"#)
   private static let COMMAND = Pattern("[a-z][a-z0-9-]*")

   /// The keys of what it requires.
   private static let STUDIO = "capsule_studio"
   private static let PLUGINS = "plugins"
   private static let MODULE = "module"

   /// Any version: only whether a requirement can be read is checked with it.
   private static let ANY_VERSION = "2000.01.01.0000"

   /// The folder it is in.
   let folder: String
   let id: String
   let title: String
   let version: String

   /// The number of the plugin interface it was written for.
   let api: Int

   /// The versions of the editor it runs in, or nil for all.
   let requires_studio: String?
   let requires_plugins: [String]

   /// The Python module that adds to the editor, or nil.
   let extension_module: String?

   /// The Python module that declares data the game is built with, or nil.
   let connector: String?

   /// The Python packages it brings.
   let wheels: [String]

   /// The name its commands go by.
   let command_group: String

   /// What its author says about it.
   let notes: String

   static func is_id(_ value: Json) -> Bool { value.text.map { ID.whole($0) != nil } ?? false }

   /// Checks a manifest.
   /// - Parameter is_own: whether it is one of the editor's own parts, which may name their commands.
   init(_ folder: String, _ value: Json, is_own: Bool = false) throws
   {
      let place = Files.join(folder, PluginManifest.FILE)

      func refuse(_ words: String) -> DocumentError { DocumentError("\(place): \(words)") }

      guard let data = value.object else
      {
         throw refuse("expected an object")
      }

      let unknown = data.keys.filter { !PluginManifest.KEYS.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw refuse("unknown key(s) \(unknown.joined(separator: ", "))")
      }

      guard data.text("schema") == PluginManifest.SCHEMA else
      {
         throw refuse("schema must be \(JsonText.repr(PluginManifest.SCHEMA))")
      }

      guard PluginManifest.is_id(data["id"]), let id = data.text("id") else
      {
         throw refuse("id must be reverse-domain style (e.g. \"acme.day_cycle\"), got \(JsonText.repr(data["id"]))")
      }

      do
      {
         _ = try CalendarVersion(data["version"])
      }
      catch
      {
         throw refuse(words(for: error))
      }

      guard let api = data.integer("api"), api >= 1 else
      {
         throw refuse("api must be the plugin API number (an integer)")
      }

      guard let needs = data.get("requires", missing: [:]).object,
            needs.keys.allSatisfy({ [PluginManifest.STUDIO, PluginManifest.PLUGINS].contains($0) }) else
      {
         throw refuse("requires holds capsule_studio and plugins")
      }

      if needs.has(PluginManifest.STUDIO)
      {
         do
         {
            guard let requirement = needs.text(PluginManifest.STUDIO) else
            {
               throw DocumentError("requirement \(JsonText.repr(needs[PluginManifest.STUDIO])): each clause is an " +
                                   "operator and a version")
            }

            _ = try CalendarVersion(PluginManifest.ANY_VERSION).satisfies(requirement)
         }
         catch
         {
            throw refuse("requires.capsule_studio: \(words(for: error))")
         }
      }

      guard let plugins = needs.get(PluginManifest.PLUGINS, missing: []).array,
            plugins.items.allSatisfy(PluginManifest.is_id) else
      {
         throw refuse("requires.plugins lists plugin ids")
      }

      for kind in ["extension", "connector"] where !data[kind].is_null
      {
         guard let part = data.child(kind), part.keys == [PluginManifest.MODULE],
               part.text(PluginManifest.MODULE) != nil
            else
         {
            throw refuse("\(kind) is {\"module\": \"package.module\"}")
         }
      }

      guard !data["extension"].is_null || !data["connector"].is_null else
      {
         throw refuse("a plugin has an extension, a connector, or both")
      }

      let wheels = data.get("pure_python_deps", missing: []).array

      guard let wheels, wheels.texts.count == wheels.count else
      {
         throw refuse("pure_python_deps lists wheel file names")
      }

      let cli = data["cli"]

      guard cli.is_null || (is_own && cli.text.flatMap(PluginManifest.COMMAND.whole) != nil) else
      {
         throw refuse("cli (a short command name) is for the studio's own extensions; other plugins' commands run as " +
                      "'capsule-studio \(id) COMMAND'")
      }

      self.folder = Files.real_path(folder)
      self.id = id
      self.version = data.text("version") ?? ""
      self.api = api
      self.wheels = wheels.texts
      title = data["title"].is_truthy ? data["title"].words : id
      requires_studio = needs.text(PluginManifest.STUDIO)
      requires_plugins = plugins.texts
      extension_module = data.child("extension")?.text(PluginManifest.MODULE)
      connector = data.child("connector")?.text(PluginManifest.MODULE)
      command_group = cli.text ?? id
      notes = data.child("editor")?.text("notes") ?? ""
   }

   /// Reads the manifest in a plugin's folder.
   static func read(_ folder: String, is_own: Bool = false) throws -> PluginManifest
   {
      let path = Files.join(folder, FILE)

      guard Files.is_file(path), let bytes = try? Files.read(path) else
      {
         let reason = Files.exists(path) ? "it is no file that can be read" : "No such file or directory"
         throw DocumentError("\(path): cannot read (\(reason))")
      }

      let value: Json

      do
      {
         value = try JsonText.parse(String(decoding: bytes, as: UTF8.self))
      }
      catch
      {
         throw DocumentError("\(path): \(words(for: error))")
      }

      return try PluginManifest(folder, value, is_own: is_own)
   }
}
