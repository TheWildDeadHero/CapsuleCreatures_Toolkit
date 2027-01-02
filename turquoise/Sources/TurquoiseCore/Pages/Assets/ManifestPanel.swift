/// The other manifests and text tables an asset manifest names, its languages, and a check of all of it together.
final class ManifestPanel: AssetPanel
{
   private static let SIDE_WIDTH = 320.0
   private static let LIST_WIDTH = 280.0
   private static let FILE_ENDINGS = ["json"]
   private static let NOT_SET = "(not set)"

   /// Missing keys shown for each language.
   private static let MISSING_SHOWN = 5

   private typealias List = (key: String, title: String, add: String)
   private static let LISTS: [List] = [(AssetTables.INCLUDES, "Includes (asset manifests)", "Add include"),
                                       (AssetTables.TABLES, "Text tables", "Add text table")]

   /// The language settings: their label, and what they do.
   private typealias Setting = (key: String, title: String, tip: String)
   private static let SETTINGS: [Setting] =
      [(AssetTables.LANGUAGE, "Build language", "The language a build takes; a key it lacks takes the fallback's text"),
       (AssetTables.FALLBACK, "Fallback language", "A key the build language lacks takes this language's text")]

   /// The picked entry of each list.
   private var picked: [String: String] = [:]

   private var result: (text: String, is_error: Bool)?

   // -- changing -----------------------------------------------------------------------------------------------------

   private func add(_ list: List)
   {
      let question = FileQuestion(list.add, ManifestPanel.FILE_ENDINGS, folder: project.folder)

      if let path = host.open_file(question)
      {
         change(list.add) { picked[list.key] = try AssetTables.add(project, list.key, path) }
      }
   }

   private func remove(_ list: List)
   {
      if let entry = picked[list.key]
      {
         change("Remove") { try AssetTables.remove(project, list.key, entry) }
      }
   }

   private func move(_ list: List, by step: Int)
   {
      if let entry = picked[list.key]
      {
         change("Move") { try AssetTables.move(project, list.key, entry, by: step) }
      }
   }

   private func set_language(_ setting: Setting, _ name: String)
   {
      let language = name == ManifestPanel.NOT_SET ? nil : name

      if language != AssetTables.language(project, setting.key)
      {
         change(setting.title) { try AssetTables.set_language(project, setting.key, language,
                                                              open: workspace.open_tables) }
      }
   }

   private func check()
   {
      do
      {
         let fit = try AssetCompiler.check(project.data, project.source, workspace.settings.game)
         result = ("Compiles: \(fit.assets) assets; \(fit.checked) authored texts checked against their box: " +
                   "\(fit.over) lines wider (\(fit.with_placeholders) lines with placeholders measured without them).",
                   false)
      }
      catch
      {
         result = ("Does not compile: \(words(for: error))", true)
      }

      refresh()
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   private func shown(_ list: List) -> Node
   {
      let entries = AssetTables.entries(project, list.key)
      let chosen = picked[list.key].flatMap { entries.contains($0) ? $0 : nil }
      let rows = EntryList(entries.map { ListEntry($0, $0) }, selected: chosen)
      { [weak self] in
         self?.picked[list.key] = $0
         self?.refresh()
      }

      return .group(list.title, .column(
         Node(.list(rows)).with(key: list.key, fills: true),
         .row(.button("Add...") { [weak self] in self?.add(list) }.with(key: "add \(list.key)"),
              .button("Remove") { [weak self] in self?.remove(list) }
                 .with(key: "remove \(list.key)", enabled: chosen != nil),
              .button("Up") { [weak self] in self?.move(list, by: -1) }
                 .with(key: "up \(list.key)", enabled: chosen != nil),
              .button("Down") { [weak self] in self?.move(list, by: 1) }
                 .with(key: "down \(list.key)", enabled: chosen != nil))))
   }

   /// The tables the manifest reaches, and the keys languages lack.
   private func reached() -> [String]
   {
      let tables = AssetTables.table_set(project)
      let listed = tables.count { $0.is_listed }
      let languages = tables.map(\.language).distinct()
      let counts = languages.map { language in
         "\(tables.count { $0.language == language }) \(language.isEmpty ? "?" : language)"
      }

      var lines = ["\(listed) tables listed, \(tables.count - listed) translations beside them: " +
                   (counts.isEmpty ? "none" : counts.joined(separator: ", "))]

      guard languages.count > 1 else
      {
         return lines
      }

      do
      {
         let open = try tables.map { (path: $0.path, data: try workspace.table($0.path).data) }
         let fallback = AssetTables.language(project, AssetTables.FALLBACK)

         for (language, keys) in AssetTables.missing_translations(open)
         {
            let filled = AssetTables.fallback_keys(open, language, fallback: fallback).count
            let note = filled > 0 ? " (\(filled) from the fallback \(fallback ?? ""))" : ""
            lines.append("\(language) lacks \(keys.count) keys\(note), e.g. " +
                         keys.prefix(ManifestPanel.MISSING_SHOWN).joined(separator: ", "))
         }
      }
      catch
      {
         lines.append(words(for: error))
      }

      return lines
   }

   private func languages() -> Node
   {
      let open = workspace.open_tables
      let known = AssetTables.languages(project, open: open)

      let rows = ManifestPanel.SETTINGS.map { setting in
         let chosen = AssetTables.language(project, setting.key)
         let names = [ManifestPanel.NOT_SET] + known + (chosen.map { known.contains($0) ? [] : [$0] } ?? [])
         return Node.choice(setting.title, names, chosen ?? ManifestPanel.NOT_SET)
         { [weak self] in
            self?.set_language(setting, $0)
         }.with(tip: setting.tip)
      }

      let problem = AssetTables.language_problem(project, open: open)
      let verdict = problem.map { "error: \($0)" } ??
         AssetTables.build_language(project, open: open).map { "A build takes \($0)." } ??
         "The tables name no language."
      return .group("Languages", .column(rows + [.label(verdict, problem == nil ? .normal : .error)]))
   }

   override func view() -> Node
   {
      let side = Node.column([languages()] + reached().map { .label($0) } + [
         .button("Check") { [weak self] in self?.check() }
            .with(tip: "Compile the whole manifest with the engine's rules (tables, fonts, includes) and fit its " +
                       "authored texts"),
         .label(result?.text ?? "Check compiles the whole manifest with the engine's rules.",
                result?.is_error == true ? .error : .normal)])

      return .split(is_horizontal: true, shown(ManifestPanel.LISTS[0]).with(width: ManifestPanel.LIST_WIDTH),
                    shown(ManifestPanel.LISTS[1]).with(fills: true),
                    .scroll(side).with(width: ManifestPanel.SIDE_WIDTH)).with(fills: true)
   }
}
