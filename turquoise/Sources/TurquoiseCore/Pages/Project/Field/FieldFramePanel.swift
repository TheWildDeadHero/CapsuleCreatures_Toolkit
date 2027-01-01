/// The game's field profile: what the overworld does each frame, how it fades and warps, and the checks after a step.
final class FieldFramePanel: ProjectPanel
{
   /// The keys of its controls.
   enum Key
   {
      static let TREE = "items"
      static let LIST = "list"
      static let CONDITION = "condition"
      static let STEPS = "steps"
      static let COVERED = "covered frames"
   }

   /// Its tabs.
   enum Tab
   {
      static let FRAME = "frame"
      static let FADE = "fade"
      static let WARP = "warp"
      static let STEPS = "steps"
   }

   private static let NO_PROFILE = "The game names no field profile: the engine's default runs."

   /// The game's own profile, or nil: the engine's runs.
   private(set) var file: Document?

   /// The profile shown, or nil when there is none to read.
   private(set) var data: JsonObject?
   private var remark = ""
   private var tab = Tab.FRAME

   // What the Frame tab has chosen and typed.
   var part: String?
   var picked: [Int] = []
   var stage = FieldFormat.STAGES.sorted().first ?? ""
   var hook = ""
   var condition = FieldFormat.CONDITIONS.sorted().first ?? ""
   var new_part = ""
   var part_to_run: String?

   // What the Steps tab has chosen and typed.
   var picked_step: Int?
   var new_step = FieldFormat.STEP_ITEMS[0]
   var step_hook = ""

   override var document: Document? { file }

   /// Whether the game has its own profile, which can be changed.
   var is_own: Bool { file != nil }

   override func appear()
   {
      do
      {
         let path = try FieldProfileFile.path(game.document)

         if file == nil || file?.path != path
         {
            file = try FieldProfileFile.open(game.document)
            remark = FieldFramePanel.NO_PROFILE
         }
      }
      catch
      {
         file = nil
         remark = words(for: error)
      }

      data = file?.data ?? (try? FieldProfileFile.engine_profile(game.engine))
   }

   /// Undo and Redo replace the document's data.
   func read_again() { data = file?.data ?? data }

   private func give_own()
   {
      attempt("Own field profile")
      {
         let path = try FieldProfileFile.give_own(game.document, engine: game.engine)
         say("Wrote \(Files.name(of: path)); the project now names it (save the project)")
      }

      appear()
      refresh()
   }

   /// Runs a change of the profile as one step of Undo.
   @discardableResult
   func change(_ label: String, _ work: (JsonObject) throws -> Void) -> Bool
   {
      guard let file else
      {
         say("\(label): give the game its own profile first")
         return false
      }

      let is_done = attempt(label) { try file.edit(label) { try work(file.data) } }
      read_again()
      refresh()
      return is_done
   }

   /// A typed name, or nil for none.
   static func name(_ typed: String) -> String?
   {
      let name = typed.trimmed
      return name.isEmpty ? nil : name
   }

   override func view() -> Node
   {
      read_again()
      let head = file.map { Files.name(of: $0.path) + ($0.dirty ? " *" : "") } ?? remark
      let can_give = !is_own && game.document.data["field"].is_null
      let tabs = [Tabs.Tab(Tab.FRAME, "Frame"), Tabs.Tab(Tab.FADE, "Fade"), Tabs.Tab(Tab.WARP, "Warp"),
                  Tabs.Tab(Tab.STEPS, "Steps")]
      let content = data.map { data in
         switch tab
         {
            case Tab.FADE:
               return Node.scroll(fade_view(data))

            case Tab.WARP:
               return Node.scroll(warp_view(data))

            case Tab.STEPS:
               return steps_view(data)

            default:
               return frame_view(data)
         }
      } ?? .label("There is no profile to show.", .muted)
      let problem = data.map { FieldChecks.problem($0) } ?? "no profile to check"

      return .column(
         .row(.label(head, .heading).with(fills: true),
              can_give ? .button("Give the game its own profile") { [weak self] in self?.give_own() }
                 .with(tip: "Write the engine's default to reference/field.json and name it in the project") : nil),
         is_own ? nil : .label("Shown: the engine's default (read only).", .muted),
         Node(.tabs(Tabs(tabs, selected: tab, content: content)
         { [weak self] in
            self?.tab = $0
            self?.refresh()
         })).with(fills: true),
         .label(problem.map { "The build refuses it: \($0)" } ?? "The build accepts it.",
                problem == nil ? .muted : .error))
   }
}
