/// What the window shows while no game is open: how to start, and the games opened last.
final class StartPanel: Panel
{
   /// The key of the list of recent projects.
   static let RECENT = "recent projects"
   static let SKIP = "Continue without a project"

   private static let LIST_HEIGHT = 260.0
   private static let TEXT = "Open a game's project manifest (its reference/project.json): its world, scripts and " +
                             "the other files it names open on their pages. A new game, " +
                             "or a copy of a sample, opens the same way."
   private static let EMPTY = "Nothing opened yet: files you open or create are listed here"

   private unowned let studio: Studio
   private var chosen: String?

   init(_ studio: Studio)
   {
      self.studio = studio
      super.init()
   }

   override func view() -> Node
   {
      let files = studio.settings.recent_files

      return .scroll(.column(
         .label(Studio.NAME, .heading),
         .label(StartPanel.TEXT),
         .row(.button("Open project...", is_primary: true) { [weak studio] in studio?.choose_game() },
              .button("New game...") { [weak studio] in studio?.new_game() },
              .button("Open a sample...") { [weak studio] in studio?.open_sample() }),
         .button(StartPanel.SKIP) { [weak studio] in studio?.skip_start() }.with(
            tip: "Shows the pages now; open something later from the menu"),
         .label("Recent projects", .heading),
         files.isEmpty ? .label(StartPanel.EMPTY, .muted) : recent(files))).with(fills: true)
   }

   private func recent(_ files: [String]) -> Node
   {
      let entries = files.map { ListEntry($0, Studio.shown_name(of: $0), detail: $0, tip: $0) }
      let list = EntryList(entries, selected: chosen, activate: { [weak studio] in studio?.open_game($0) })
      { [weak self] in
         self?.chosen = $0
         self?.refresh()
      }
      return .column(
         Node(.list(list)).with(key: StartPanel.RECENT, height: StartPanel.LIST_HEIGHT),
         .row(.button("Open selected") { [weak self] in
                 if let self, let chosen
                 {
                    studio.open_game(chosen)
                 }
              }.with(enabled: chosen != nil),
              .button("Clear the list")
              { [weak self] in
                 self?.studio.settings.forget_files()
                 self?.refresh()
              }))
   }
}
