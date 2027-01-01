/// What the plugins find wrong in the game: the build's checks of their data, and their own checks of the world.
final class PluginChecksPanel: PluginPanel
{
   static let PROBLEMS = "problems"

   private struct Finding
   {
      let severity: String
      let plugin: String
      let message: String

      /// The map it is about, or nil.
      let map: String?
   }

   /// How bad a finding is, as the plugins' program says it.
   private static let ERROR = "error"
   private static let WARNING = "warning"

   /// Widths of the columns of the problems.
   private static let KIND_WIDTH: Double = 80
   private static let MAP_WIDTH: Double = 120
   private static let PLUGIN_WIDTH: Double = 180

   private let data = KeptAnswer()
   private let world = KeptAnswer()

   /// Shows a map on the World page.
   var show_map: (String) -> Void = { _ in }

   /// The map of the record a problem is about, or nil.
   private static func map(_ problem: JsonObject) -> String?
   {
      let name = problem.text("name") ?? ""

      switch problem.text("point").flatMap(AttachPoint.init)
      {
         case .map:
            return name

         case .layer:
            return name.split(separator: "/").first.map(String.init)

         case .cell:
            return name.split(separator: "@").first.map(String.init)

         default:
            return nil
      }
   }

   private static func finding(_ data: JsonObject) -> Finding
   {
      return Finding(severity: data.text("severity") ?? "", plugin: data.text("plugin") ?? "",
                     message: data.text("message") ?? "", map: data.text("map") ?? map(data))
   }

   private func read(_ answer: Result<Json, Error>?) -> [Finding]
   {
      switch answer
      {
         case .success(let found):
            return (found.array?.objects ?? []).map(PluginChecksPanel.finding)

         case .failure(let error):
            return [Finding(severity: PluginChecksPanel.ERROR, plugin: "", message: words(for: error), map: nil)]

         case nil:
            return []
      }
   }

   private var findings: [Finding]
   {
      let project = plugins.document
      var found: [Finding] = []

      if !plugins.registry.connectors.isEmpty
      {
         found += read(data.get(plugins.edits, plugins) { plugins.question("check") })
      }

      if plugins.registry.has_checks, let relative = project.data.text("maps")
      {
         let path = Files.join(ProjectManifest.game_folder(project.path), relative)
         found += read(world.get(plugins.edits, plugins) { plugins.question("validate", [("world", .string(path))]) })
      }

      return found
   }

   private func check_again()
   {
      data.forget()
      world.forget()
      refresh()
   }

   override func view() -> Node
   {
      if let waiting_view
      {
         return waiting_view
      }

      let findings = findings
      let columns = [DataTable.Column("Kind", width: PluginChecksPanel.KIND_WIDTH), DataTable.Column("Problem"),
                     DataTable.Column("Map", width: PluginChecksPanel.MAP_WIDTH),
                     DataTable.Column("Plugin", width: PluginChecksPanel.PLUGIN_WIDTH)]
      let rows = findings.map { finding -> [DataTable.Cell] in
         let style: TextStyle = finding.severity == PluginChecksPanel.ERROR ? .error
            : finding.severity == PluginChecksPanel.WARNING ? .warning : .normal
         return [DataTable.Cell(finding.severity, style), DataTable.Cell(finding.message),
                 DataTable.Cell(finding.map ?? ""),
                 DataTable.Cell(finding.plugin)]
      }
      let has_checks = plugins.registry.has_checks || !plugins.registry.connectors.isEmpty
      let state = !has_checks ? "No plugin of this game checks anything"
         : data.is_waiting || world.is_waiting ? "Checking..."
         : findings.isEmpty ? "No problems" : "\(findings.count) found; double-click one to see its map"
      let table = DataTable(columns, rows, activate: { [weak self] in findings[$0].map.map { self?.show_map($0) } })
      return .column(
         .row(.label(state).with(fills: true),
              .button("Check again") { [weak self] in self?.check_again() }.with(enabled: has_checks)),
         Node(.table(table)).with(key: PluginChecksPanel.PROBLEMS, fills: true))
   }
}
