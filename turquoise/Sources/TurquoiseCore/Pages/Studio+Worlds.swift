/// A game's world: a new one, one added from elsewhere, and maps imported from another.
extension Studio
{
   private static let CREATE_WORLD = "Create a new world"
   private static let ADD_WORLD = "Add world to game"
   private static let IMPORT = "Import from another world"
   private static let WORLD_FILE = "World file..."
   private static let SANDBOX = "Map sandbox"
   private static let NO_GAME = "Open or make a game first (Open project... or New game...)"

   /// What the World page shows while it has no world.
   var view_without_world: Node
   {
      guard project.file != nil else
      {
         return .column(
            .label("No game is open", .heading),
            .label("Open a game's project manifest (its reference/project.json) or make a new game; " +
                   "its world shows here."),
            .row(.button("Open project...", is_primary: true) { [weak self] in self?.choose_game() },
                 .button("New game...") { [weak self] in self?.new_game() }))
      }

      return .column(
         .label("This game has no world yet", .heading),
         .label("A world holds the game's maps and tilesets. Create a new, empty one in the game (data/world.json), " +
                "or add an existing world: the engine's map sandbox or another world file, imported into the game " +
                "when it is outside it."),
         .row(.button(Studio.CREATE_WORLD, is_primary: true) { [weak self] in self?.create_world() },
              .button("Add an existing world...") { [weak self] in self?.add_world() }))
   }

   /// The entries of the World page's own menu.
   var world_entries: [MenuEntry]
   {
      return [MenuEntry("\(Studio.IMPORT)...", enabled: world.session != nil) { [weak self] in self?.import_maps() },
              MenuEntry("\(Studio.ADD_WORLD)...", enabled: project.file != nil) { [weak self] in self?.add_world() }]
   }

   /// The open game's project manifest as it is on the disk: every change is saved or dropped before.
   private func settled_project(_ title: String) -> Document?
   {
      guard let path = project.file else
      {
         host.tell(title, Studio.NO_GAME)
         return nil
      }

      guard settle_changes() else
      {
         return nil
      }

      do
      {
         return try Document.open(path, schema: GameFile.PROJECT_SCHEMA)
      }
      catch
      {
         host.tell(title, words(for: error))
         return nil
      }
   }

   private func engine_folder() throws -> String
   {
      return try EngineFolder.find(for: project.file ?? "", shipped: engine)
   }

   /// Opens the changed game again, on its World page.
   private func reopen(_ game: Document, _ message: String)
   {
      if open_game(game.path, is_settled: true)
      {
         show_page(world.id)
         on_status(message)
      }
   }

   /// Makes an empty world for the open game.
   func create_world()
   {
      guard let game = settled_project(Studio.CREATE_WORLD) else
      {
         return
      }

      do
      {
         let lines = try GameWorld(game).create(engine: engine_folder())
         reopen(game, "\(Studio.CREATE_WORLD): \(lines[0]); next: Tileset tab > New tileset..., then Map tab > New " +
                      "map... (the game builds once its world has a map)")
      }
      catch
      {
         host.tell(Studio.CREATE_WORLD, words(for: error))
      }
   }

   private func ask_for_world(_ title: String) -> String?
   {
      return host.open_file(FileQuestion(title, ["json"], folder: project.file.map(ProjectManifest.game_folder)))
   }

   /// Asks which world the game should use: the engine's sample world, or a file.
   private func ask_for_source() -> String?
   {
      let sandbox = GameSources(toolkit: toolkit, engine: engine).sandbox_world
      let answers = (sandbox == nil ? [] : [Studio.SANDBOX]) + [Studio.WORLD_FILE]
      let question = "Which world should the game use?\n\nThe map sandbox is the engine's sample world. A world from " +
                     "outside the game folder is imported into the game first."

      guard let picked = host.ask_which(Studio.ADD_WORLD, question, answers) else
      {
         return nil
      }

      return answers[picked] == Studio.SANDBOX ? sandbox : ask_for_world(Studio.ADD_WORLD)
   }

   /// What to import of a world outside the game; nil: the user gave up.
   private func ask_what(_ plan: GameWorld.Plan, _ game: GameWorld) throws -> (maps: [String], tilesets: [String])?
   {
      let task = WorldImport(into: try game.target(of: plan), from: try World.open(plan.source),
                             engine: try engine_folder())
      let into = plan.creates ? "a new world" : "the game's world"
      let form = ImportForm(task, intro: "This world is not in the game yet. Its maps are imported into \(into) " +
                                         "(\(plan.relative)) first, then the game names it.", ticks_maps: true)
      return host.show_form("\(Studio.ADD_WORLD): import into \(plan.relative)", form, action: ImportForm.ACTION)
         ? (form.maps, form.tilesets) : nil
   }

   /// Names a world in the open game, importing it first when it is outside the game's folder.
   public func add_world()
   {
      guard project.file != nil else
      {
         return host.tell(Studio.ADD_WORLD, Studio.NO_GAME)
      }

      guard let source = ask_for_source(), let game = settled_project(Studio.ADD_WORLD) else
      {
         return
      }

      do
      {
         let task = GameWorld(game)
         let plan = try task.plan(source)
         var chosen: (maps: [String], tilesets: [String]) = ([], [])

         switch plan.action
         {
            case .linked:
               show_page(world.id)
               return on_status("The game names this world already (\(plan.relative))")

            case .copy:
               guard let picked = try ask_what(plan, task) else
               {
                  return
               }

               chosen = picked

            case .link:
               if let old = plan.replaces, !host.confirm(Studio.ADD_WORLD, "The game names \(old) now. Use " +
                                                         "\(plan.relative) instead?", action: "Use it")
               {
                  return
               }
         }

         let lines = try task.add(source, maps: chosen.maps, tilesets: chosen.tilesets, engine: engine_folder())
         reopen(game, "\(Studio.ADD_WORLD): \(lines.last ?? "")")
         host.tell(Studio.ADD_WORLD, lines.joined(separator: "\n"))
      }
      catch
      {
         host.tell(Studio.ADD_WORLD, words(for: error))
      }
   }

   /// Brings maps and tilesets of another world into the open one.
   func import_maps()
   {
      guard let open_world = world.session?.world, let source = ask_for_world(Studio.IMPORT) else
      {
         return
      }

      do
      {
         let task = WorldImport(into: open_world, from: try World.open(source),
                                engine: try EngineFolder.find(for: open_world.file.path, shipped: engine))
         let form = ImportForm(task)
         let title = "Import from \(Files.name(of: Files.folder(of: source)))"

         guard host.show_form(title, form, action: ImportForm.ACTION), !form.maps.isEmpty || !form.tilesets.isEmpty else
         {
            return
         }

         let lines = try task.run(maps: form.maps, tilesets: form.tilesets)
         world.take_new_maps()
         on_status(lines[0])

         if lines.count > 1
         {
            host.tell(Studio.IMPORT, lines.joined(separator: "\n"))
         }
      }
      catch
      {
         world.take_new_maps()
         host.tell(Studio.IMPORT, words(for: error))
      }
   }
}
