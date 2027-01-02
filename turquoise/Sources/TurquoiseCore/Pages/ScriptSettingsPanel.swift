import Foundation

/// The Settings tab of the Scripts page: how the scripts are built, and the size of the result.
final class ScriptSettingsPanel: Panel
{
   private static let DEFAULT_DEPTH = 20
   private static let MAX_DEPTH = 32

   /// The switches of the script machine, for the user.
   private static let SWITCHES = [
      "resume": ("After a wait", "same_frame: the instruction after a wait runs in the frame the wait ends; " +
                                 "next_frame: on the next frame, as the reference games do"),
      "random": ("random(n)", "scaled: (r * n) >> 16; modulo: r % n, drawn even for n = 0, as the reference games do"),
      "vars": ("Full-range u8 / u16", "saturate: variables stop at the ends of their range; wrap: a u8 0..255 or u16 " +
                                      "0..65535 starts again from the other end")]

   private unowned let page: ScriptsPage

   init(_ page: ScriptsPage)
   {
      self.page = page
      super.init()
   }

   override func view() -> Node
   {
      guard let project = page.project, let check = page.check else
      {
         return .column()
      }

      let manifest = project.manifest
      let games = manifest.texts("games").joined(separator: ", ")
      let build = Node.group("Build settings", .column(
         .text("Game", manifest.text("game") ?? "", placeholder: "base") { [self] in
            set("game", $0.isEmpty ? nil : .string($0))
         }.with(tip: "The build variant: blocks with when game(...) for it are compiled"),
         .text("Games", games, placeholder: "any") { [self] in
            let names = $0.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
            set("games", names.isEmpty ? nil : .strings(names))
         }.with(tip: "The variants there are, with commas between; when game(...) may name only these"),
         .number("Stack depth", manifest.integer("stack_depth") ?? ScriptSettingsPanel.DEFAULT_DEPTH,
                 1...ScriptSettingsPanel.MAX_DEPTH) { [self] in
            set("stack_depth", .int($0))
         }.with(tip: "How deep scripts may call each other; deeper calls are errors"),
         .text("Assets", manifest.text("assets") ?? "", placeholder: "not checked") { [self] in set_file("assets", $0) }
            .with(tip: "The game's asset manifest, relative to the scripts manifest: references to texts are checked"),
         .text("World", manifest.text("world") ?? "", placeholder: "not checked") { [self] in set_file("world", $0) }
            .with(tip: "The game's world, relative to the scripts manifest: the names of maps are checked"),
         .number("Object base", manifest.integer("object_base") ?? 0, 0...ScriptSettings.MAX_OBJECT_BASE) { [self] in
            set("object_base", $0 == 0 ? nil : .int($0))
         }.with(tip: "The number the first object of a map has"),
         .check("Warn about unused flags and variables", manifest["warn_unused"].flag != false) { [self] in
            set("warn_unused", $0 ? nil : false)
         }))

      return .scroll(.column(build, glitches(manifest), machine(manifest), .group("Tools", page.tools),
                             .label(check.summary)))
   }

   private func set(_ key: String, _ value: Json?)
   {
      page.change("Settings") { project, _ in try project.set(key, value, "setting \(key)") }
   }

   /// Sets a path. An absolute one becomes relative to the scripts manifest.
   private func set_file(_ key: String, _ text: String)
   {
      page.change("Settings", reads_again: true) { project, _ in
         let folder = Files.folder(of: project.path)
         let path = Manifests.is_absolute(text) ? Files.relative(text, to: folder) : text
         try project.set(key, path.isEmpty ? nil : .string(path), "setting \(key)")
      }
   }

   private func glitches(_ manifest: JsonObject) -> Node?
   {
      guard let given = manifest.child("glitches"), given.count > 0 else
      {
         return nil
      }

      return .group("Glitches", .column(given.entries.map { name, value in
         Node.check(name, value.flag == true) { [self] is_on in
            let changed = given.shallow_copy()
            changed[name] = .bool(is_on)
            set("glitches", .object(changed))
         }.with(tip: "Ticked, blocks with when glitch(...) compile the glitch, else the fix")
      }))
   }

   private func machine(_ manifest: JsonObject) -> Node
   {
      let given = manifest.child("vm") ?? JsonObject()

      return .group("Script machine", .column(ScriptSettings.MACHINE_SWITCHES.map { name, values in
         let names = values.map(\.name)
         let (label, tip) = ScriptSettingsPanel.SWITCHES[name] ?? (name, "")

         return Node.choice(label, names, given.text(name) ?? names[0]) { [self] in
            let changed = given.shallow_copy()

            // The engine's own behavior is left out of the manifest.
            changed.remove(name)

            if $0 != names[0]
            {
               changed[name] = .string($0)
            }

            set("vm", changed.count == 0 ? nil : .object(changed))
         }.with(tip: tip)
      }))
   }
}

/// The form that declares a flag or variable.
final class DeclarationForm: Panel
{
   private static let KINDS = ["flag", "var"]
   private static let TYPES = ["u8", "u16", "u32"]
   private static let HIGHEST = Int(Int32.max)

   private(set) var wanted: ScriptProject.Declaration
   private let sources: [String]
   private let lifetimes: [String]
   private let wraps: Bool

   init(_ wanted: ScriptProject.Declaration, _ project: ScriptProject, _ language: ScriptLanguage)
   {
      self.wanted = wanted
      sources = project.sources
      lifetimes = language.lifetimes
      wraps = project.manifest.child("vm")?.text("vars") == "wrap"
      super.init()
   }

   /// The highest value of the chosen type.
   private var top: Int { ScriptLanguage.TYPES[wanted.type]?.highest ?? DeclarationForm.HIGHEST }

   private func set(_ change: (inout ScriptProject.Declaration) -> Void)
   {
      change(&wanted)
      refresh()
   }

   override func view() -> Node
   {
      let is_variable = wanted.is_variable
      let kinds = DeclarationForm.KINDS
      let range = wanted.range ?? (0, top)
      return .column(
         .choice("Kind", kinds, kinds[is_variable ? 1 : 0]) { [self] kind in set { $0.is_variable = kind == kinds[1] } },
         .text("Name", wanted.name) { [self] name in set { $0.name = name.trimmingCharacters(in: .whitespaces) } },
         .choice("In file", sources, wanted.source) { [self] source in set { $0.source = source } },
         .choice("Lifetime", lifetimes, wanted.lifetime) { [self] lifetime in set { $0.lifetime = lifetime } },
         .choice("Type", DeclarationForm.TYPES, wanted.type) { [self] type in set { $0.type = type } }
            .with(enabled: is_variable),
         .check("Range", wanted.range != nil) { [self] is_on in set { $0.range = is_on ? (0, top) : nil } }
            .with(enabled: is_variable),
         .row(.number("From", range.lowest, 0...DeclarationForm.HIGHEST) { [self] low in set { $0.range?.lowest = low } },
              .number("To", range.highest, 0...DeclarationForm.HIGHEST) { [self] high in set { $0.range?.highest = high } })
            .with(enabled: is_variable && wanted.range != nil),
         .label("Permanent values are kept; daily ones clear at the start of a day; area ones when the player leaves " +
                "an outdoor area; map ones on every map change; session ones are never saved.", .muted),
         is_variable ? .label(end_note(range), .muted) : nil)
   }

   /// What happens at the ends of the range.
   private func end_note(_ range: (lowest: Int, highest: Int)) -> String
   {
      let is_whole = range == (0, top) && wanted.type != "u32"
      return wraps && is_whole ? "It starts again from the other end when it passes one." : "It stops at the ends of " +
                                                                                            "its range."
   }
}
