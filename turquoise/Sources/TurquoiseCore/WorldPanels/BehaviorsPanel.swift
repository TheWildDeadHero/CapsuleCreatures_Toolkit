/// The world's behaviors: what the ground does to who walks on it.
final class BehaviorsPanel: WorldPanel
{
   static let BEHAVIORS = "behaviors"
   static let PASSABLE = "passable"

   private static let LIST_WIDTH = 260.0
   private static let PASSABLE_HEIGHT = 200.0

   private var selected: String?

   private var data: JsonObject { world.file.data }

   override func view() -> Node
   {
      let rows = BehaviorEdits.rows(data)
      let behavior = rows.first { $0.name == selected } ?? rows.first
      selected = behavior?.name

      let list = EntryList(rows.enumerated().map { ListEntry($1.name, "\($0) \($1.name)") }, selected: selected)
      { [weak self] in
         self?.selected = $0
         self?.refresh()
      }

      return Node.split(is_horizontal: true, Node.column(
         .label("Behaviors (index: the cells' behavior)"),
         Node(.list(list)).with(key: BehaviorsPanel.BEHAVIORS, fills: true),
         .row(.button("Add...") { [weak self] in self?.add() }.with(tip: "A new behavior, entered by every mode")))
         .with(width: BehaviorsPanel.LIST_WIDTH),
         .scroll(.column(behavior.map(form),
                         .label("Maps name behaviors in their behavior dictionaries.", .muted))).with(fills: true))
         .with(fills: true)
   }

   private func form(_ behavior: BehaviorEdits.Row) -> Node
   {
      let directions = Direction.allCases.map(\.rawValue)
      let direction = behavior.direction ?? directions[0]
      let name = behavior.name

      let walls = directions.map { side in
         Node.check(side, behavior.walls.contains(side)) { [weak self] is_on in
            let sides = directions.filter { $0 == side ? is_on : behavior.walls.contains($0) }
            self?.change("Behavior walls") { try BehaviorEdits.set_walls($0, name, sides) }
         }.with(key: "wall \(side)", tip: "A step leaving the cell \(side), or entering it from \(side), is blocked")
      }

      return .column(
         .check("Solid (nothing enters)", behavior.is_solid) { [weak self] is_on in
            self?.change("Behavior") { try BehaviorEdits.set_solid($0, name, is_on) }
         },
         .choice("Does", Behavior.KINDS, behavior.kind) { [weak self] kind in
            self?.change("Behavior") { try BehaviorEdits.set_kind($0, name, kind, direction) }
         }.with(tip: "slide: keeps the walker going until blocked; ledge: jumped over moving its direction (whatever " +
                     "the cell's own collision), a wall otherwise; push: a forced step; counter: A facing it talks " +
                     "to the object beyond"),
         .choice("Direction", directions, direction) { [weak self] direction in
            self?.change("Behavior") { try BehaviorEdits.set_kind($0, name, behavior.kind, direction) }
         }.with(enabled: behavior.direction != nil),
         Node(.row([.label("Walls")] + walls)),
         .check("Entered by every movement mode", behavior.passable == nil) { [weak self] is_on in
            self?.set_passable(name, is_on ? nil : self.map { ModeEdits.names($0.data) })
         },
         behavior.passable.map { passable_list(name, $0) })
   }

   private func passable_list(_ name: String, _ passable: [String]) -> Node
   {
      let modes = ModeEdits.names(data)
      let list = EntryList(modes.map { ListEntry($0, $0, ticked: passable.contains($0)) }, selected: nil, tick:
      { [weak self] mode, is_on in
         self?.set_passable(name, modes.filter { $0 == mode ? is_on : passable.contains($0) })
      }, select: { _ in })
      return Node(.list(list)).with(key: BehaviorsPanel.PASSABLE, height: BehaviorsPanel.PASSABLE_HEIGHT)
   }

   private func set_passable(_ name: String, _ modes: [String]?)
   {
      change("Behavior") { try BehaviorEdits.set_passable($0, name, modes) }
   }

   private func add()
   {
      if let name = host.ask_text("Add behavior", "Name:", start: "")?.trimmed, !name.isEmpty,
         change("Add behavior", { try BehaviorEdits.add($0, name) })
      {
         selected = name
         refresh()
      }
   }
}
