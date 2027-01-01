/// How much of the GBA's memory the game takes, and the settings of the link that check it.
final class GbaMemoryPanel: ProjectPanel
{
   /// The key of the table of programs.
   static let PROGRAMS = "programs"

   private static let COLUMNS = ["Program", "EWRAM used", "EWRAM free", "IWRAM code + data", "Stack", "Reserve", "Fits"]
   private static let NUMBER_WIDTH = 130.0
   private static let LOGS = ["log", "txt"]

   private var reports: [MemoryReport] = []
   private var notes: [String] = []
   private var picked = 0

   private var folder: BuildFolder { BuildFolder(game.build_folder, engine: game.engine) }

   private func use(_ path: String)
   {
      game.build_folder = path
      show([], [])
   }

   private func show(_ reports: [MemoryReport], _ notes: [String])
   {
      (self.reports, self.notes, picked) = (reports, notes, 0)
      refresh()
   }

   // -- the settings of the link -------------------------------------------------------------------------------------

   /// The screen arena the game asks for.
   private var own_arena: Int?
   {
      return try? BuildSettingEdits.rows(game.document).first { $0.setting.key == BuildSettings.ARENA }?.value
   }

   private func set(_ name: String, _ value: String)
   {
      attempt("Link settings")
      {
         try folder.set(name, value)
         say("\(name) = \(value.isEmpty ? "(default)" : value) in \(Files.name(of: folder.path)) " +
             "(read at the next build)")
      }
   }

   private func link_settings() -> Node
   {
      let found = Result { try folder.settings() }
      let settings = try? found.get()
      let arena = BuildSettings.setting(BuildSettings.ARENA)?.range ?? 0...0
      let override = settings?.arena
      var lines = [own_arena.map { "This game's screen arena: \($0) B (screen_arena_bytes, the Build settings tab)." }
                   ?? "The game's screen arena setting cannot be read."]

      if let override
      {
         lines.append("The folder's \(BuildFolder.ARENA) = \(override) B overrides it.")
      }

      if settings?.is_gba == false
      {
         lines.append("This folder does not configure a GBA build: the settings apply to GBA links only.")
      }

      if case .failure(let error) = found, !game.build_folder.isEmpty
      {
         lines.append(words(for: error))
      }

      return .group("Link settings of the build folder, read at the next build", .column(
         .check("Fail the link when the program does not fit", settings?.has_checks ?? true)
         {
            [weak self] in self?.set(BuildFolder.CHECKS, $0 ? "ON" : "OFF")
         }.with(tip: "\(BuildFolder.CHECKS). Off only to measure a program that does not fit; " +
                     "never for a ROM that runs",
                enabled: settings != nil),
         .row(.number("Bytes kept free for the stack", settings?.reserve ?? 0, BuildFolder.RESERVES)
         {
            [weak self] in self?.set(BuildFolder.RESERVE, String($0))
         }.with(tip: BuildFolder.RESERVE, enabled: settings != nil)),
         .row(.check("Override every game's screen arena in this folder", override != nil)
              { [weak self] in
                 self?.set(BuildFolder.ARENA, $0 ? String(self?.own_arena ?? arena.lowerBound) : "")
              }.with(tip: BuildFolder.ARENA, enabled: settings != nil),
              .number("Bytes", override ?? own_arena ?? arena.lowerBound, arena)
              {
                 [weak self] in self?.set(BuildFolder.ARENA, String($0))
              }.with(enabled: override != nil)),
         .label(lines.joined(separator: " "), .muted)))
   }

   // -- the reports --------------------------------------------------------------------------------------------------

   private func read_programs()
   {
      do
      {
         let (reports, errors) = try MemoryReports.read(folder)
         let missing = reports.isEmpty && errors.isEmpty ? ["no linked GBA program (*.elf) in \(folder.path)"] : errors
         show(reports, missing.map { "not read: \($0)" })
      }
      catch
      {
         show([], [words(for: error)])
      }
   }

   private func open_log()
   {
      guard let path = host.open_file(FileQuestion("Build log", GbaMemoryPanel.LOGS)) else
      {
         return
      }

      attempt("Build log")
      {
         let (reports, failures) = MemoryReports.parse(try Files.text(path))
         show(reports, reports.isEmpty && failures.isEmpty ? ["\(Files.name(of: path)) has no GBA memory report lines"]
                                                           : failures.map { "link failed: \($0)" })
      }
   }

   private var remarks: [String]
   {
      guard reports.indices.contains(picked) else
      {
         return notes
      }

      let arena = (try? folder.settings())?.arena ?? own_arena ?? 0
      return reports[picked].problems + notes + (arena > 0 ? [reports[picked].arena_share(arena)] : [])
   }

   private func table() -> Node
   {
      let rows = reports.map { report in
         [report.name, "\(report.ewram_used) of \(report.ewram_bytes)", String(report.ewram_free),
          "\(report.iwram_used) of \(report.iwram_bytes)", String(report.stack), String(report.reserve)]
            .map { DataTable.Cell($0) } + [report.fits ? DataTable.Cell("yes") : DataTable.Cell("NO", .error)]
      }
      let columns = GbaMemoryPanel.COLUMNS.enumerated().map {
         DataTable.Column($1, width: $0 == 0 ? nil : GbaMemoryPanel.NUMBER_WIDTH)
      }

      return Node(.table(DataTable(columns, rows, selected: reports.isEmpty ? nil : picked, select: { [weak self] in
         self?.picked = $0
         self?.refresh()
      }))).with(key: GbaMemoryPanel.PROGRAMS, fills: true)
   }

   override func view() -> Node
   {
      return .column(
         build_folder_row { [weak self] in self?.use($0) },
         link_settings(),
         .group("Memory report, as the engine prints it after each GBA link", .column(
            .row(.button("Read the folder's programs") { [weak self] in self?.read_programs() }
                    .with(tip: "Each linked GBA program of the folder; no build is needed",
                          enabled: !game.build_folder.isEmpty),
                 .button("Open build log...") { [weak self] in self?.open_log() }
                    .with(tip: "A saved build's output: its report lines and any link failure")),
            table(),
            .column(remarks.map { .label($0) }))).with(fills: true)).with(fills: true)
   }
}
