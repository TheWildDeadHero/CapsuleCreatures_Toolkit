/// The worlds tree: worlds, their regions, their subregions and the maps in each, and the rules every level gives its
/// maps. The table says where each value comes from, for a level as for a map.
final class RegionsPanel: WorldPanel
{
   static let TREE = "tree"
   static let RULES = "rules"
   static let MAP_RULES = "map rules"

   private static let TREE_WIDTH = 380.0
   private static let MAP_RULES_HEIGHT = 110.0

   /// What a value nothing gives shows.
   private static let UNSET = "-"

   private static let VALUE_TIP = "true, 2, \"cave\", [\"dark\"] or {\"replace\": []}; a bare word is a name; empty: the " +
                                  "level gives no value"
   private static let MAP_VALUE_TIP = "\"region\", \"white\" or [{\"to\": \"cave\", \"out\": \"white\"}]; a bare word is a " +
                                      "name; empty: the map takes the value of its levels"

   /// An entry of the tree: a level, or a map when it has no kind.
   private struct Spot: Equatable
   {
      let kind: TreeLevel.Kind?
      let name: String

      var id: String { "\(kind?.rawValue ?? "map") \(name)" }
   }

   /// Renames a level in the game's other files.
   var on_rename: (WorldName, String, String) throws -> Void = { _, _, _ in }

   private var chosen: Spot?

   /// The rules chosen in the table and in the advanced one.
   private var rule: String?
   private var map_rule: String?

   private var shows_advanced = false

   /// The subregion picked for a map, or nil for the one it is in.
   private var target: String?

   /// The revisions the problem was found at.
   private var checked = ""
   private var known_problem: String?

   private var data: JsonObject { world.file.data }

   override func view() -> Node
   {
      let nodes = RegionEdits.has_tree(data) ? RegionEdits.tree(data, map_names: world.map_names) : []
      settle(nodes)
      return Node.split(is_horizontal: true, tree_view(nodes).with(width: RegionsPanel.TREE_WIDTH),
                        rules_view.with(fills: true)).with(fills: true)
   }

   // -- the tree -----------------------------------------------------------------------------------------------------

   private static func spots(_ nodes: [MapNode]) -> [Spot]
   {
      return nodes.flatMap { [Spot(kind: $0.level, name: $0.name)] + spots($0.children) }
   }

   /// Lets go of what an undo or another tab has taken away.
   private func settle(_ nodes: [MapNode])
   {
      if let wanted = chosen, !RegionsPanel.spots(nodes).contains(wanted)
      {
         chosen = nil
      }

      target = target.flatMap { RegionEdits.names(data, .subregion).contains($0) ? $0 : nil }
   }

   private func choose(_ spot: Spot?)
   {
      (chosen, target) = (spot, nil)
      refresh()
   }

   private static func entries(_ nodes: [MapNode]) -> [ListEntry]
   {
      return nodes.map { node in
         ListEntry(Spot(kind: node.level, name: node.name).id, node.name, detail: node.level?.rawValue ?? "",
                   entries: entries(node.children))
      }
   }

   private func tree_view(_ nodes: [MapNode]) -> Node
   {
      let list = EntryList(RegionsPanel.entries(nodes), selected: chosen?.id) { [weak self] id in
         self?.choose(RegionsPanel.spots(nodes).first { $0.id == id })
      }
      let is_level = chosen?.kind != nil
      let has_tree = !nodes.isEmpty
      let subregions = RegionEdits.names(data, .subregion)
      let map = chosen.flatMap { $0.kind == nil ? $0.name : nil }
      let current = map.flatMap { RegionEdits.subregion(data, of: $0) }

      return .column(
         .label("Every map is in one subregion. A subregion's rules apply to its maps unless a map sets its own, then " +
                "the region's, then the world's.", .muted),
         Node(.list(list)).with(key: RegionsPanel.TREE, fills: true),
         .row(add_button(.world, "Add a world to the tree"),
              add_button(.region, "Add a region to the chosen world"),
              add_button(.subregion, "Add a subregion to the chosen region")),
         .row(.button("Rename...") { [weak self] in self?.rename() }.with(enabled: is_level),
              .button("Remove") { [weak self] in self?.remove() }
                 .with(tip: "Remove the chosen level; it must hold no map", enabled: is_level),
              .button("From map groups") { [weak self] in self?.build() }
                 .with(tip: "One world, with a region for each of the map groups at the top", enabled: !has_tree)),
         .row(Node.choice("Subregion", subregions, target ?? current) { [weak self] in
                 self?.target = $0
                 self?.refresh()
              }.with(enabled: map != nil, fills: true),
              .button("Move") { [weak self] in self?.move() }
                 .with(tip: "Put the chosen map into this subregion",
                       enabled: map != nil && target != nil && target != current)))
   }

   private func add_button(_ kind: TreeLevel.Kind, _ tip: String) -> Node
   {
      let is_ready = kind.above == nil || level_above(kind) != nil
      return .button("Add \(kind.rawValue)...") { [weak self] in self?.add(kind) }.with(tip: tip, enabled: is_ready)
   }

   /// The level a new one goes into: the chosen one of the kind above it, or the one above the chosen.
   private func level_above(_ kind: TreeLevel.Kind) -> String?
   {
      guard let wanted = kind.above else
      {
         return nil
      }

      guard let chosen else
      {
         return RegionEdits.names(data, wanted).first
      }

      guard var at = chosen.kind else
      {
         let place = RegionEdits.place(data, of: chosen.name)
         return wanted == .world ? place?.first : place?.dropFirst().first
      }

      var name: String? = chosen.name

      while at != wanted, let above = at.above
      {
         name = name.flatMap { RegionEdits.parent(data, of: at, $0)?.text("name") }
         at = above
      }

      // With a world chosen, a new subregion goes into its first region.
      return at == wanted ? name : name.flatMap { RegionEdits.find(data, at, $0) }?.objects(at.children_key).first?.text("name")
   }

   private func add(_ kind: TreeLevel.Kind)
   {
      let parent = level_above(kind)

      if let name = host.ask_text("Add \(kind.rawValue)", "Name of the new \(kind.rawValue)", start: "")?.trimmed,
         change("Add \(kind.rawValue)", { try RegionEdits.add($0, kind, name, in: parent) })
      {
         choose(Spot(kind: kind, name: name))
      }
   }

   private func rename()
   {
      if let chosen, let kind = chosen.kind,
         let name = host.ask_text("Rename", "New name of \(chosen.id)", start: chosen.name)?.trimmed,
         name != chosen.name,
         rename(kind, chosen.name, to: name)
      {
         choose(Spot(kind: kind, name: name))
      }
   }

   /// Renames a level; the game's other files that name it follow in the same undo step.
   private func rename(_ kind: TreeLevel.Kind, _ old: String, to new: String) -> Bool
   {
      let label = "Rename \(kind.rawValue)"
      return edit(label)
      {
         try EditGroup.run(label)
         {
            try world.file.edit(label) { try RegionEdits.rename(data, kind, old, to: new) }
            try on_rename(.level(kind), old, new)
         }
      }
   }

   private func remove()
   {
      if let chosen, let kind = chosen.kind
      {
         change("Remove \(kind.rawValue)") { try RegionEdits.remove($0, kind, chosen.name) }
      }
   }

   private func build()
   {
      change("Worlds tree from map groups") { try RegionEdits.build_from_groups($0) }
   }

   private func move()
   {
      if let chosen, chosen.kind == nil, let target
      {
         change("Move map") { try RegionEdits.move($0, map: chosen.name, to: target) }
      }
   }

   // -- the rules ----------------------------------------------------------------------------------------------------

   private var rules_view: Node
   {
      let advanced = Node.check("Advanced configuration", shows_advanced) { [weak self] in
         self?.shows_advanced = $0
         self?.refresh()
      }.with(tip: "Settings most games never need")

      guard RegionEdits.has_tree(data) else
      {
         return .column(.label("This world has no worlds tree. Add a world, or build the tree from the map groups."),
                        advanced, shows_advanced ? repeat_check : nil, problem_label)
      }

      guard let chosen else
      {
         return .column(.label("Choose a level to see and set its rules, or a map to see the values it gets."), advanced,
                        shows_advanced ? repeat_check : nil, problem_label)
      }

      guard let kind = chosen.kind else
      {
         return map_view(chosen.name, advanced)
      }

      let level = RegionEdits.find(data, kind, chosen.name) ?? JsonObject()
      let rows = (try? RegionEdits.rows(data, kind, chosen.name)) ?? []
      let title = "\(kind.rawValue.prefix(1).uppercased())\(kind.rawValue.dropFirst()) \(chosen.name)"

      return .column(
         .label("\(title): its rules (\"here\") and those it inherits."),
         table(rows, chosen: rule) { [weak self] in self?.rule = $0 }.with(key: RegionsPanel.RULES, fills: true),
         rule_field("Value here", rule, rule.map { RegionEdits.rule(level, $0) }, RegionsPanel.VALUE_TIP) {
            [weak self] key, value in
            self?.checked_change("Rule") { try RegionEdits.set_rule($0, kind, chosen.name, key, value) }
         },
         .text("Shown name", RegionEdits.label(level) ?? "") { [weak self] text in
            self?.checked_change("Shown name") { try RegionEdits.set_label($0, kind, chosen.name, text) }
         }.with(key: "label \(chosen.id)", tip: "The name a player sees; empty: none"),
         advanced, shows_advanced ? repeat_check : nil, problem_label)
   }

   private func map_view(_ name: String, _ advanced: Node) -> Node
   {
      let place = RegionEdits.place(data, of: name)?.joined(separator: " / ") ?? "in no subregion"
      let rows = (try? RegionEdits.rows(world, map: name)) ?? []
      let kept = Set(TreeProperty.ALL.filter(\.is_advanced).map(\.key))
      let own = map_rule.flatMap { key in (try? world.map(name))?.data[key] }

      return .column(
         .label("Map \(name) (\(place)): the values it gets and where each comes from. Its own values are set on the " +
                "Field tab, those of the advanced configuration below."),
         table(rows.filter { !kept.contains($0.key) }, chosen: rule) { [weak self] in self?.rule = $0 }
            .with(key: RegionsPanel.RULES, fills: true),
         advanced,
         shows_advanced ? repeat_check : nil,
         shows_advanced ? table(rows.filter { kept.contains($0.key) }, chosen: map_rule) { [weak self] in
            self?.map_rule = $0
         }.with(key: RegionsPanel.MAP_RULES, height: RegionsPanel.MAP_RULES_HEIGHT) : nil,
         shows_advanced ? rule_field("Map's own value", map_rule, own, RegionsPanel.MAP_VALUE_TIP) {
            [weak self] key, value in
            self?.checked_change("Map rule", map: name) { try RegionEdits.set_map_rule($0, key, value) }
         } : nil,
         problem_label)
   }

   private func table(_ rows: [RegionEdits.Row], chosen: String?, _ choose: @escaping (String) -> Void) -> Node
   {
      let cells = rows.map { row in
         [row.group, row.key, row.value ?? RegionsPanel.UNSET, row.source].map { DataTable.Cell($0) }
      }

      return Node(.table(DataTable(["Group", "Rule", "Value", "From"].map { .init($0) }, cells,
                                   selected: rows.firstIndex { $0.key == chosen }, select:
      { [weak self] in
         choose(rows[$0].key)
         self?.refresh()
      })))
   }

   /// The field of a rule's own value, with the values to pick from.
   private func rule_field(_ label: String, _ key: String?, _ value: Json?, _ tip: String,
                           _ set: @escaping (String, Json) -> Void) -> Node
   {
      let shown = value.flatMap { $0.is_null ? nil : JsonText.format_flat($0) } ?? ""
      let help = TreeProperty.ALL.first { $0.key == key }?.help

      return .column(
         .text(label, shown, names: key.map(offered) ?? []) { text in
            if let key
            {
               set(key, RegionsPanel.value(from: text))
            }
         }.with(key: "\(label) \(chosen?.id ?? "") \(key ?? "")", tip: tip, enabled: key != nil),
         .label(help ?? "Choose a rule in the table to set it.", .muted))
   }

   /// The value a text means: JSON, or a bare word for a name; nothing clears the rule.
   static func value(from text: String) -> Json
   {
      let text = text.trimmed
      return text.isEmpty ? .null : (try? JsonText.parse(text)) ?? .string(text)
   }

   /// The values a rule may have, where they can be listed.
   private func offered(_ key: String) -> [String]
   {
      let names: [String]

      switch key
      {
         case "can_run", "escape_point":
            return ["true", "false"]

         case "darkness":
            return (0...FieldEdits.levels(data).count).map(String.init)

         case "flight_menu":
            names = WorldTree.FLIGHT_MENUS

         case "transition":
            names = WorldTree.TRANSITIONS

         case "location":
            names = data.child(LocationEdits.LOCATIONS)?.keys ?? []

         case "kind":
            names = data.texts(FieldEdits.MAP_KINDS)

         case "tags":
            return data.texts(FieldEdits.MAP_TAGS).map { JsonText.format_flat(.strings([$0])) }

         default:
            return []
      }

      return names.map { JsonText.format_flat(.string($0)) }
   }

   private var repeat_check: Node
   {
      return .check("Shown names may repeat", DisplayNames.duplicates_allowed(data)) { [weak self] is_on in
         self?.checked_change("Advanced configuration") { RegionEdits.set_duplicates_allowed($0, is_on) }
      }.with(tip: "Two locations, or two levels of a kind, may show the same name; internal names always stay unique")
   }

   // -- checking -----------------------------------------------------------------------------------------------------

   private var problem_label: Node? { problem.map { .label($0, .error) } }

   /// What the build refuses, found again after each change of the world or a map.
   private var problem: String?
   {
      let maps = world.map_names.map { (try? world.map($0).revision).map(String.init) ?? "-" }
      let state = "\(world.file.revision)|\(maps.joined(separator: ","))"

      if state != checked
      {
         (checked, known_problem) = (state, RegionEdits.problem(world))
      }

      return known_problem
   }

   /// A change of the world, or of a map, that is refused when the build would refuse it. A problem that was there before
   /// stands in no change's way.
   private func checked_change(_ label: String, map: String? = nil, _ work: (JsonObject) throws -> Void)
   {
      let before = problem
      let document = map.flatMap { try? world.map($0) }

      change(label, in: document) { [world] data in
         try work(data)

         if let problem = RegionEdits.problem(world), problem != before
         {
            throw DocumentError(problem)
         }
      }
   }
}
