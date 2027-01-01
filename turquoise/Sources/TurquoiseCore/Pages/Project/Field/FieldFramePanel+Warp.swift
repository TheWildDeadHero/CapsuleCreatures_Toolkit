/// The Warp tab: how the player leaves a map and arrives on the next.
extension FieldFramePanel
{
   private static let SEPARATOR = ","
   private static let MANY = "none (names, separated by commas)"
   private static let CHOICES = [
      ("door_enter", "Enters a door", [("toward", "toward: toward the door's cell"),
                                       ("walk_up", "walk_up: walks up into it")]),
      ("exit_door", "Leaves a door", [("door_data", "door_data: the door's exit direction"),
                                      ("walk_down", "walk_down: walks down out of it")])]
   private static let STEP_WIDTH = 120.0
   private static let TABLE_HEIGHT = 160.0

   private func warp() -> JsonObject? { data?.child(FieldFormat.WARP) }

   private func names(_ key: String) -> [String]
   {
      return (warp()?[key].array?.items ?? []).compactMap(FieldFormat.bare)
   }

   private func set_names(_ key: String, _ typed: String)
   {
      let given = typed.split(separator: ",").map { String($0).trimmed }.filter { !$0.isEmpty }

      if names(key) != given
      {
         change("Warp \(key)") { try FieldSections.set_warp_hooks($0, key, given) }
      }
   }

   private func set_hook(_ key: String, _ typed: String)
   {
      let name = FieldFramePanel.name(typed)

      if warp().flatMap({ FieldFormat.bare($0[key]) }) != name
      {
         change("Warp \(key)") { try FieldSections.set_warp_hook($0, key, name) }
      }
   }

   private func set_covered_hook(_ row: Int, _ typed: String)
   {
      let name = FieldFramePanel.name(typed)
      let was = warp()?.child(FieldFormat.ON_LOAD_FRAME).flatMap { FieldFormat.bare($0["\(row + 1)"]) }

      if was != name
      {
         change("Covered frame hook") { try FieldSections.set_load_frame_hook($0, row + 1, name) }
      }
   }

   private func set_fade_in(_ typed: String, _ step: Int)
   {
      let name = FieldFramePanel.name(typed)
      let was = warp()?.child(FieldFormat.FADE_IN)
      let old_name = was.flatMap { FieldFormat.bare($0[FieldFormat.WHEN]) }

      if old_name != name || (name != nil && was?.integer(FieldFormat.FADE_IN_STEP) != step)
      {
         change("Slow fade-in") { try FieldSections.set_fade_in($0, name, step) }
      }
   }

   private func start_hook() -> String? { warp().flatMap { FieldFormat.bare($0[FieldFormat.STARTING]) } }

   private func set_start(_ typed: String)
   {
      let name = FieldFramePanel.name(typed)

      if start_hook() != name
      {
         change("Warp starting hook") { try FieldSections.set_warp_start($0, name) }
      }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   private func door_choices(_ warp: JsonObject?) -> [Node]
   {
      return FieldFramePanel.CHOICES.map { key, label, options in
         let chosen = options.first { $0.0 == warp?.text(key) } ?? options[0]
         return .choice(label, options.map(\.1), chosen.1)
         { [weak self] picked in
            if let option = options.first(where: { $0.1 == picked }), option.0 != chosen.0
            {
               self?.change("Warp \(key)") { try FieldSections.set_warp_choice($0, key, option.0) }
            }
         }.with(enabled: is_own)
      }
   }

   private func hook_list(_ key: String, _ label: String) -> Node
   {
      return .text(label, names(key).joined(separator: FieldFramePanel.SEPARATOR + " "),
                   placeholder: FieldFramePanel.MANY)
      { [weak self] in
         self?.set_names(key, $0)
      }.with(enabled: is_own)
   }

   private func hook_field(_ key: String, _ label: String, _ without: String) -> Node
   {
      return .text(label, warp().flatMap { FieldFormat.bare($0[key]) } ?? "", placeholder: "none: \(without)")
      { [weak self] in
         self?.set_hook(key, $0)
      }.with(enabled: is_own)
   }

   private func covered_table(_ frames: Int, _ warp: JsonObject?) -> Node?
   {
      let hooks = warp?.child(FieldFormat.ON_LOAD_FRAME)
      let rows = (0..<frames).map { row in
         [DataTable.Cell("\(row + 1)"), DataTable.Cell(hooks.flatMap { FieldFormat.bare($0["\(row + 1)"]) } ?? "")]
      }
      let columns = [DataTable.Column("Covered frame"),
                     DataTable.Column("Hook (empty: none)", is_own ? .text : .fixed)]
      return frames == 0 ? nil : Node(.table(DataTable(columns, rows, commit:
      { [weak self] row, _, text in
         self?.set_covered_hook(row, text)
      }))).with(key: Key.COVERED, height: FieldFramePanel.TABLE_HEIGHT)
   }

   func warp_view(_ data: JsonObject) -> Node
   {
      let warp = data.child(FieldFormat.WARP)
      let frames = max(warp?.integer(FieldFormat.LOAD_FRAMES) ?? 0, 0)
      let fade_in = warp?.child(FieldFormat.FADE_IN)
      let when = fade_in.flatMap { FieldFormat.bare($0[FieldFormat.WHEN]) } ?? ""
      let step = fade_in?.integer(FieldFormat.FADE_IN_STEP) ?? 1
      let covered = Node.number("Covered frames (0: it loads the frame it is covered)", frames,
                                0...FieldFormat.BYTE_MAX)
      { [weak self] count in
         if count != frames
         {
            self?.change("Covered frames") { try FieldSections.set_load_frames($0, count) }
         }
      }.with(enabled: is_own)
      let slow = Node.row(
         .text("Slow fade-in while (condition)", when, placeholder: "none: the fade-in's own speed")
         { [weak self] in
            self?.set_fade_in($0, step)
         }.with(enabled: is_own, fills: true),
         .number("Step", step, 1...FieldFormat.FADE_FULL) { [weak self] in self?.set_fade_in(when, $0) }
            .with(enabled: is_own, width: FieldFramePanel.STEP_WIDTH))
      let runs = Node.check("The field runs (idle) in every phase, not only at the doors",
                            warp?[FieldFormat.FIELD_RUNS].flag == true)
      { [weak self] runs in
         self?.change("Warp field_runs") { try FieldSections.set_field_runs($0, runs) }
      }.with(enabled: is_own)
      let start = Node.text("A script's or a slot's warp starts (hook)", start_hook() ?? "",
                            placeholder: "none: the runner's own warp")
      { [weak self] in
         self?.set_start($0)
      }.with(enabled: is_own)

      let rows: [Node?] = [
         hook_list("leave", "As it covers (hooks)"),
         hook_list("covered_until", "Covered until (conditions)"),
         covered,
         covered_table(frames, warp),
         hook_field(FieldFormat.ARRIVE_WITH, "Loads with (hook)", "the runner loads the destination"),
         hook_list("arrive", "Once it shows (hooks)"),
         slow,
         hook_field(FieldFormat.EXIT_HOOK, "Game's exit (condition)", "the runner's fade-in"),
         runs, start,
         .label("Hooks are functions of the game's (a link error if it does not define them); a condition answers " +
                "true or false. Empty fields keep the runner's own warp.", .muted)]
      return .column(door_choices(warp) + rows.compactMap { $0 })
   }
}
