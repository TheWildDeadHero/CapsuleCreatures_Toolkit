/// The data the game's plugins keep on its records: a form made from what each plugin declares, with its checks,
/// previews and files.
final class PluginDataPanel: PluginPanel
{
   static let RECORDS = "records"
   static let PREVIEW = "preview"

   private static let RECORDS_WIDTH = 260.0
   private static let FILES_WIDTH = 280.0
   private static let TITLE = "Plugin data"

   /// Marks a record with the plugin's data.
   private static let HAS_DATA = "● "
   private static let NO_DATA = "   "

   /// How the plugins' program marks what stops a build.
   private static let ERROR = "error"
   private static let CELL_RANGE = -4096...4096

   private var plugin_id: String?
   private var point: AttachPoint?
   private var name: String?

   /// The cell chooser: its map and place.
   private var map: String?
   private var cell = (x: 0, y: 0)

   private var preview_id: String?
   private var format_id: String?

   private let checked = KeptAnswer()
   private let shown = KeptAnswer()

   /// The names references may have, by their kinds.
   private var names: [String: KeptAnswer] = [:]

   /// The map in front on the World page: cells are chosen on it first.
   var map_in_front: () -> String? = { nil }

   // -- what is chosen -----------------------------------------------------------------------------------------------

   private var connector: PluginRegistry.Connector?
   {
      let all = plugins.registry.connectors
      return all.first { $0.id == plugin_id } ?? all.first
   }

   private func point(of connector: PluginRegistry.Connector) -> AttachPoint?
   {
      return connector.points.first { $0.point == point }?.point ?? connector.points.first?.point
   }

   override var document: Document?
   {
      guard let connector, let point = point(of: connector), let name = name(connector, point) else
      {
         return nil
      }

      return try? plugins.data.document(plugins.data.target(point, name))
   }

   /// The maps cells can be chosen on, and the one that is.
   private func maps() -> (names: [String], chosen: String?)
   {
      let names = (try? plugins.data.targets(.cell).map(\.name)) ?? []
      let wanted = map ?? map_in_front()
      return (names, names.first { $0 == wanted } ?? names.first)
   }

   /// The records to choose from, and which of them have data.
   private func records(_ connector: PluginRegistry.Connector, _ point: AttachPoint) throws
      -> (names: [String], with_data: Set<String>)
   {
      let with_data = try plugins.data.records(connector.id, point)

      guard point == .cell else
      {
         return (try plugins.data.targets(point).map(\.name), Set(with_data))
      }

      // A map's cells are its data's; one chosen by its place is added.
      let prefix = "\(maps().chosen ?? "")@"
      var names = with_data.filter { $0.hasPrefix(prefix) }

      if let name, name.hasPrefix(prefix), !names.contains(name)
      {
         names.append(name)
      }

      return (names, Set(with_data))
   }

   private func name(_ connector: PluginRegistry.Connector, _ point: AttachPoint) -> String?
   {
      let names = (try? records(connector, point).names) ?? []
      return names.first { $0 == name } ?? names.first
   }

   /// Shows a record.
   func choose(_ plugin: String, _ point: AttachPoint, _ name: String)
   {
      (plugin_id, self.point, self.name) = (plugin, point, name)

      if point == .cell, let place = try? BlockTarget.parse_cell(name)
      {
         (map, cell) = (place.map, (place.cell.x, place.cell.y))
      }

      refresh()
   }

   // -- changes ------------------------------------------------------------------------------------------------------

   private func set(_ plugin: String, _ point: AttachPoint, _ name: String, _ block: Json)
   {
      attempt(PluginDataPanel.TITLE) { try plugins.data.set(plugin, point, name, block) }
   }

   private func format(_ connector: PluginRegistry.Connector) -> PluginRegistry.Format?
   {
      let all = plugins.registry.formats.filter { $0.plugin == connector.id }
      return all.first { $0.id == format_id } ?? all.first
   }

   private func question(_ title: String, _ format: PluginRegistry.Format, name: String? = nil) -> FileQuestion
   {
      return FileQuestion("\(title) \(format.title)", [String(format.suffix.drop { $0 == "." })], name: name)
   }

   private func export(_ format: PluginRegistry.Format)
   {
      guard let path = host.save_file(question("Export", format,
                                               name: Files.name(of: format.plugin) + format.suffix)) else
      {
         return
      }

      attempt("Export")
      {
         let text = try plugins.ask_now(plugins.question("export", [("id", .string(format.id))])).text ?? ""
         try Files.write(path, Array(text.utf8))
         say("Exported \(Files.name(of: path))")
      }
   }

   private func read_import(_ format: PluginRegistry.Format)
   {
      guard let path = host.open_file(question("Import", format)) else
      {
         return
      }

      attempt("Import")
      {
         let asked = plugins.question("import", [("id", .string(format.id)), ("text", .string(try Files.text(path)))])
         let changes = try (plugins.ask_now(asked).array?.arrays ?? []).map { change -> PluginData.Change in
            (try AttachPoint.named(change[0].text ?? ""), change[1].text ?? "", change[2])
         }
         let changed = try plugins.data.apply(format.plugin, changes, "Import \(Files.name(of: path))").count
         say("Imported \(Files.name(of: path)): \(changed) record(s) changed")
      }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   override func view() -> Node
   {
      if let waiting_view
      {
         return waiting_view
      }

      guard let connector, let point = point(of: connector) else
      {
         let problem = plugins.registry.connector_problem
         return .column(.label("No plugin with a connector is loaded", .heading),
                        problem.map { .label($0, .error) }
                           ?? .label("Only plugins that declare data for the game's records are shown here."))
      }

      do
      {
         let (names, with_data) = try records(connector, point)
         let name = names.first { $0 == self.name } ?? names.first
         let block = try name.map { try plugins.data.get(connector.id, point, $0) } ?? .null
         let left = side(connector, point, names, with_data, name, has_data: !block.is_null)
         return .split(is_horizontal: true,
                       left.with(width: PluginDataPanel.RECORDS_WIDTH),
                       try form(connector, point, name, block).with(fills: true),
                       files(connector, point, name, block).with(width: PluginDataPanel.FILES_WIDTH))
      }
      catch
      {
         return .column(.label("The game's records cannot be read", .heading), .label(words(for: error), .error))
      }
   }

   private func side(_ connector: PluginRegistry.Connector, _ point: AttachPoint, _ names: [String],
                     _ with_data: Set<String>, _ name: String?, has_data: Bool) -> Node
   {
      let all = plugins.registry.connectors
      let entries = names.map { name in
         ListEntry(name, (with_data.contains(name) ? PluginDataPanel.HAS_DATA : PluginDataPanel.NO_DATA) + name)
      }
      let list = EntryList(entries, selected: name) { [weak self] in
         self?.name = $0
         self?.refresh()
      }

      return .column(
         .choice("Plugin", all.map(\.title), connector.title) { [weak self] title in
            self?.plugin_id = all.first { $0.title == title }?.id
            self?.name = nil
            self?.refresh()
         }.with(tip: connector.id),
         .choice("Data on", connector.points.map(\.point.rawValue), point.rawValue) { [weak self] in
            self?.point = AttachPoint(rawValue: $0)
            self?.name = nil
            self?.refresh()
         }.with(tip: "Where the plugin's data goes: \(point.place)"),
         point == .cell ? cell_chooser() : nil,
         Node(.list(list)).with(key: PluginDataPanel.RECORDS,
                                tip: "\(PluginDataPanel.HAS_DATA.trimmed): the record has the plugin's data",
                                      fills: true),
         .row(.button("Add data") { [weak self] in
                 guard let name, let field = try? connector.field(point) else
                 {
                    return
                 }

                 self?.set(connector.id, point, name, .object(field.new_block()))
              }.with(tip: "Give the record the plugin's data", enabled: name != nil && !has_data),
              .button("Remove data") { [weak self] in name.map { self?.set(connector.id, point, $0, .null) } }
                 .with(enabled: has_data)))
   }

   private func cell_chooser() -> Node
   {
      let (names, chosen) = maps()

      return .column(
         .choice("Map", names, chosen) { [weak self] in
            self?.map = $0
            self?.name = nil
            self?.refresh()
         },
         .row(.number("Column", cell.x, PluginDataPanel.CELL_RANGE) { [weak self] in self?.choose_cell(x: $0) },
              .number("Row", cell.y, PluginDataPanel.CELL_RANGE) { [weak self] in self?.choose_cell(y: $0) }))
   }

   /// Shows a cell's data, or that it has none yet.
   private func choose_cell(x: Int? = nil, y: Int? = nil)
   {
      cell = (x ?? cell.x, y ?? cell.y)
      name = "\(maps().chosen ?? "")@\(cell.x),\(cell.y)"
      refresh()
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   private func form(_ connector: PluginRegistry.Connector, _ point: AttachPoint, _ name: String?, _ block: Json) throws
      -> Node
   {
      guard let name else
      {
         return .column(.label("There is no \(point.rawValue) to give data to", .heading))
      }

      let field = try connector.field(point)
      let has_data = !block.is_null
      let shown = field.complete(block.object ?? field.new_block())
      let form = FieldForm(names: { [weak self] in self?.names(of: $0) ?? [] })
      { [weak self] key, value in
         guard let self else
         {
            return
         }

         // The form shows what is left out too; only what is changed is written.
         let changed = (block.object ?? JsonObject()).copy()
         changed[key] = value
         set(connector.id, point, name, .object(changed))
      }
      let problems = has_data ? try problems(connector, point, name, block) : []

      let fields = !has_data ? FieldForm.preview(field, shown)
         : form.view(field, shown) { [weak self] in self?.host.tell(PluginDataPanel.TITLE, $0) }
      let is_wrong = problems.contains { $0.hasPrefix(PluginDataPanel.ERROR) }
      let good = has_data ? (checked.is_waiting ? "Checking..." : "No problems") : ""

      return .column(
         .label("\(point.rawValue) \(name)" + (has_data ? "" : " has no data yet"), .heading),
         .scroll(fields).with(fills: true),
         problems.isEmpty ? .label(good, .muted)
            : .label(problems.joined(separator: "\n"), is_wrong ? .error : .warning))
   }

   /// What is wrong with a record's data: by its fields, then by the plugin's own checks.
   private func problems(_ connector: PluginRegistry.Connector, _ point: AttachPoint, _ name: String,
                         _ block: Json) throws
      -> [String]
   {
      let own = try plugins.data.problems(connector.id, point, block)

      guard own.isEmpty else
      {
         return own.map { "\(PluginDataPanel.ERROR): \($0)" }
      }

      switch checked.get(plugins.edits, plugins, { plugins.question("check") })
      {
         case .success(let found):
            return (found.array?.objects ?? []).filter {
               $0.text("plugin") == connector.id && $0.text("point") == point.rawValue && $0.text("name") == name
            }.map { "\($0.text("severity") ?? ""): \($0.text("message") ?? "")" }

         case .failure(let error):
            return ["\(PluginDataPanel.ERROR): \(words(for: error))"]

         case nil:
            return []
      }
   }

   /// The names a reference can have. The battle data's are read by the engine, which follows all its files.
   private func names(of kind: String) -> [String]
   {
      if let own = try? plugins.data.names(kind)
      {
         return own
      }

      let kept = names[kind] ?? KeptAnswer()
      names[kind] = kept
      let answer = kept.get(plugins.edits, plugins) { plugins.question("names", [("kind", .string(kind))]) }
      return (try? answer?.get())?.array?.texts ?? []
   }

   // -- previews and files -------------------------------------------------------------------------------------------

   private func files(_ connector: PluginRegistry.Connector, _ point: AttachPoint, _ name: String?,
                      _ block: Json) -> Node
   {
      let previews = plugins.registry.previews.filter { $0.plugin == connector.id }
      let formats = plugins.registry.formats.filter { $0.plugin == connector.id }
      let preview = previews.first { $0.id == preview_id } ?? previews.first
      let format = format(connector)

      return .column(
         .group("Preview", .column(
            preview.map { preview in
               .choice("Preview", previews.map(\.title), preview.title) { [weak self] title in
                  self?.preview_id = previews.first { $0.title == title }?.id
                  self?.refresh()
               }
            },
            PluginPanel.reading(PluginDataPanel.PREVIEW, preview_text(preview, connector, point, name, block))))
            .with(fills: true),
         .group("Files", format.map { format in
            .column(
               .choice("Format", formats.map(\.shown), format.shown) { [weak self] shown in
                  self?.format_id = formats.first { $0.shown == shown }?.id
                  self?.refresh()
               },
               .row(.button("Import...") { [weak self] in self?.read_import(format) }
                       .with(tip: "Read a file into the plugin's data, as one step", enabled: format.imports),
                    .button("Export...") { [weak self] in self?.export(format) }
                       .with(tip: "Write the plugin's data to a file", enabled: format.exports)))
         } ?? .label("The plugin has no file format", .muted)))
   }

   private func preview_text(_ preview: PluginRegistry.Preview?, _ connector: PluginRegistry.Connector,
                             _ point: AttachPoint, _ name: String?, _ block: Json) -> String
   {
      guard let preview else
      {
         return "The plugin has no preview"
      }

      guard preview.points.isEmpty || preview.points.contains(point.rawValue) else
      {
         return "\(preview.title) does not show \(point.rawValue) records"
      }

      guard let name, let field = try? connector.field(point) else
      {
         return ""
      }

      let key = [preview.id, point.rawValue, name, plugins.edits].joined(separator: "\n")
      let answer = shown.get(key, plugins)
      {
         plugins.question("preview", [
            ("id", .string(preview.id)), ("point", .string(point.rawValue)), ("name", .string(name)),
            ("block", block.is_null ? .object(field.new_block()) : block)])
      }

      switch answer
      {
         case .success(let text):
            return text.text ?? ""

         case .failure(let error):
            return words(for: error)

         case nil:
            return ""
      }
   }
}
