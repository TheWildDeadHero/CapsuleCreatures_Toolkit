/// Opening, making and closing games.
extension Studio
{
   /// The program's name.
   public static let NAME = "CapsuleCreatures Studio"

   private static let OPEN = "Open project"
   private static let UPGRADE = "Upgrade game"
   private static let UNSAVED = "Save the changes to this game?"

   /// The folder a project manifest is in, inside a game.
   private static let REFERENCE = "reference"

   /// A name for a file in a list: every game's file has the same, so its folder's.
   static func shown_name(of path: String) -> String
   {
      let folder = Files.folder(of: path)
      return Files.name(of: Files.name(of: folder) == REFERENCE ? Files.folder(of: folder) : folder)
   }

   /// The window's title: the game and the page in front.
   public var window_title: String
   {
      guard file != nil || is_start_skipped else
      {
         return Studio.NAME
      }

      let names = [game_name ?? file.map(Files.name(of:)), page.title, Studio.NAME]
      return names.compactMap { $0 }.joined(separator: " - ")
   }

   /// What the page list says about a page: its file, inside the game or with its whole path.
   public func shown_file(of page: StudioPage) -> String
   {
      guard let path = page.file else
      {
         return "nothing open"
      }

      let game = project.file.map(ProjectManifest.game_folder)
      return game.flatMap { PlainPath.is_inside(path, $0) ? Files.relative(path, to: $0) : nil } ?? path
   }

   /// Shows the pages although no game is open.
   func skip_start()
   {
      is_start_skipped = true
      on_change()
   }

   // -- closing ------------------------------------------------------------------------------------------------------

   /// Asks about unsaved changes, showing the first page that has some.
   /// - Returns: whether to go on.
   public func settle_changes() -> Bool
   {
      guard dirty else
      {
         return true
      }

      if !page.dirty, let changed = pages.first(where: \.dirty)
      {
         show_page(changed.id)
      }

      switch host.ask_to_save(Studio.UNSAVED)
      {
         case .save:
            do
            {
               try save_all()
               return true
            }
            catch
            {
               host.tell("Save", words(for: error))
               return false
            }

         case .discard:
            return true

         case .cancel:
            return false
      }
   }

   /// Asks what has to be asked before the window closes, and stops the build or the game it started, and a
   /// battle's test run.
   /// - Returns: whether it may close.
   public func can_close() -> Bool
   {
      guard settle_changes() else
      {
         return false
      }

      build.stop()
      battle.stop()
      return true
   }

   // -- opening ------------------------------------------------------------------------------------------------------

   /// Asks for a game, or a world or scripts file, and opens it.
   public func choose_game()
   {
      let question = FileQuestion("Open a game (reference/project.json), a world (world.json) " +
                                  "or scripts (scripts.json)",
                                  ["json"])

      if let path = host.open_file(question)
      {
         open_game(path)
      }
   }

   /// Opens a game and tells what of it did not open. One made with an older release is upgraded first.
   /// - Parameter is_settled: whether unsaved changes were asked about already.
   /// - Returns: whether it opened.
   @discardableResult
   public func open_game(_ path: String, is_settled: Bool = false) -> Bool
   {
      guard is_settled || settle_changes(), upgrade(path) else
      {
         return false
      }

      var problems: [String] = []

      do
      {
         problems = try open(path)
      }
      catch
      {
         host.tell(Studio.OPEN, "\(path): \(words(for: error))")
         return false
      }

      if !problems.isEmpty
      {
         host.tell(Studio.OPEN, "Some of the game's files are not open:\n\n" + problems.joined(separator: "\n"))
      }

      return true
   }

   /// Offers to upgrade a game made with an older release.
   /// - Returns: whether it can be opened.
   private func upgrade(_ path: String) -> Bool
   {
      let is_game = (try? JsonText.load(path))?.text("schema") == GameFile.PROJECT_SCHEMA

      guard is_game, let engine = try? EngineFolder.find(for: path, shipped: engine) else
      {
         return true
      }

      do
      {
         let plan = try GameUpgrade.plan(path, engine: engine)

         guard plan.refused.isEmpty else
         {
            host.tell(Studio.UPGRADE, "This game has files that cannot be upgraded to this release; nothing was " +
                                      "changed:\n\n" + GameUpgrade.shown(plan.refused))
            return false
         }

         guard plan.count > 0 else
         {
            return true
         }

         guard host.confirm(Studio.UPGRADE, plan.question, action: "Upgrade") else
         {
            return false
         }

         let originals = try plan.apply().map { "; originals in \($0)" } ?? ""
         on_status("\(Studio.UPGRADE): \(plan.count) file(s) upgraded\(originals)")
         return true
      }
      catch
      {
         host.tell(Studio.UPGRADE, "The upgrade failed: \(words(for: error))")
         return false
      }
   }

   /// Shows a data file as a tree, without changing it.
   public func open_data_file() { DataFilePanel.open(nil, host) }

   // -- new games ----------------------------------------------------------------------------------------------------

   private var sources: GameSources
   {
      var found = GameSources(toolkit: toolkit, engine: engine)
      found.plugin_templates = plugins.templates()
      return found
   }

   /// Shows a form until it did its work or the user gives up.
   private func run(_ title: String, _ form: Panel, _ action: String, _ create: () -> Bool) -> Bool
   {
      while host.show_form(title, form, action: action)
      {
         if create()
         {
            return true
         }
      }

      return false
   }

   /// Makes a new game from a template and opens it on the map its world starts on.
   public func new_game()
   {
      let form = NewDataForm(.game, sources)

      if run(NewDataForm.Kind.game.rawValue, form, NewDataForm.ACTION, form.create), let made = form.made,
         open_game(made)
      {
         let map = show_start_map()
         on_status("New game: the world starts on the map \(map ?? "?"); paint it on the Map tab, add tiles on the " +
                   "Tileset tab")
      }
   }

   /// Copies a template's battle data into a folder and opens it, in place of the battle data open now.
   public func new_battle_data()
   {
      guard battle.settle_changes() else
      {
         return
      }

      let form = NewDataForm(.battle_data, sources)
      let title = NewDataForm.Kind.battle_data.rawValue

      if run(title, form, NewDataForm.ACTION, form.create), let made = form.made
      {
         if file == nil
         {
            open_game(made, is_settled: true)
         }
         else if battle.open_data(made)
         {
            show_page(battle.id)
         }

         on_status("\(title): \(made)")
      }
   }

   /// Copies one of the engine's samples as a game of the user's own and opens it.
   public func open_sample()
   {
      let form = SampleForm(sources)

      guard run(SampleForm.TITLE, form, SampleForm.ACTION, form.create), let made = form.made, open_game(made) else
      {
         return
      }

      _ = show_start_map()
      let place = ProjectManifest.game_folder(made)
      let remark = world.session == nil ? " (battle data in data/starter)" : ""
      on_status("\(SampleForm.TITLE): copied \(form.sample?.name ?? "") into \(place)\(remark); build it with the " +
                "Build button")
   }

   /// Shows the map the world starts on.
   /// - Returns: its name, or nil without a map.
   private func show_start_map() -> String?
   {
      guard let session = world.session else
      {
         return nil
      }

      let names = session.world.map_names
      let start = session.world.file.data.child("start")?.text("map")
      let map = start.flatMap { names.contains($0) ? $0 : nil } ?? names.first
      show_page(world.id)
      map.map(session.select_map)
      return map
   }
}
