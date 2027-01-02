/// The Steps tab: the checks after the player moved, in their order, and the hooks of the field's scripts.
extension FieldFramePanel
{
   private static let MEANINGS = [
      "spotter": "a spotter's approach takes the frame",
      "on_frame": "an on-frame trigger takes it (its script starts at the event's turn)",
      "on_step": "a finished step: the game's hook may name a script (hook)",
      "check": "a game check when nothing took the frame: an encounter check (hook)",
      "event": "the field's event: a warp, a script (with a hook: the game's)",
      "expiry": "a timed field effect's expiry message",
      "trigger": "an on-frame trigger when nothing took the frame and the field is free",
      "frame_trigger": "an on-frame trigger whenever no script runs and no event waits"]
   private static let SCRIPT_LABELS = [
      "start": "Before a script starts (hook)",
      "end": "Once a script ended (hook)",
      "stop": "Stops a running script (condition)",
      FieldFormat.RELEASE: "As a script releases the field (hook)"]
   private static let CELL_LABELS = [
      "metatile": "A script's metatile (hook)",
      "movement": "A script's movement type (hook)"]
   private static let HOOK_WIDTH = 320.0
   private static let EARLIER = -1
   private static let LATER = 1

   private static func meaning(_ item: String) -> String { "\(item): \(MEANINGS[item] ?? item)" }

   private func add_step()
   {
      // Only an event of the engine's own items may have a hook.
      let is_plain = FieldFormat.STEP_ITEMS.contains(new_step) && new_step != FieldFormat.EVENT
      let item = FieldSteps.Item(name: new_step, hook: is_plain ? nil : FieldFramePanel.name(step_hook))
      var place = 0

      if change("Add step item", { place = try FieldSteps.add($0, item) })
      {
         picked_step = place
         refresh()
      }
   }

   private func remove_step()
   {
      guard let place = picked_step else
      {
         return say("Remove step item: select one first")
      }

      change("Remove step item") { try FieldSteps.remove($0, place) }
   }

   private func move_step(_ step: Int)
   {
      guard let place = picked_step else
      {
         return say("Move step item: select one first")
      }

      var next = place

      if change("Move step item", { next = try FieldSteps.move($0, place, by: step) })
      {
         picked_step = next
         refresh()
      }
   }

   private func set_no_step(_ kind: String, _ is_on: Bool, _ kinds: [String])
   {
      let next = FieldFormat.BEHAVIORS.filter { $0 == kind ? is_on : kinds.contains($0) }
      change("No step on") { try FieldSteps.set_no_step_on($0, next) }
   }

   private func set_script_hook(_ key: String, _ typed: String)
   {
      let name = FieldFramePanel.name(typed)

      if data?.child(FieldFormat.SCRIPTS).flatMap({ FieldFormat.bare($0[key]) }) != name
      {
         change("Script \(key) hook") { try FieldSections.set_script_hook($0, key, name) }
      }
   }

   private func set_cell_hook(_ key: String, _ typed: String)
   {
      let name = FieldFramePanel.name(typed)

      if data?.child(FieldFormat.CELLS).flatMap({ FieldFormat.bare($0[key]) }) != name
      {
         change("Map edit \(key) hook") { try FieldSections.set_cell_hook($0, key, name) }
      }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   private func step_list(_ data: JsonObject) -> Node
   {
      let order = FieldSteps.order(data)

      if let place = picked_step, !order.indices.contains(place)
      {
         picked_step = nil
      }

      let entries = order.enumerated().map { place, item in
         ListEntry("\(place)", item.hook.map { "\(item.name): \($0)" } ?? item.name,
                   tip: FieldFramePanel.MEANINGS[item.name])
      }
      return Node(.list(EntryList(entries, selected: picked_step.map(String.init))
      { [weak self] in
         self?.picked_step = Int($0)
         self?.refresh()
      })).with(key: Key.STEPS, fills: true)
   }

   private func step_buttons() -> Node
   {
      let items = FieldFormat.STEP_ITEMS + FieldFormat.STEP_HOOKS.map(\.0).filter { $0 != FieldFormat.EVENT }
      let labels = items.map(FieldFramePanel.meaning)

      return .column(
         .row(.choice("Item", labels, FieldFramePanel.meaning(new_step))
              { [weak self] picked in
                 self?.new_step = labels.firstIndex(of: picked).map { items[$0] } ?? items[0]
                 self?.refresh()
              }.with(enabled: is_own, fills: true),
              .text("Hook name", step_hook, placeholder: "on_step, check; an event's own")
              { [weak self] in
                 self?.step_hook = $0
              }.with(enabled: is_own, width: FieldFramePanel.HOOK_WIDTH)),
         .row(.button("Add") { [weak self] in self?.add_step() }
                 .with(tip: "Add it at the end (an event replaces the event)", enabled: is_own),
              .button("Remove") { [weak self] in self?.remove_step() }.with(enabled: is_own),
              .button("Up") { [weak self] in self?.move_step(FieldFramePanel.EARLIER) }
                 .with(tip: "Earlier: checked first", enabled: is_own),
              .button("Down") { [weak self] in self?.move_step(FieldFramePanel.LATER) }.with(enabled: is_own)))
   }

   func steps_view(_ data: JsonObject) -> Node
   {
      let kinds = FieldSteps.no_step_on(data)
      let scripts = data.child(FieldFormat.SCRIPTS)
      let grounds = FieldFormat.BEHAVIORS.map { kind in
         Node.check(kind, kinds.contains(kind)) { [weak self] in self?.set_no_step(kind, $0, kinds) }
            .with(enabled: is_own)
      }
      let hooks = FieldSections.SCRIPT_HOOKS.map { key, _ in
         Node.text(FieldFramePanel.SCRIPT_LABELS[key] ?? key, scripts.flatMap { FieldFormat.bare($0[key]) } ?? "",
                   placeholder: "none") { [weak self] in self?.set_script_hook(key, $0) }.with(enabled: is_own)
      }
      let cells = data.child(FieldFormat.CELLS)
      let cell_hooks = FieldFormat.CELL_HOOKS.map { key, _ in
         Node.text(FieldFramePanel.CELL_LABELS[key] ?? key, cells.flatMap { FieldFormat.bare($0[key]) } ?? "",
                   placeholder: "none: the engine's own ids") { [weak self] in self?.set_cell_hook(key, $0) }
            .with(enabled: is_own)
      }
      let stop = Node.check("A spotter's script ended: its group stops spotting until it spawns again",
                            scripts?[FieldFormat.SPOTTERS_STOP].is_truthy == true)
      { [weak self] stops in
         self?.change("Spotters stop") { try FieldSections.set_spotters_stop($0, stops) }
      }.with(enabled: is_own)

      return .column([step_list(data), step_buttons(), .row([.label("No step on:")] + grounds)] + hooks + cell_hooks +
                     [stop, .label("After the field moved the runner makes these checks in order; the first that " +
                                   "takes the frame wins, and the field's event is handled where \"event\" stands. " +
                                   "While the controls are locked only the event and frame_trigger run.", .muted)])
   }
}
