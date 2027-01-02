/// What the game's saves hold, and the shapes its releases had: a release's saves are carried over to later versions
/// only when their shape was recorded.
final class SaveShapesPanel: ProjectPanel
{
   static let NOW = "shapes"
   static let OLDER = "older shapes"

   private static let TITLE = "Save shapes"
   private static let SCRIPTS = "scripts"
   private static let HELP = "Record the shapes before a release: saves made with it then keep their flags, variables and " +
                             "names in later versions, whatever is added or taken out."

   private var shapes: SaveShapes?
   private var problem: String?

   /// The scripts manifest: flags, variables and names are declared in its scripts.
   private var manifest: String? { game.document.data.text(SaveShapesPanel.SCRIPTS).map { Files.join(game.folder, $0) } }

   /// The scripts may have changed. They are read when the tab is shown: that compiles them.
   override func appear() { (shapes, problem) = (nil, nil) }

   private func read_shapes()
   {
      guard let manifest else
      {
         problem = "This game has no scripts, so its saves hold no flags, variables or names."
         return
      }

      do
      {
         shapes = try SaveShapes(manifest, engine: game.engine)
      }
      catch
      {
         problem = words(for: error)
      }
   }

   private func record()
   {
      attempt(SaveShapesPanel.TITLE)
      {
         if let shapes
         {
            say("Recorded \(try shapes.record()) shape(s) in \(Files.name(of: shapes.path))")
         }

         appear()
      }
   }

   private static func table(_ key: String, _ columns: [String], _ rows: [[DataTable.Cell]]) -> Node
   {
      return Node(.table(DataTable(columns.map { DataTable.Column($0) }, rows))).with(key: key, fills: true)
   }

   override func view() -> Node
   {
      if shapes == nil, problem == nil
      {
         read_shapes()
      }

      guard let shapes else
      {
         return .column(.label(SaveShapesPanel.TITLE, .heading), problem.map { .label($0, .warning) })
      }

      let now = shapes.rows.map { row in
         [DataTable.Cell(row.bank), DataTable.Cell(String(row.entries)), DataTable.Cell(String(row.bytes)),
          DataTable.Cell(SaveShapes.shown(row.hash)),
          row.is_recorded ? DataTable.Cell("yes") : DataTable.Cell("not yet", .warning)]
      }
      let older = shapes.older.map { shape in
         [shape.bank, SaveShapes.shown(shape.hash), String(shape.kept), String(shape.dropped)].map { DataTable.Cell($0) }
      }
      let is_open = shapes.rows.contains { !$0.is_recorded }
      return .column(
         .label(SaveShapesPanel.HELP),
         .group("Saves of the game as it is now", SaveShapesPanel.table(
            SaveShapesPanel.NOW, ["Values", "How many", "Bytes", "Shape", "Recorded"], now)).with(fills: true),
         .group("Shapes of earlier releases", SaveShapesPanel.table(
            SaveShapesPanel.OLDER, ["Values", "Shape", "Kept", "Dropped"], older)).with(fills: true),
         .row(.button("Record these shapes") { [weak self] in self?.record() }
                 .with(tip: "Writes them to \(shapes.path)", enabled: is_open)))
   }
}
