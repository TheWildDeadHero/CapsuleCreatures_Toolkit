/// What the open game's plugins add to the editor, as the program they run in describes it.
struct PluginRegistry
{
   struct Plugin
   {
      let id: String
      let title: String
      let version: String
      let folder: String

      /// What it adds that has no list here, such as "2 map tools".
      let adds: [String]
   }

   /// A panel of a plugin: its window is drawn by the plugin's own Python code.
   struct PanelInfo
   {
      /// What it needs open.
      enum Need: String
      {
         case world, game, file, nothing
      }

      let id: String
      let title: String
      let plugin: String
      let needs: Need

      /// The endings of the files it opens, with their dot.
      let suffixes: [String]
   }

   struct Format
   {
      let id: String
      let title: String
      let suffix: String
      let plugin: String
      let exports: Bool
      let imports: Bool

      /// Its name in a list.
      var shown: String { "\(title) (*\(suffix))" }
   }

   struct Preview
   {
      let id: String
      let title: String
      let plugin: String

      /// The kinds of records it shows; none: all of the plugin's.
      let points: [String]
   }

   /// The data a plugin keeps on the game's records.
   struct Connector
   {
      let id: String
      let title: String
      let points: [(point: AttachPoint, field: ConnectorField)]

      func field(_ point: AttachPoint) throws -> ConnectorField
      {
         guard let found = points.first(where: { $0.point == point })?.field else
         {
            throw DocumentError("\(id) does not attach at \(point.rawValue) (it attaches at " +
                                points.map(\.point.rawValue).joined(separator: ", ") + ")")
         }

         return found
      }
   }

   /// Fills the bestiary from a file.
   struct BestiaryImporter
   {
      let id: String
      let title: String
      let tip: String

      /// The endings of the files it reads, without the point.
      let extensions: [String]
   }

   /// Something a plugin did not do, by the folder of the plugin.
   typealias Problem = (place: String, words: String)

   private(set) var plugins: [Plugin] = []
   private(set) var problems: [Problem] = []
   private(set) var panels: [PanelInfo] = []
   private(set) var commands: [PluginCommand] = []
   private(set) var formats: [Format] = []
   private(set) var previews: [Preview] = []
   private(set) var bestiary_importers: [BestiaryImporter] = []
   private(set) var templates: [(plugin: String, path: String)] = []
   private(set) var connectors: [Connector] = []

   /// Why the connectors did not load, or nil.
   private(set) var connector_problem: String?

   /// Whether there are tools, overlays or texts for the map, which only the Python map editor has.
   private(set) var has_map_parts = false

   /// Whether plugins follow renames in the battle data by themselves.
   private(set) var has_rename_hooks = false

   /// Whether there are checks of the world.
   private(set) var has_checks = false

   /// Whether there are checks of the bestiary.
   private(set) var has_bestiary_checks = false

   /// No plugins.
   init() {}

   init(_ data: JsonObject)
   {
      plugins = data.objects("plugins").map {
         Plugin(id: $0.text("id") ?? "", title: $0.text("title") ?? "", version: $0.text("version") ?? "",
                folder: $0.text("folder") ?? "", adds: $0.texts("adds"))
      }
      problems = (data.array("errors")?.arrays ?? []).filter { $0.texts.count > 1 }.map { ($0.texts[0], $0.texts[1]) }
      panels = data.objects("panels").map {
         PanelInfo(id: $0.text("id") ?? "", title: $0.text("title") ?? "", plugin: $0.text("plugin") ?? "",
                   needs: $0.text("needs").flatMap(PanelInfo.Need.init) ?? .game, suffixes: $0.texts("suffixes"))
      }
      commands = data.objects("commands").map(PluginCommand.init)
      formats = data.objects("formats").map {
         Format(id: $0.text("id") ?? "", title: $0.text("title") ?? "", suffix: $0.text("suffix") ?? "",
                plugin: $0.text("plugin") ?? "", exports: $0["exports"].flag == true,
                      imports: $0["imports"].flag == true)
      }
      previews = data.objects("previews").map {
         Preview(id: $0.text("id") ?? "", title: $0.text("title") ?? "", plugin: $0.text("plugin") ?? "",
                 points: $0.texts("points"))
      }
      let named = data.array("templates")?.arrays ?? []
      templates = named.filter { $0.texts.count > 1 }.map { ($0.texts[0], $0.texts[1]) }
      has_map_parts = data["has_map_parts"].flag == true
      has_checks = data["has_checks"].flag == true
      has_rename_hooks = data["has_rename_hooks"].flag == true

      has_bestiary_checks = data["has_bestiary_checks"].flag == true
      bestiary_importers = data.objects("bestiary_importers").map {
         BestiaryImporter(id: $0.text("id") ?? "", title: $0.text("title") ?? "", tip: $0.text("description") ?? "",
                          extensions: $0.texts("extensions"))
      }

      let found = data.child("connectors")
      connector_problem = found?.text("error")
      connectors = (found?.objects("plugins") ?? []).map { connector in
         let points = (connector.child("points")?.entries).map(Array.init) ?? []
         return Connector(id: connector.text("id") ?? "", title: connector.text("title") ?? "",
                          points: points.compactMap { name, field in
            guard let point = AttachPoint(rawValue: name), let field = field.object else
            {
               return nil
            }

            return (point, ConnectorField(field))
         })
      }
   }
}
