/// The battle formats: how many sides and positions there are, who reaches whom and where each stands on the screen.
final class FormatsPanel: EntryPanel
{
   /// The words of the page's controls, and the keys of those without a word of their own.
   enum Label
   {
      static let SIDES = "Sides"
      static let RANGE = "Range"
      static let FAINTED = "Target fainted"
      static let CLEAR_STANDS = "At first positions"
      static let PLACES = "places"
      static let STANDS = "stands"
      static let PICTURE = "screen"

      static func side(_ index: Int) -> String { "Side \(index)" }
   }

   private static let TABLE_WIDTH = 260.0

   /// The heights of a table's row and head.
   private static let ROW_HEIGHT = 24.0
   private static let HEAD_HEIGHT = 34.0

   override var id: String { "formats" }
   override var title: String { "Formats" }
   override var group: BattleGroup { .structure }
   override var kind: String { "formats" }

   override func remove_entry(_ name: String) throws { try FormatEdits.remove(project, name) }

   override func form(_ entry: JsonObject) -> Node
   {
      guard let name = picked, let row = FormatEdits.rows(project).first(where: { $0.name == name }) else
      {
         return .column()
      }

      let note = "A format puts \(BattleTurn.MIN_SIDES)-\(BattleTurn.MAX_SIDES) sides on the field, at most " +
                 "\(BattleTurn.MAX_POSITIONS) positions in all, numbered side by side. Each position has a screen " +
                 "place; each side's presenters stand at its stand (default: its first position)."
      let caption = row.error ?? "\(name): \(row.positions) positions"
      let image = FormatPicture.draw(row.layout, stands: row.stands, caption: caption)

      return .column(
         .label(note, .muted),
         sides(name, row),
         choice(Label.RANGE, name, FormatEdits.RANGE_KEY, row.range),
         choice(Label.FAINTED, name, FormatEdits.FAINTED_KEY, row.on_target_fainted),
         party(name, row),
         .row(.column(.label("Screen places"), places(name, row)),
              .column(.label("Presenter stands" + (row.own_stands ? "" : " (the first positions)")),
                      stands(name, row),
                      .button(Label.CLEAR_STANDS) { [weak self] in self?.clear_stands(name) }
                         .with(tip: "Drop the format's own stands: each side stands at its first position"))),
         Node(.picture(PixelPicture(image, zoom: FormatPicture.ZOOM))).with(key: Label.PICTURE),
         row.error.map { .label($0, .error) })
   }

   /// The number of sides with the positions of each.
   private func sides(_ name: String, _ row: FormatEdits.Row) -> Node
   {
      let counts = row.sides.map(\.count)

      let fields = counts.enumerated().map { side, count in
         Node.number(Label.side(side), count, 1...BattleTurn.MAX_POSITIONS) { [weak self] value in
            var changed = counts
            changed[side] = value
            self?.set_sides(name, counts, changed)
         }
      }
      let count = Node.number(Label.SIDES, counts.count, BattleTurn.MIN_SIDES...BattleTurn.MAX_SIDES)
      { [weak self] value in
         let added = [Int](repeating: 1, count: max(0, value - counts.count))
         self?.set_sides(name, counts, counts.prefix(value) + added)
      }

      return .row([count, .label("positions per side:")] + fields)
   }

   private func set_sides(_ name: String, _ old: [Int], _ counts: [Int])
   {
      if counts != old
      {
         change("Format sides") { try FormatEdits.set_sides(project, name, counts) }
      }
   }

   private func choice(_ label: String, _ name: String, _ key: String, _ value: String?) -> Node
   {
      return .choice(label, FormatEdits.CHOICES[key] ?? [], value) { [weak self] picked in
         self?.set(name, key, .string(picked), from: Json.optional(value))
      }
   }

   private func party(_ name: String, _ row: FormatEdits.Row) -> Node
   {
      let most = max(RecordEdits.party_size(project), row.party_max ?? 0)
      let old = row.party_max ?? 0

      return .row(.number("Most per \(word("party"))", old, 0...most)
                  { [weak self] value in
                     self?.set(name, FormatEdits.PARTY_MAX_KEY, value > 0 ? .int(value) : .null,
                               from: Json.optional(row.party_max))
                  },
                  .label(old == 0 ? "party size" : "", .muted))
   }

   private func set(_ name: String, _ key: String, _ value: Json, from old: Json)
   {
      if value != old
      {
         change("Format \(key)") { try FormatEdits.set(project, name, key, value) }
      }
   }

   // -- places -------------------------------------------------------------------------------------------------------

   private func places(_ name: String, _ row: FormatEdits.Row) -> Node
   {
      let rows = row.layout.enumerated().map { position, place -> [String] in
         let side = row.sides.firstIndex { $0.contains(position) }
         return [String(position), side.map(String.init) ?? "?"] + place.map(String.init)
      }
      return table(Label.PLACES, ["Position", "Side"], rows, name, .position)
   }

   private func stands(_ name: String, _ row: FormatEdits.Row) -> Node
   {
      let rows = row.stands.enumerated().map { [String($0)] + $1.map(String.init) }
      return table(Label.STANDS, ["Side"], rows, name, .stand, style: row.own_stands ? .normal : .muted)
   }

   /// A table of places; only their X and Y are changed.
   private func table(_ key: String, _ titles: [String], _ rows: [[String]], _ name: String,
                      _ kind: FormatEdits.PlaceKind, style: TextStyle = .normal) -> Node
   {
      let columns = titles.map { DataTable.Column($0) } + [DataTable.Column("X", .text), DataTable.Column("Y", .text)]
      let cells = rows.map { $0.map { DataTable.Cell($0, style) } }

      let table = DataTable(columns, cells, commit: { [weak self] index, column, text in
         var typed = rows[index]
         typed[column] = text.trimmed
         self?.set_place(name, kind, index, typed.suffix(from: titles.count).map { Int($0) })
      })
      let height = FormatsPanel.HEAD_HEIGHT + FormatsPanel.ROW_HEIGHT * Double(BattleTurn.MAX_POSITIONS)
      return Node(.table(table)).with(key: key, width: FormatsPanel.TABLE_WIDTH, height: height)
   }

   private func set_place(_ name: String, _ kind: FormatEdits.PlaceKind, _ index: Int, _ place: [Int?])
   {
      guard let x = place.first ?? nil, let y = place.last ?? nil else
      {
         say("Screen coordinates are whole numbers.")
         refresh()
         return
      }

      change("Format place") { try FormatEdits.set_place(project, name, kind, index, x: x, y: y) }
   }

   private func clear_stands(_ name: String)
   {
      change("Format stands") { _ = try FormatEdits.clear_stands(project, name) }
   }
}
