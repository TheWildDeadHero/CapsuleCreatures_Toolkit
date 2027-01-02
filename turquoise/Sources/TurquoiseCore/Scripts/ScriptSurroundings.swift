/// What a game's scripts are checked against: the engine's language and the rest of the game, as they are on the disk.
/// Only the battle data may be given as it is edited.
public final class ScriptSurroundings
{
   public let language: ScriptLanguage

   /// The game's code page.
   public let page: CodePage

   private let assets: [UInt32: String]?
   private let world: ScriptWorld?

   private let path: String
   private let battle_sources: () -> ManifestSources

   /// Why a manifest the scripts manifest names can't be read, or nil.
   private let problem: String?

   /// The game's bestiary manifest, whose names scripts may use, or nil.
   let bestiary: String?

   private static let BESTIARY_KEY = "bestiary"

   /// Reads what a scripts manifest names.
   /// - Parameter path: the scripts manifest's file.
   /// - Parameter battle_sources: the open battle data's unsaved manifests, read in place of their files.
   public init(_ manifest: JsonObject, at path: String, engine: String,
               battle_sources: @escaping () -> ManifestSources = { ManifestSources() }) throws
   {
      self.battle_sources = battle_sources
      let folder = Files.folder(of: path)
      language = ScriptLanguage(try ScriptMachine(engine: engine))
      var page: CodePage?
      var bestiary: String?

      if let project = ProjectManifest.find(for: path)
      {
         let data = try JsonText.load(project)
         page = try ProjectManifest.code_page(data, at: project)
         bestiary = ScriptSurroundings.bestiary(data, at: project, scripts: path)
      }

      self.page = try page ?? EngineFolder.default_page(engine)
      var assets: [UInt32: String]?
      var world: ScriptWorld?
      var problem: String?

      do
      {
         if let relative = manifest.text("assets"), !relative.isEmpty
         {
            assets = try AssetKinds.read(Files.join(folder, relative))
         }

         if let relative = manifest.text("world"), !relative.isEmpty
         {
            let file = Files.join(folder, relative)
            world = try ScriptWorld(JsonText.load(file)) { map in
               try? .object(JsonText.load(Files.join(Files.folder(of: file), map)))
            }
         }
      }
      catch
      {
         problem = "cannot read a manifest the scripts manifest names: \(words(for: error))"
      }

      self.assets = assets
      self.world = world
      self.problem = problem
      self.path = path
      self.bestiary = bestiary ?? manifest.text(ScriptSurroundings.BESTIARY_KEY).flatMap {
         $0.isEmpty ? nil : Files.join(folder, $0)
      }
   }

   /// The bestiary the build gives a scripts manifest: the game's, when the project names both.
   private static func bestiary(_ data: JsonObject, at project: String, scripts: String) -> String?
   {
      guard let files = try? ProjectManifest.files(data, at: project), let bestiary = files[BESTIARY_KEY],
            files["scripts"].map(Files.real_path) == Files.real_path(scripts), Files.exists(bestiary) else
      {
         return nil
      }

      return bestiary
   }

   private func bestiary_names() throws -> ScriptBestiary?
   {
      do
      {
         return try bestiary.map { try BestiaryNames.read($0, ManifestSources()) }
      }
      catch
      {
         throw ScriptError("bestiary: \(words(for: error))")
      }
   }

   /// Checks sources with the engine's rules.
   public func check(_ manifest: JsonObject, _ sources: [String: String]) -> ScriptCheck
   {
      if let problem
      {
         return ScriptCheck(problem: problem)
      }

      var inputs = ScriptCompiler.Inputs(page: page) { path in
         guard let text = sources[path] else
         {
            throw DocumentError("cannot read \(path): there is no such text file")
         }

         return text
      }
      inputs.assets = assets
      inputs.world = world
      inputs.bestiary = bestiary_names
      inputs.battle = { [path, battle_sources] in try ScriptBattle(of: manifest, at: path, battle_sources()) }
      inputs.record_layout = { [path] in try ScriptBattle(roles_of: manifest, at: path) }
      return ScriptCheck(ScriptCompiler(manifest, language, inputs), sources, override_sets: world?.override_sets ?? [])
   }
}

/// What a check of a game's scripts found.
public struct ScriptCheck
{
   /// The errors and warnings, in the order they were found.
   public let diagnostics: [ScriptDiagnostic]
   public let outline: ScriptOutline

   /// The names completion offers.
   public let names: ScriptWords.Names

   /// The scripts' size, or how many errors there are.
   public let summary: String

   /// The compiled scripts, or nil when they have errors.
   let bank: ScriptBank?

   /// Whether the scripts compile.
   public var compiles: Bool { !diagnostics.contains(where: \.is_error) }

   init(problem: String)
   {
      diagnostics = [ScriptDiagnostic(is_error: true, reason: problem, file: "", line: 0, column: 0)]
      outline = ScriptOutline()
      names = [:]
      bank = nil
      summary = ScriptCheck.counted(errors: 1, warnings: 0)
   }

   init(_ made: ScriptCompiler, _ sources: [String: String], override_sets: [String])
   {
      let outline = ScriptOutline(made, sources)
      self.outline = outline
      diagnostics = made.diagnostics
      var names = Dictionary(uniqueKeysWithValues: ScriptOutline.Kind.DECLARED.map { ($0, outline.names($0)) })
      names[.override_set] = override_sets
      self.names = names

      let errors = diagnostics.filter(\.is_error).count
      let warnings = diagnostics.count - errors

      bank = errors == 0 ? made.bank : nil

      guard let bank else
      {
         summary = ScriptCheck.counted(errors: errors, warnings: warnings)
         return
      }

      summary = "\(bank.script_count) scripts, \(bank.flags.count) flags, \(bank.variables.count) variables, " +
                "\(bank.code.count) B code, \(made.save_bytes) B save" +
                (warnings == 0 ? "" : ", \(warnings) warning(s)")
   }

   private static func counted(errors: Int, warnings: Int) -> String { "\(errors) error(s), \(warnings) warning(s)" }
}
