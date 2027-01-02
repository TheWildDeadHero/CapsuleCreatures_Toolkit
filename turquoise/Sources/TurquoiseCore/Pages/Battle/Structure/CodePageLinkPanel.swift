/// The game's code page: which one its texts use and the characters it lacks. The page itself belongs to the
/// project, where it is edited.
final class CodePageLinkPanel: BattlePanel
{
   /// The words of the page's buttons.
   enum Label
   {
      static let OPEN = "Open the code page"
      static let CHECK = "Check again"
   }

   /// Most missing characters that are named here; the code page lists them all, with where they are used.
   private static let MISSING_SHOWN = 40

   /// The engine inside the application, for a game without one of its own.
   var shipped_engine: String?

   /// Shows the project's code page.
   var open_code_page: () -> Void = {}

   /// What the last check found.
   private struct Found
   {
      var summary: String
      var missing = ""
      var is_complete = true
      var has_game = true
   }

   private var found: Found?

   override var id: String { "text" }
   override var title: String { "Text" }
   override var group: BattleGroup { .structure }
   override var is_editing: Bool { false }

   override func appear() { found = check() }

   override func view() -> Node
   {
      let shown = found ?? check()
      found = shown

      return .column(
         .label("Every text of the game is encoded with its code page: one 8-bit code per character of its " +
                "language. The page belongs to the project; it is edited on the project's Code page."),
         .label(shown.summary),
         .label(shown.missing, shown.is_complete ? .normal : .error),
         .row(.button(Label.OPEN) { [weak self] in self?.open_code_page() }.with(enabled: shown.has_game),
              .button(Label.CHECK) { [weak self] in
                 self?.found = self?.check()
                 self?.refresh()
              }))
   }

   /// Reads the saved game again.
   private func check() -> Found
   {
      guard let path = ProjectManifest.find(for: project.battle.path),
            let game = try? Document.open(path, schema: GameFile.PROJECT_SCHEMA) else
      {
         return Found(summary: "This battle data is not inside a game (no reference/project.json in its folder or " +
                               "above it): its texts use the engine's default code page.", has_game: false)
      }

      do
      {
         let engine = try EngineFolder.find(for: path, shipped: shipped_engine)
         let language = try GameCodePage.language(game)
         let file = try GameCodePage.path(game)
         let page = try file.map { try CodePage(JsonText.load($0), Files.name(of: $0)) }
                    ?? GameCodePage.engine_page(engine)
         let missing = try GameCodePage.missing(game, page, engine: engine).keys

         let given = game.data.text("name") ?? ""
         let name = given.isEmpty ? Files.name(of: ProjectManifest.game_folder(path)) : given
         let place = file.map { Files.name(of: $0) } ?? "the engine's default page"
         let summary = "Game: \(name). Language: \(language ?? "none named (ASCII)"). Code page: \(place)."
         return Found(summary: summary, missing: CodePageLinkPanel.text(missing), is_complete: missing.isEmpty)
      }
      catch
      {
         return Found(summary: "The project's code page cannot be read: \(words(for: error))")
      }
   }

   private static func text(_ missing: [String]) -> String
   {
      guard !missing.isEmpty else
      {
         return "Every character the game's saved texts use has a code."
      }

      let shown = missing.prefix(MISSING_SHOWN).joined(separator: " ") + (missing.count > MISSING_SHOWN ? " …" : "")
      return "\(missing.count) character(s) the game's saved texts use have no code: \(shown)"
   }
}
