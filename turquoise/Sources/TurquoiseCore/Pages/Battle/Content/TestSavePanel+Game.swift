/// The step counters, the game's own block and the shapes of its flags and variables in a test save.
extension TestSavePanel
{
   private static let BYTES_HEIGHT = 110.0

   /// The game's block as it is being written.
   struct GameForm
   {
      var version: Int
      var size: Int
      var bytes: String
   }

   // -- the step counters ---------------------------------------------------------------------------------------------

   var counters_group: Node
   {
      let rows = (try? save?.counters()) ?? []
      counter_row = counter_row.flatMap { rows.indices.contains($0) ? $0 : nil }

      let cells = rows.map { row in
         [row.name, String(row.counted), String(row.every), String(max(row.every - row.counted, 0))]
            .map { DataTable.Cell($0) }
      }
      let table = DataTable(["Step effect", "Counted", "Every", "Next run in"].map { DataTable.Column($0) }, cells,
                            selected: counter_row, select: { [weak self] in
                               self?.counter_row = $0
                               self?.counted = rows[$0].counted
                               self?.refresh()
                            })
      let picked = counter_row.map { rows[$0] }

      return .group("Step counters (steps counted towards each step effect's next run)", .column(
         Node(.table(table)).with(key: Control.COUNTERS, height: TestSavePanel.TABLE_HEIGHT),
         .row(.number("Counted", counted, 0...(StepEffectEdits.MAX_EVERY - 1)) { [weak self] in
                 self?.counted = $0
                 self?.refresh()
              }.with(key: Control.COUNTED, enabled: picked != nil),
              .button("Set") { [weak self] in
                 if let self, let picked
                 {
                    self.change_save("Step counter") { try $0.set_counter(picked.name, self.counted) }
                 }
              }.with(tip: "Set the selected step effect's counter", enabled: picked != nil))))
   }

   // -- the game's block ----------------------------------------------------------------------------------------------

   var game_group: Node
   {
      let (stated, problem) = stated_game
      let form = game_form ?? stated
      let info = problem ?? save?.game_block_summary ?? "(no game block: the save file has none)"
      let is_on = save != nil
      var code = CodeField(text: form.bytes, color: { _ in [] }, commit: type_game { $0.bytes = $1 })
      code.placeholder = "hex bytes (the rest of the block is zeros)"
      code.is_read_only = !is_on

      return .group("Game block (the game's own save data)", .column(
         .row(.number("Version", form.version, 0...GameBlock.MAX_VERSION, type_game { $0.version = $1 })
                 .with(tip: "The version the game states for its block; the game doesn't load another one",
                       enabled: is_on),
              .number("Size", form.size, 1...Int(Int32.max), type_game { $0.size = $1 })
                 .with(tip: "The block's bytes, as the game states them; the game doesn't load another size",
                       enabled: is_on),
              .button("Apply") { [weak self] in self?.set_game(form) }
                 .with(key: Control.GAME_APPLY, tip: "Write the version, size and bytes", enabled: is_on),
              .button("From a save file…") { [weak self] in self?.read_game() }
                 .with(tip: "Take the block of a save the game wrote", enabled: is_on),
              .button("Remove") { [weak self] in self?.remove_game() }
                 .with(key: Control.GAME_REMOVE, tip: "The save file has no game block", enabled: is_on)),
         Node(.code(code)).with(key: Control.GAME_BYTES, height: TestSavePanel.BYTES_HEIGHT),
         .label(info, problem == nil ? .muted : .error)))
   }

   /// The save's block, and what is wrong with it.
   private var stated_game: (form: GameForm, problem: String?)
   {
      do
      {
         let block = try save?.game_block()
         let bytes = block?.rows.map(\.bytes).joined(separator: "\n") ?? ""
         return (GameForm(version: block?.version ?? 0, size: block?.size ?? 1, bytes: bytes), nil)
      }
      catch
      {
         return (GameForm(version: 0, size: 1, bytes: ""), words(for: error))
      }
   }

   /// Takes what is typed; the save changes with Apply only.
   private func type_game<Value>(_ set: @escaping (inout GameForm, Value) -> Void) -> (Value) -> Void
   {
      return { [weak self] value in
         guard let self else
         {
            return
         }

         var form = self.game_form ?? self.stated_game.form
         set(&form, value)
         self.game_form = form
      }
   }

   private func set_game(_ shown: GameForm)
   {
      let form = game_form ?? shown
      change_save("Game block")
      {
         try $0.set_game_block(version: form.version, size: form.size, hex: form.bytes)
         game_form = nil
      }
   }

   private func read_game()
   {
      guard let path = host.open_file(FileQuestion("Game block from a save file", ["sav", "bin"])) else
      {
         return
      }

      change_save("Game block from a save")
      {
         try $0.read_game_block(from: path)
         game_form = nil
      }
   }

   private func remove_game()
   {
      change_save("No game block")
      {
         $0.clear_game_block()
         game_form = nil
      }
   }

   // -- the shapes of the flags and variables -------------------------------------------------------------------------

   var shapes_group: Node
   {
      let text: String
      var has_scripts = true

      do
      {
         let history = try SaveHistory(project)
         has_scripts = history != nil
         let lines = history?.lines ?? ["(the game has no scripts manifest: no script banks in its save)"]
         text = lines.isEmpty ? "(no script storage)" : lines.joined(separator: "\n")
      }
      catch
      {
         text = words(for: error)
      }

      return .group("Save shapes (script banks)", .column(
         .label(text, .mono),
         .row(.button("Record shapes") { [weak self] in self?.record_shapes() }
                 .with(tip: "Add the shapes the save history lacks: older saves keep loading after flags or " +
                            "variables change", enabled: has_scripts))))
   }

   private func record_shapes()
   {
      attempt("Record save shapes")
      {
         if let history = try SaveHistory(project)
         {
            say("save history: \(try history.record()) shapes added")
         }
      }
   }
}
