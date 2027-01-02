/// What of a world other files of the game name.
public enum WorldName: Equatable
{
   case map
   case level(TreeLevel.Kind)
}

/// The World page: the maps of the game, the tilesets they are made of, and what belongs to the world as a whole.
public final class WorldPage: StudioPage
{
   /// The ids of the page's tabs.
   public enum Part
   {
      public static let MAP = "map"
      public static let TILESET = "tileset"
      public static let LEVELS = "levels"
      public static let MODES = "movement modes"
      public static let BEHAVIORS = "behaviors"
      public static let DOORS = "doors and draw order"
      public static let EVENTS = "events"
      public static let OBJECTS = "objects"
      public static let ENCOUNTERS = "encounters"
      public static let FIELD = "field"
      public static let INTERACTIONS = "interactions"
      public static let LOCATIONS = "locations"
      public static let REGIONS = "regions"
   }

   /// A tab besides the map editor.
   private typealias Page = (id: String, title: String, panel: WorldPanel)

   /// The map editor's state, or nil while no world is open.
   public private(set) var session: MapSession?

   /// The tab in front.
   public private(set) var part = Part.MAP

   private let shipped_engine: String?
   private var pages: [Page] = []

   /// What the page shows while it has no world: how to get one.
   public var empty_view: () -> Node = { .label("This game has no world yet", .heading) }

   /// The open battle data, or nil: encounters name its species, and its field actions follow the world's renames.
   var open_battle: () -> BattleProject? = { nil }

   /// Its own menu's entries.
   public var world_entries: () -> [MenuEntry] = { [] }

   /// Renames something of the world in the game's other files, inside the rename's undo step.
   public var rename_hooks: [(_ what: WorldName, _ old: String, _ new: String) throws -> Void] = []

   /// Whether the layers in front are faded; it stays for the next world.
   private var is_front_faded = false

   /// - Parameter shipped_engine: the engine folder inside the application, or nil.
   public init(shipped_engine: String? = nil)
   {
      self.shipped_engine = shipped_engine
      super.init()
   }

   public override var id: String { "world" }
   public override var title: String { "World" }
   public override var file_key: String { "maps" }
   public override var inner_panels: [Panel] { pages.map(\.panel) }
   public override var menus: [PageMenu] { [PageMenu("World", world_entries())] }
   public override var dirty: Bool { session?.world.dirty == true }
   public override var unsaved: [Document] { session?.world.unsaved ?? [] }
   public override func document(at path: String) throws -> Document? { try session?.world.document(at: path) }

   /// Another page may have changed maps.
   public override func appear() { take_new_maps() }

   /// The panel in front, or nil while the map editor is.
   private var panel: WorldPanel? { pages.first { $0.id == part }?.panel }

   public override var undo_label: String?
   {
      return part == Part.MAP ? session?.undo_target?.undo_label : panel?.undo_label
   }

   public override var redo_label: String?
   {
      return part == Part.MAP ? session?.undo_target?.redo_label : panel?.redo_label
   }

   public override func open_file(_ path: String) throws
   {
      let world = try World.open(path)
      world.open_battle = { [weak self] in self?.open_battle() }
      let opened = MapSession(world: world)
      opened.fade_front(is_front_faded)
      opened.on_change = { [weak self] in self?.refresh() }
      opened.on_pick = { [weak self] in self?.refresh() }
      opened.on_status = { [weak self] in self?.say($0) }
      session = opened

      let shipped = shipped_engine
      let scripts = WorldScripts(world) { try EngineFolder.find(for: world.file.path, shipped: shipped) }

      let events = EventSelection()
      let objects = ObjectSelection()
      let check = EventCheck(world, scripts)
      opened.extras = [EventTool(events), ObjectTool(objects), EncounterTool()]

      let encounters = EncountersPanel(world)
      encounters.on_show_map = { [weak self] name in
         self?.show_map(name)
      }

      let regions = RegionsPanel(world)
      regions.on_rename = { [weak self] what, old, new in
         try self?.rename_hooks.forEach { try $0(what, old, new) }
      }

      pages = [(Part.TILESET, "Tileset", TilesetPanel(world)),
               (Part.EVENTS, "Events", EventsPanel(world, scripts, events, check)),
               (Part.OBJECTS, "Objects", ObjectsPanel(world, scripts, objects, check)),
               (Part.ENCOUNTERS, "Encounters", encounters),
               (Part.LEVELS, "Levels", LevelsPanel(world)),
               (Part.MODES, "Movement modes", ModesPanel(world)),
               (Part.BEHAVIORS, "Behaviors", BehaviorsPanel(world)),
               (Part.DOORS, "Doors and draw order", WorldDoorsPanel(world)),
               (Part.INTERACTIONS, "Interactions", InteractionsPanel(world, scripts)),
               (Part.FIELD, "Field", FieldPanel(world)),
               (Part.LOCATIONS, "Locations", LocationsPanel(world, page: scripts.page)),
               (Part.REGIONS, "Regions", regions)]

      for panel in pages.map(\.panel)
      {
         panel.host = host
         panel.on_status = { [weak self] in self?.say($0) }
         panel.on_edit = { [weak self] in self?.refresh() }
      }
   }

   public override func close_file()
   {
      is_front_faded = session?.front_faded ?? is_front_faded
      panel?.leave()
      (session, pages, part) = (nil, [], Part.MAP)
   }

   public override func save() throws
   {
      let followed = try session?.world.save_all() ?? []
      refresh()

      if !followed.isEmpty
      {
         say("The battle data followed: \(followed.joined(separator: ", "))")
      }
   }

   public override func undo()
   {
      if part == Part.MAP
      {
         session?.undo()
      }
      else
      {
         panel?.undo()
         refresh()
      }
   }

   public override func redo()
   {
      if part == Part.MAP
      {
         session?.redo()
      }
      else
      {
         panel?.redo()
         refresh()
      }
   }

   /// Shows maps and tilesets another part of the program added.
   func take_new_maps()
   {
      session?.refresh()
      panel?.appear(map: session?.map_name)
      refresh()
   }

   /// Shows a map on the Map tab.
   func show_map(_ name: String)
   {
      session?.select_map(name)
      show(Part.MAP)
   }

   private func show(_ next: String)
   {
      panel?.leave()
      part = next

      if next == Part.MAP
      {
         // The tilesets may have changed.
         session?.refresh()
      }
      else
      {
         panel?.appear(map: session?.map_name)
      }

      refresh()
   }

   public override var parts: [PagePart]
   {
      return session == nil ? [] : [PagePart(Part.MAP, "Map")] + pages.map { PagePart($0.id, $0.title) }
   }

   public override var front_part: String? { session == nil ? nil : part }
   public override func show_part(_ id: String) { show(id) }

   public override func view() -> Node
   {
      guard let session else
      {
         return empty_view()
      }

      let content = panel.map { Node(.embedded($0)) } ?? Node(.map_editor(session))
      let tabs = [Tabs.Tab(Part.MAP, "Map")] + pages.map { Tabs.Tab($0.id, $0.title) }
      return Node(.tabs(Tabs(tabs, selected: part, content: content.with(key: part, fills: true)) { [weak self] in
         self?.show($0)
      })).with(fills: true)
   }
}
