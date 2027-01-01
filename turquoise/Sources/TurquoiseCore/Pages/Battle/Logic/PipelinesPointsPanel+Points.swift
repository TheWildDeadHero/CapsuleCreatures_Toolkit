// The ruleset's points: where handlers change a value.
extension PipelinesPointsPanel
{
   private enum Column
   {
      static let HOLDER = 1
      static let SOURCES = 2
      static let LOWEST = 3
      static let HIGHEST = 4
   }

   private static let NAME_WIDTH = 130.0
   private static let HOLDER_WIDTH = 90.0
   private static let NUMBER_WIDTH = 80.0
   private static let USERS_WIDTH = 60.0
   private static let SEPARATOR = ","

   var points_view: Node
   {
      let names = PipelineEdits.point_names(project)
      point = point.flatMap { names.contains($0) ? $0 : nil }

      let reserved = PipelineEdits.RESERVED_POINTS.map { "\($0): \($1)" }.joined(separator: "; ")
      let note = "Sources run in the order listed, then their handlers; the point's range clamps its result once at " +
                 "the end. Hover over Users to see what uses a point. Reserved point names (declare one to use it): " +
                 reserved
      let columns = [
         DataTable.Column("Point", width: PipelinesPointsPanel.NAME_WIDTH),
         DataTable.Column("Holder", .choice(RulesetLanguage.HOLDERS), width: PipelinesPointsPanel.HOLDER_WIDTH),
         DataTable.Column("Sources (in order)", .text),
         DataTable.Column("Lowest", .text, width: PipelinesPointsPanel.NUMBER_WIDTH),
         DataTable.Column("Highest", .text, width: PipelinesPointsPanel.NUMBER_WIDTH),
         DataTable.Column("Users", width: PipelinesPointsPanel.USERS_WIDTH)]
      let table = DataTable(columns, names.map(cells), selected: point.flatMap { names.firstIndex(of: $0) },
                            select: { [weak self] in
                               self?.point = names[$0]
                               self?.refresh()
                            }, commit: { [weak self] in self?.set(names[$0], column: $1, $2) })
      let users = point.flatMap { try? PipelineEdits.point_users(project, $0) } ?? []

      let usage = point.map { users.isEmpty ? "Nothing uses \($0)." : "\($0) is used by: " +
                                                                     users.joined(separator: ", ") }

      return .column(
         .label(note, .muted),
         Node(.table(table)).with(key: Key.POINT_TABLE, fills: true),
         usage.map { .label($0, .muted) },
         .row(.button("Add point…") { [weak self] in self?.add_point() }
                 .with(tip: "Add a point (its id is the next one)"),
              .button("Remove point") { [weak self] in self?.remove_point() }
                 .with(tip: "Remove the selected point (refused while a step or handler uses it)",
                       enabled: point != nil)))
   }

   private func cells(_ name: String) -> [DataTable.Cell]
   {
      let values = (try? PipelineEdits.point(project, name)) ?? JsonObject()
      let users = (try? PipelineEdits.point_users(project, name)) ?? []
      let ends = values.array("range")?.items.map(\.words) ?? []
      let has_ends = ends.count > 1
      let sources = (values.array("sources")?.items ?? []).map(\.words)
      let tips = [PipelineEdits.RESERVED_POINTS.first { $0.0 == name }.map { "\($0): \($1)" }, nil,
                  "One of: \(PipelineEdits.POINT_SOURCES.joined(separator: ", "))", nil, nil,
                  users.isEmpty ? "Nothing uses this point" : users.joined(separator: "\n")]
      let texts = [name, values.has("holder") ? values["holder"].words : PipelineEdits.DEFAULT_HOLDER,
                   sources.joined(separator: PipelinesPointsPanel.SEPARATOR + " "), has_ends ? ends[0] : "",
                   has_ends ? ends[1] : "", String(users.count)]

      return zip(texts, tips).map { text, tip in
         var cell = DataTable.Cell(text)
         cell.tip = tip
         return cell
      }
   }

   // -- changes ------------------------------------------------------------------------------------------------------

   private func set(_ name: String, column: Int, _ text: String)
   {
      switch column
      {
         case Column.HOLDER:
            set(name, "holder", .string(text))

         case Column.SOURCES:
            let sources = text.components(separatedBy: PipelinesPointsPanel.SEPARATOR).map(\.trimmed)
            set(name, "sources", .strings(sources.filter { !$0.isEmpty }))

         default:
            set_range(name, column, text)
      }
   }

   private func set_range(_ name: String, _ column: Int, _ text: String)
   {
      var ends = [Column.LOWEST, Column.HIGHEST].map { cells(name)[$0].text }
      ends[column - Column.LOWEST] = text.trimmed

      guard !ends.contains("") else
      {
         say("A point's range needs both ends.")
         refresh()
         return
      }

      set(name, "range", .array(JsonArray(ends.map(PipelinesPointsPanel.limit))))
   }

   private func set(_ name: String, _ key: String, _ value: Json)
   {
      if (try? PipelineEdits.point(project, name))?[key] != value
      {
         change_ruleset("Point \(key)") { try PipelineEdits.set_point(project, name, key, value) }
      }
   }

   private func add_point()
   {
      guard let name = ask("Add point", "Name (lower-case):") else
      {
         return
      }

      if change_ruleset("Add point", { try PipelineEdits.add_point(project, name) })
      {
         point = name
         refresh()
      }
   }

   private func remove_point()
   {
      if let point
      {
         change_ruleset("Remove point") { try PipelineEdits.remove_point(project, point) }
      }
   }
}
