/// The build settings of the game: each one set here or left to the engine.
final class BuildSettingsPanel: ProjectPanel
{
   private static let VALUE_WIDTH = 140.0
   private static let NAME_WIDTH = 220.0

   /// The values of settings that were switched off, so switching them on again brings them back.
   private var kept: [String: Json] = [:]

   private func change(_ title: String, _ work: () throws -> Void) { attempt(title, work) }

   private func give(_ row: BuildSettingEdits.Row, _ is_given: Bool)
   {
      let key = row.setting.key

      change(is_given ? "Set \(key)" : "Use the default \(key)")
      {
         if is_given
         {
            try BuildSettingEdits.set(game.document, key, kept[key] ?? .int(row.value))
         }
         else
         {
            kept[key] = .int(row.value)
            try BuildSettingEdits.clear(game.document, key)
         }
      }
   }

   private func line(_ row: BuildSettingEdits.Row) -> Node
   {
      let setting = row.setting
      let value = Node.text(setting.key + " value", row.shown)
      { [weak self] text in
         self?.change("Set \(setting.key)")
         {
            if let self { try BuildSettingEdits.set(self.game.document, setting.key, .string(text)) }
         }
      }

      return .column(
         .row(.check(setting.key, row.is_given) { [weak self] in self?.give(row, $0) }
                 .with(width: BuildSettingsPanel.NAME_WIDTH),
              value.with(enabled: row.is_given, width: BuildSettingsPanel.VALUE_WIDTH, label_hidden: true),
              .label("\(setting.text). Default \(setting.show(setting.default_value)).", .muted).with(fills: true)),
         row.error.map { .label($0, .error) }).with(key: setting.key)
   }

   private func waits(_ row: BuildSettingEdits.Row) -> Node
   {
      let choices = WaitStates.PARTS.map { part in
         let position = part.position(in: row.value)
         return Node(.choice(Choice(label: part.label, options: part.labels, selected: position)
         { [weak self] picked in
            self?.change("Set WAITCNT \(part.name)")
            {
               if let self { try BuildSettingEdits.set_waits(self.game.document, [(part.name, part.choices[picked])]) }
            }
         })).with(enabled: row.is_given)
      }
      return .group("Wait states of the GBA (WAITCNT)", .column(choices))
   }

   override func view() -> Node
   {
      let rows: [BuildSettingEdits.Row]

      do
      {
         rows = try BuildSettingEdits.rows(game.document)
      }
      catch
      {
         return .column(.label(words(for: error), .error))
      }

      let problems = BuildSettingEdits.problems(game.document).map {
         Node.label(($0.is_error ? "error: " : "warning: ") + $0.text, $0.is_error ? .error : .warning)
      }
      let wait_states = rows.first { $0.setting.key == BuildSettings.WAIT_STATES }

      return .scroll(.column([
         .label("Runtime build settings", .heading),
         .label("Unchecked settings use the engine's default. A CMake cache variable of the same name (for example " +
                "CAPSULE_VRAM_BUDGET_CYCLES) overrides every game's value.", .muted)]
         + rows.map(line) + [wait_states.map(waits)].compactMap { $0 } + problems))
   }
}
