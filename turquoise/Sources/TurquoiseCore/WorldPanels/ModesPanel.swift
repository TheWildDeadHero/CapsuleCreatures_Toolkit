/// The world's movement modes: on foot, and what scripts switch to.
final class ModesPanel: WorldPanel
{
   static let MODES = "modes"
   static let PASSABLE = "passable"

   private static let LIST_WIDTH = 260.0
   private static let PASSABLE_HEIGHT = 200.0

   private var selected: String?

   private var data: JsonObject { world.file.data }

   override func view() -> Node
   {
      let rows = ModeEdits.rows(data)
      let index = rows.firstIndex { $0.name == selected } ?? 0
      let mode = rows.indices.contains(index) ? rows[index] : nil
      selected = mode?.name

      let list = EntryList(rows.enumerated().map { ListEntry($1.name, "\($0) \($1.name)") }, selected: selected)
      { [weak self] in
         self?.selected = $0
         self?.refresh()
      }
      let can_move = index > 0

      return Node.split(is_horizontal: true, Node.column(
         .label("Class 0 is on foot; scripts switch with `vehicle NAME;`.", .muted),
         Node(.list(list)).with(key: ModesPanel.MODES, fills: true),
         .row(.button("Add...") { [weak self] in self?.add() },
              .button("Rename...") { [weak self] in self?.rename() }.with(enabled: mode != nil),
              .button("Remove") { [weak self] in self?.remove() }.with(enabled: can_move)),
         .row(.button("Up") { [weak self] in self?.move(by: -1) }
                 .with(tip: "Lower class number (class 0 stays on foot)", enabled: index > 1),
              .button("Down") { [weak self] in self?.move(by: 1) }
                 .with(tip: "Higher class number", enabled: can_move && index + 1 < rows.count)))
         .with(width: ModesPanel.LIST_WIDTH),
         .scroll(.column(mode.map { form($0, is_foot: index == 0) },
                         LevelEdits.problem(data).map { .label($0, .error) })).with(fills: true)).with(fills: true)
   }

   private func form(_ mode: ModeEdits.Row, is_foot: Bool) -> Node
   {
      func speed(_ label: String, _ field: String, _ value: Int) -> Node
      {
         return .choice(label, VehicleClass.SPEEDS.map(String.init), String(value)) { [weak self] in
            self?.set(field, .optional(Int($0)))
         }
      }

      /// A check box whose cleared state is the default.
      func check(_ label: String, _ field: String, _ value: Bool) -> Node
      {
         return .check(label, value) { [weak self] in self?.set(field, $0 ? true : .null) }
      }

      return .column(
         speed("Walk speed (pixels per frame)", ModeEdits.WALK, mode.walk),
         speed("Run speed (pixels per frame)", ModeEdits.RUN, mode.run),
         .check("May run", mode.can_run) { [weak self] in self?.set(ModeEdits.CAN_RUN, $0 ? .null : false) },
         check("Steps back onto land on foot (dismount)", ModeEdits.DISMOUNT, mode.dismount).with(enabled: !is_foot),
         .number("Turn in place (frames, 0: the field's own)", mode.turn_frames, 0...VehicleClass.MAX_TURN_FRAMES)
         { [weak self] in self?.set(ModeEdits.TURN_FRAMES, $0 == 0 ? .null : .int($0)) },
         check("Bumps into what blocks it (walks in place)", ModeEdits.BUMPS, mode.bumps),
         check("Keeps moving into another held direction (no turn first)", ModeEdits.KEEPS_MOVING, mode.keeps_moving),
         .number("First animation", mode.first_animation, 0...VehicleClass.MAX_FIRST_ANIMATION)
         { [weak self] in self?.set(ModeEdits.FIRST_ANIMATION, $0 == 0 ? .null : .int($0)) }
            .with(tip: "The sprite animation its set starts at, a multiple of \(VehicleClass.ANIMATION_SET)"),
         .check("Enters every behavior that lets it in", mode.passable == nil) { [weak self] in
            self?.set(ModeEdits.PASSABLE, $0 ? .null : .strings(mode.enters))
         },
         mode.passable.map { passable_list($0) },
         .label("Enters: \(mode.enters.isEmpty ? "nothing" : mode.enters.joined(separator: ", "))"))
   }

   private func passable_list(_ passable: [String]) -> Node
   {
      let names = ModeEdits.behaviors(data)
      let list = EntryList(names.map { ListEntry($0, $0, ticked: passable.contains($0)) }, selected: nil, tick:
      { [weak self] name, is_on in
         self?.set(ModeEdits.PASSABLE, .strings(names.filter { $0 == name ? is_on : passable.contains($0) }))
      }, select: { _ in })
      return Node(.list(list)).with(key: ModesPanel.PASSABLE, height: ModesPanel.PASSABLE_HEIGHT)
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   private func set(_ field: String, _ value: Json)
   {
      if let selected
      {
         change("Mode") { try ModeEdits.set($0, selected, field, value) }
      }
   }

   private func add()
   {
      if let name = host.ask_text("Add movement mode", "Name:", start: ""),
         change("Add mode", { try ModeEdits.add($0, name) })
      {
         selected = name.trimmed
         refresh()
      }
   }

   /// Whether to go ahead with a change the game's scripts don't follow.
   private func scripts_allow(_ name: String, _ action: String) -> Bool
   {
      let uses = ModeEdits.script_uses(world.file.path, name)

      return uses.isEmpty || host.confirm("Movement mode", "The game's scripts name \(JsonText.repr(name)):\n" +
                                          uses.joined(separator: "\n") + "\n\nThey are not rewritten. Go ahead?",
                                          action: action)
   }

   private func rename()
   {
      if let old = selected, let new = host.ask_text("Rename movement mode", "New name:", start: old),
         scripts_allow(old, "Rename"), change("Rename mode", { try ModeEdits.rename($0, old, to: new) })
      {
         selected = new.trimmed
         refresh()
      }
   }

   private func remove()
   {
      if let selected, scripts_allow(selected, "Remove")
      {
         change("Remove mode") { try ModeEdits.remove($0, selected) }
      }
   }

   private func move(by delta: Int)
   {
      if let selected
      {
         change("Move mode") { try ModeEdits.move($0, selected, by: delta) }
      }
   }
}
