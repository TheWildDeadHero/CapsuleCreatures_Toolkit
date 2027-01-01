/// The world's named places: their name banners and previews, the maps in them, and the transition of warps.
final class LocationsPanel: WorldPanel
{
   /// The keys of the panel's controls.
   enum Key
   {
      static let STYLES = "banner styles"
      static let ADD_STYLE = "add style"
      static let REMOVE_STYLE = "remove style"
      static let STYLE_NAME = "style name"
      static let LOCATIONS = "locations"
      static let ADD_LOCATION = "add location"
      static let REMOVE_LOCATION = "remove location"
      static let SEQUENCES = "sequences"
      static let ADD_SEQUENCE = "add sequence"
      static let REMOVE_SEQUENCE = "remove sequence"
   }

   private static let LEFT_WIDTH = 400.0
   private static let LIST_HEIGHT = 150.0
   private static let SEQUENCES_HEIGHT = 100.0
   private static let NONE = ""
   private static let NO_PREVIEW = "no preview"
   private static let IMAGE_ENDINGS = ["png"]
   private static let SEQUENCE_ENDINGS = ["json"]

   private let page: () throws -> CodePage
   private var style_name: String?
   private var key: String?
   private var sequence: Int?
   private var map_name: String?
   private var follows_map = true

   /// The problems found, and the state of the world they belong to.
   private var problems: [String] = []
   private var checked = ""

   /// - Parameter page: gives the game's code page; it fails when the engine isn't found.
   init(_ world: World, page: @escaping () throws -> CodePage)
   {
      self.page = page
      super.init(world)
   }

   private var data: JsonObject { world.file.data }

   private var folder: String { Files.folder(of: world.file.path) }

   override func appear(map: String?)
   {
      if follows_map, let map
      {
         map_name = map
      }
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   /// Drops choices that are gone and checks the world again if it changed.
   private func update()
   {
      style_name = style_name.flatMap { LocationEdits.styles(data).has($0) ? $0 : nil }
      key = key.flatMap { LocationEdits.locations(data).has($0) ? $0 : nil }
      let entries = key.flatMap { LocationEdits.sequences(data, $0)?.count } ?? 0
      sequence = sequence.flatMap { $0 < entries ? $0 : nil }
      map_name = map_name.flatMap { world.map_names.contains($0) ? $0 : nil } ?? world.map_names.first
      let state = "\(world.file.revision)|" + world.map_names.map { LocationEdits.location(of: $0, world) ?? "" }
                                                             .joined(separator: "|")

      if state != checked
      {
         checked = state
         problems = LocationEdits.problems(world, page)
      }
   }

   override func view() -> Node
   {
      update()
      return Node.split(is_horizontal: true,
                        .scroll(.column(world_box, styles_box)).with(width: LocationsPanel.LEFT_WIDTH),
                        .scroll(.column(map_box, locations_box, problems_view)).with(fills: true))
         .with(fills: true)
   }

   private var world_box: Node
   {
      return .group("World", .choice("Warp transition", WorldTree.TRANSITIONS, LocationEdits.transition(data))
      { [weak self] name in
         self?.change("Set transition") { try LocationEdits.set_transition($0, name) }
      }.with(tip: "The transition of warps that name none (the Events tab sets a warp's own)"))
   }

   private var problems_view: Node
   {
      return .column(problems.isEmpty ? [.label("No location problems.", .muted)] : problems.map {
         .label($0, $0.hasPrefix("error") ? .error : .muted)
      })
   }

   // -- banner styles ------------------------------------------------------------------------------------------------

   private var styles_box: Node
   {
      let entries = LocationEdits.styles(data).entries.map {
         ListEntry($0, "\($0): \(LocationEdits.describe(style: $1))")
      }
      let list = EntryList(entries, selected: style_name) { [weak self] in
         self?.style_name = $0
         self?.refresh()
      }

      return .group("Banner styles", .column(
         Node(.list(list)).with(key: Key.STYLES, height: LocationsPanel.LIST_HEIGHT),
         .row(.button("Add...") { [weak self] in self?.add_style() }.with(key: Key.ADD_STYLE),
              .button("Remove") { [weak self] in self?.remove_style() }
                 .with(key: Key.REMOVE_STYLE, tip: "Only a style no location uses", enabled: style_name != nil)),
         style_form))
   }

   private var style_form: Node?
   {
      guard let style_name, let style = LocationEdits.styles(data).child(style_name) else
      {
         return nil
      }

      let defaults = LocationEdits.STYLE_DEFAULTS

      func number(_ label: String, _ field: String, _ range: ClosedRange<Int>) -> Node
      {
         let value = style.get(field, missing: defaults[field]).integer ?? range.lowerBound
         return .number(label, value, range) { [weak self] in self?.set_style(field, .int($0)) }
      }

      let colors = LocationEdits.COLORS.map { field -> Node in
         .row(.text(field.capitalized, style[field].text ?? "", placeholder: defaults.text(field) ?? "")
              { [weak self] in self?.set_style(field, LocationsPanel.optional($0)) }.with(fills: true),
              .button("Pick...") { [weak self] in self?.pick_color(field) }.with(key: "pick \(field)"))
      }

      return .column(
         [.text("Name", style_name) { [weak self] in self?.rename_style($0.trimmed) }.with(key: Key.STYLE_NAME),
          .row(.text("Frame", style.text("frame") ?? "", placeholder: "none: a plain box in the colors")
               { [weak self] in self?.set_style("frame", LocationsPanel.optional($0)) }
                  .with(tip: "A 24x24 PNG (3x3 tiles: corners, edges, interior), relative to the world file; its " +
                             "pixels in the fill color become the text background", fills: true),
               .button("Choose...") { [weak self] in self?.choose_frame() }.with(tip: "Choose the frame image"))]
         + colors + [number("Shown for (frames)", "frames", LocationEdits.FRAMES),
                     number("Slides in (frames)", "slide", LocationEdits.SLIDE)])
   }

   /// A field's text as a value; an empty one takes the field away.
   private static func optional(_ text: String) -> Json { text.trimmed.isEmpty ? .null : .string(text.trimmed) }

   private func set_style(_ field: String, _ value: Json)
   {
      guard let style_name, let style = LocationEdits.styles(data).child(style_name) else
      {
         return
      }

      let standard = LocationEdits.STYLE_DEFAULTS[field]

      // A field without a value holds the default already.
      if style.get(field, missing: standard) != (value.is_null ? standard : value)
      {
         change("Change banner style") { try LocationEdits.set_style($0, style_name, [(field, value)]) }
      }
      else
      {
         refresh()
      }
   }

   private func pick_color(_ field: String)
   {
      guard let style_name, let style = LocationEdits.styles(data).child(style_name) else
      {
         return
      }

      let now = style.get(field, missing: LocationEdits.STYLE_DEFAULTS[field])

      if let color = host.ask_color("Banner \(field)", start: Color8(manifest: now) ?? Color8(0, 0, 0))
      {
         set_style(field, .string(color.manifest_text))
      }
   }

   /// A chosen file as the world names it.
   private func ask_file(_ title: String, _ endings: [String]) -> String?
   {
      return host.open_file(FileQuestion(title, endings, folder: folder)).map { Files.relative($0, to: folder) }
   }

   private func choose_frame()
   {
      if let path = ask_file("Banner frame (24x24)", LocationsPanel.IMAGE_ENDINGS)
      {
         set_style("frame", .string(path))
      }
   }

   private func add_style()
   {
      if let name = host.ask_text("Banner style", "Name:", start: "")?.trimmed, !name.isEmpty,
         change("Add banner style", { try LocationEdits.add_style($0, name) })
      {
         style_name = name
         refresh()
      }
   }

   private func rename_style(_ name: String)
   {
      if let style_name, !name.isEmpty, name != style_name,
         change("Rename banner style", { try LocationEdits.rename_style($0, style_name, to: name) })
      {
         self.style_name = name
      }

      refresh()
   }

   private func remove_style()
   {
      if let style_name
      {
         change("Remove banner style") { try LocationEdits.remove_style($0, style_name) }
      }
   }

   // -- the map ------------------------------------------------------------------------------------------------------

   private var map_box: Node
   {
      let map = map_name.flatMap { try? world.map($0) }
      let names = [LocationsPanel.NONE] + LocationEdits.locations(data).keys

      return .group("Map", .column(
         .row(.choice("Map", world.map_names, map_name) { [weak self] in
                 self?.follows_map = false
                 self?.map_name = $0
                 self?.refresh()
              }.with(fills: true),
              .check("Follow the Map tab", follows_map) { [weak self] in
                 self?.follows_map = $0
                 self?.refresh()
              }),
         .choice("Location", names, map?.data.text("location") ?? LocationsPanel.NONE) { [weak self] in
            self?.set_map_location($0 == LocationsPanel.NONE ? nil : $0)
         }.with(enabled: map != nil)))
   }

   private func set_map_location(_ location: String?)
   {
      if let map = map_name.flatMap({ try? world.map($0) }), map.data.text("location") != location
      {
         let world = data
         change("Set location", in: map) { try LocationEdits.set_location(world, of: $0, location) }
      }
   }

   // -- locations ----------------------------------------------------------------------------------------------------

   private var locations_box: Node
   {
      let entries = LocationEdits.locations(data).entries.map {
         ListEntry($0, "\($0): \(LocationEdits.describe(location: $1))")
      }
      let list = EntryList(entries, selected: key) { [weak self] in
         self?.key = $0
         self?.sequence = nil
         self?.refresh()
      }

      return .group("Locations", .column(
         Node(.list(list)).with(key: Key.LOCATIONS, height: LocationsPanel.LIST_HEIGHT),
         .row(.button("Add...") { [weak self] in self?.add_location() }.with(key: Key.ADD_LOCATION),
              .button("Remove") { [weak self] in self?.remove_location() }
                 .with(key: Key.REMOVE_LOCATION, tip: "Its maps are in no location afterwards", enabled: key != nil)),
         location_form))
   }

   private var location_form: Node?
   {
      guard let key, let location = LocationEdits.locations(data).child(key) else
      {
         return nil
      }

      let banners = [LocationsPanel.NONE] + LocationEdits.styles(data).keys
      let preview = location.child("preview")
      let show = preview.map { $0.text("show") ?? LocationEdits.ALWAYS } ?? LocationsPanel.NO_PREVIEW

      return .column(
         .text("Key", key) { [weak self] in self?.rename_location($0.trimmed) }
            .with(tip: "What maps name; renaming it changes them too"),
         .text("Banner text", location.text("name") ?? "") { [weak self] name in
            if name != location.text("name")
            {
               self?.change("Change location") { try LocationEdits.set_name($0, key, name) }
            }
         },
         .choice("Banner style", banners, location.text("banner") ?? LocationsPanel.NONE) { [weak self] name in
            let banner = name == LocationsPanel.NONE ? nil : name

            if banner != location.text("banner")
            {
               self?.change("Change location") { try LocationEdits.set_banner($0, key, banner) }
            }
         },
         .choice("Preview", [LocationsPanel.NO_PREVIEW] + LocationEdits.SHOWS, show) { [weak self] name in
            let show = name == LocationsPanel.NO_PREVIEW ? nil : name
            self?.change("Change preview") { try LocationEdits.set_preview($0, key, show) }
         }.with(tip: "always: every time the player enters the location; first: on the first visit"),
         sequences_view(key))
   }

   private func add_location()
   {
      guard let key = host.ask_text("Location", "Key (what maps name):", start: "")?.trimmed, !key.isEmpty,
            let name = host.ask_text("Location", "Banner text:", start: ""), !name.trimmed.isEmpty else
      {
         return
      }

      let banner = LocationEdits.styles(data).keys.first

      if change("Add location", { try LocationEdits.add($0, key, name: name, banner: banner) })
      {
         (self.key, sequence) = (key, nil)
         refresh()
      }
   }

   private func rename_location(_ name: String)
   {
      if let key, !name.isEmpty, name != key,
         edit("Rename location", { try LocationEdits.rename(world, key, to: name) })
      {
         self.key = name
      }

      refresh()
   }

   private func remove_location()
   {
      if let key
      {
         edit("Remove location") { try LocationEdits.remove(world, key) }
      }
   }

   // -- previews -----------------------------------------------------------------------------------------------------

   private func sequences_view(_ key: String) -> Node
   {
      let items = LocationEdits.sequences(data, key)?.items ?? []
      let entries = items.enumerated().map { ListEntry(String($0), LocationEdits.describe(entry: $1)) }
      let list = EntryList(entries, selected: sequence.map(String.init)) { [weak self] in
         self?.sequence = Int($0)
         self?.refresh()
      }
      let entry = sequence.flatMap { items.indices.contains($0) ? items[$0].object : nil }

      return .column(
         .label("Preview sequences (the last whose conditions all hold plays)"),
         Node(.list(list)).with(key: Key.SEQUENCES, height: LocationsPanel.SEQUENCES_HEIGHT),
         .row(.button("Add...") { [weak self] in self?.add_sequence(key) }
                 .with(key: Key.ADD_SEQUENCE, tip: "A capsule.sequence/1 file"),
              .button("Remove") { [weak self] in self?.remove_sequence(key) }
                 .with(key: Key.REMOVE_SEQUENCE, enabled: sequence != nil)),
         entry.map { sequence_form(key, $0) })
   }

   private func sequence_form(_ key: String, _ entry: JsonObject) -> Node
   {
      let when = LocationEdits.conditions(entry["when"])

      return .column(
         .text("Sequence", entry.text("sequence") ?? "") { [weak self] text in
            let file = text.trimmed

            if !file.isEmpty, file != entry.text("sequence")
            {
               self?.change_sequence { try LocationEdits.set_sequence($0, key, $1, file: file) }
            }
            else
            {
               self?.refresh()
            }
         },
         .text("When", when.joined(separator: ", "), placeholder: "always (else e.g. night)") { [weak self] text in
            let names = text.split(separator: ",").map { String($0).trimmed }.filter { !$0.isEmpty }

            if names != when
            {
               self?.change_sequence { try LocationEdits.set_sequence($0, key, $1, when: names) }
            }
         }.with(tip: "Encounter condition names (the world's), comma separated"))
   }

   private func change_sequence(_ work: (JsonObject, Int) throws -> Void)
   {
      if let sequence
      {
         change("Change preview sequence") { try work($0, sequence) }
      }
   }

   private func add_sequence(_ key: String)
   {
      if let file = ask_file("Preview sequence", LocationsPanel.SEQUENCE_ENDINGS)
      {
         change("Add preview sequence") { try LocationEdits.add_sequence($0, key, file) }
      }
   }

   private func remove_sequence(_ key: String)
   {
      if let sequence
      {
         change("Remove preview sequence") { try LocationEdits.remove_sequence($0, key, sequence) }
      }
   }
}
