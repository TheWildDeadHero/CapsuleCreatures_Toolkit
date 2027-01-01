/// Everything the build of a game for one system does.
struct BuildPlan
{
   /// One program the build runs.
   struct Step
   {
      let title: String
      let command: [String]
      let folder: String
      var environment: [String: String] = [:]

      /// The command as a line of text.
      var shown: String { ShellWords.join(command) }
   }

   /// Where a game's builds are, inside its folder.
   private static let FOLDER = "build"
   private static let MANIFEST = "reference/project.json"
   private static let SETUP = "run the umbrella's ./setup (setup.cmd on Windows) to install it"

   let target: BuildTarget
   let preset: String

   /// The game's folder and name.
   let game: String
   let name: String

   /// The folder it builds in.
   let out: String
   var steps: [Step] = []

   /// What this computer lacks for it.
   var problems: [String] = []

   /// Starts the built game; nil: it is not to be started, or nothing starts it.
   var run: Step?

   /// Why nothing starts the game, when it was to be started.
   var run_problem: String?

   /// The file to start that the build made, or nil.
   var output: String? { target.output(name, in: out) }

   // -- the game -----------------------------------------------------------------------------------------------------

   /// The folder of the game a project manifest belongs to, or the game's folder itself.
   static func game_folder(_ path: String) throws -> String
   {
      let full = Files.real_path(path)
      let folder = Files.is_file(full) ? ProjectManifest.game_folder(full) : full

      guard Files.is_file(Files.join(folder, MANIFEST)) else
      {
         throw DocumentError("\(path) is not a game folder (it has no \(MANIFEST))")
      }

      return folder
   }

   private static func name(of folder: String) throws -> String
   {
      let manifest = Files.join(folder, MANIFEST)
      let data: Json

      do
      {
         data = try JsonText.parse(Files.text(manifest))
      }
      catch
      {
         throw DocumentError("cannot read \(manifest): \(words(for: error))")
      }

      guard let name = data.object?.text("name"), !name.isEmpty else
      {
         throw DocumentError("\(manifest) has no name")
      }

      return name
   }

   // -- the plan -----------------------------------------------------------------------------------------------------

   /// Starts what a build makes. It names the file the build is meant to make when there is none yet.
   static func start(_ target: BuildTarget, _ out: String, _ name: String, with emulator: [String]) -> Step
   {
      let file = target.output(name, in: out) ?? Files.join(out, target.file(of: name))
      let title = emulator.last.map { "Starting \(Files.name(of: file)) in \(Files.name(of: $0))" }
      return Step(title: title ?? "Starting the game", command: emulator + [file], folder: Files.folder(of: file))
   }

   /// Plans the build of a game for a system.
   /// - Parameter is_run: whether the game starts afterwards.
   static func make(_ path: String, for target: BuildTarget, is_debug: Bool, is_run: Bool, engine: String,
                    host: BuildHost) throws -> BuildPlan
   {
      let game = try game_folder(path)
      let name = try name(of: game)
      let preset = target.preset(is_debug: is_debug)
      let out = Files.join(game, "\(FOLDER)/\(preset)")
      let tools = BuildTools(host: host)
      var configure = ["cmake", "--preset", preset, "-B", out, "-DCAPSULE_GAMES=\(game)", "-DCAPSULE_ENGINE_TESTS=OFF"]

      // The engine's own build of the preset may have downloaded SDL2 already.
      let window_library = Files.join(engine, "\(FOLDER)/\(preset)/_deps/sdl2-src")

      if Files.is_file(Files.join(window_library, "CMakeLists.txt"))
      {
         configure.append("-DFETCHCONTENT_SOURCE_DIR_SDL2=\(window_library)")
      }

      if target.run == .gba, let option = tools.devkitpro_option
      {
         configure.append(option)
      }

      var plan = BuildPlan(target: target, preset: preset, game: game, name: name, out: out)
      plan.steps = [Step(title: "Configuring \(name) (\(preset))", command: configure, folder: engine,
                         environment: tools.environment),
                    Step(title: "Building \(name) (\(preset))", command: ["cmake", "--build", out], folder: engine,
                         environment: tools.environment)]
      plan.problems = tools.missing(for: target).map { "\($0); \(SETUP)" }

      if is_run
      {
         let emulators = Emulators(host: host, workspace: Files.folder(of: Files.folder(of: engine)))

         if let command = try emulators.command(for: target)
         {
            plan.run = start(target, out, name, with: command)
         }
         else
         {
            plan.run_problem = Emulators.wanted(for: target)
         }
      }

      return plan
   }
}
