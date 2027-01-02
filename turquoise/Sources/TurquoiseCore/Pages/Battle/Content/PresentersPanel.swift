/// Content > Presenters: the people shown for a party before and after a battle: their sprite, how they enter and
/// leave, and what they say.
final class PresentersPanel: EntryPanel
{
   /// An entrance or exit.
   enum Motion: String, CaseIterable
   {
      case enter, exit

      var title: String { self == .enter ? "Entrance" : "Exit" }
      var styles: [String]
      {
         return self == .exit ? BattlePresenters.MOTIONS : BattlePresenters.MOTIONS.filter { $0 != "stay" }
      }

      func key(_ field: String) -> String { "\(rawValue)_\(field)" }
   }

   private static let SPRITE_KEY = "sprite"
   private static let AT_KEY = "at"
   private static let RETURNS_KEY = "returns"

   private static let STYLE_KEY = "style"
   private static let FRAMES_KEY = "frames"
   private static let FROM_KEY = "from"
   private static let WHEN_KEY = "when"
   private static let SEQUENCE_KEY = "sequence"

   /// Stands for the party in a text while none shows the presenter.
   private static let NO_PARTY = "(party)"

   private static let STAGE_WIDTH = 500.0

   private lazy var stage = PresenterStage(project)
   private lazy var sizes = PresenterPreview.sprite_sizes(project)

   override var id: String { "presenters" }
   override var kind: String { "presenters" }
   override var inner_panels: [Panel] { [stage] }

   override func appear()
   {
      // The assets may have changed on their own page.
      sizes = PresenterPreview.sprite_sizes(project)
   }

   override func leave() { stage.stop() }

   override func form(_ entry: JsonObject) -> Node
   {
      stage.show(picked ?? "", sizes)

      return .row(.column([sprite_rows(entry)] + Motion.allCases.map { motion_group($0, entry) } +
                          [text_group(entry), .label(users_text, .muted)]).with(fills: true),
                  Node(.embedded(stage)).with(width: PresentersPanel.STAGE_WIDTH))
   }

   private func sprite_rows(_ entry: JsonObject) -> Node
   {
      let given = entry.array(PresentersPanel.AT_KEY)?.items.map { $0.integer ?? 0 } ?? []
      let (x, y) = given.count == 2 ? (given[0], given[1]) : (0, 0)
      let range = BattleChecks.I8_MIN...BattleChecks.I8_MAX

      return .column(
         NameChoice.node("Sprite", sizes.keys.sorted(), entry[PresentersPanel.SPRITE_KEY], is_optional: true) {
            [weak self] in self?.set_field(PresentersPanel.SPRITE_KEY, .optional($0))
         },
         .row(.label("Offset from the stand"),
              .number("x", x, range) { [weak self] in self?.set_offset($0, y) },
              .number("y", y, range) { [weak self] in self?.set_offset(x, $0) }),
         .check("comes back when its party is defeated or wins",
                entry[PresentersPanel.RETURNS_KEY].flag == true) { [weak self] is_on in
            self?.set_field(PresentersPanel.RETURNS_KEY, is_on ? true : .null, label: "Set returns")
         })
   }

   private func set_offset(_ x: Int, _ y: Int)
   {
      set_field(PresentersPanel.AT_KEY, x == 0 && y == 0 ? .null : .integers([x, y]), label: "Set offset")
   }

   // -- entrance and exit ---------------------------------------------------------------------------------------------

   private func motion_group(_ motion: Motion, _ entry: JsonObject) -> Node
   {
      let given = entry.child(motion.rawValue) ?? JsonObject()
      let style = given.text(PresentersPanel.STYLE_KEY) ?? motion.styles[0]
      let is_moving = !PresenterPreview.STILL_MOTIONS.contains(style)
      let is_sequence = style == PresentersPanel.SEQUENCE_KEY
      let frames = given.integer(PresentersPanel.FRAMES_KEY) ?? BattlePresenters.DEFAULT_MOTION_FRAMES

      let choice = { [weak self] (title: String, field: String, names: [String], is_on: Bool) -> Node in
         NameChoice.node(title, names, .string(given.text(field) ?? names[0])) {
            self?.set_motion(motion, field, .optional($0))
         }.with(key: motion.key(field), enabled: is_on)
      }

      return .group(motion.title, .column(
         .row(choice("Style", PresentersPanel.STYLE_KEY, motion.styles, true),
              .number("Frames", frames, 1...BattleChecks.U8_MAX) { [weak self] in
                 self?.set_motion(motion, PresentersPanel.FRAMES_KEY, .int($0))
              }.with(key: motion.key(PresentersPanel.FRAMES_KEY), enabled: is_moving && !is_sequence),
              choice(motion == .enter ? "Slide from" : "Slide to", PresentersPanel.FROM_KEY, BattlePresenters.EDGES,
                     style == "slide"),
              motion == .exit ? choice("Leaves", PresentersPanel.WHEN_KEY, BattlePresenters.EXIT_WHEN,
                                       style != "stay") : nil),
         .row(.text("Sequence", given.text(PresentersPanel.SEQUENCE_KEY) ?? "") { [weak self] in
                 self?.set_motion(motion, PresentersPanel.SEQUENCE_KEY,
                                  .optional($0.trimmed.isEmpty ? nil : $0.trimmed))
              }.with(key: motion.key(PresentersPanel.SEQUENCE_KEY),
                     tip: "A sequence of sprite movements, a JSON file", enabled: is_sequence, fills: true),
              .button("Choose…") { [weak self] in self?.choose_sequence(motion) }
                 .with(key: motion.key("choose"),
                       tip: "Pick a sequence file; it is stored relative to the battle data", enabled: is_sequence))))
   }

   /// Changes a field of the entrance or exit; fields its style doesn't take are dropped.
   private func set_motion(_ motion: Motion, _ field: String, _ value: Json)
   {
      guard let entry else
      {
         return
      }

      let changed = entry.child(motion.rawValue)?.copy() ?? JsonObject()
      changed.set(field, value.is_null ? nil : value)
      let style = changed.text(PresentersPanel.STYLE_KEY)
      let is_still = style.map(PresenterPreview.STILL_MOTIONS.contains) ?? false
      let refused = [PresentersPanel.FRAMES_KEY: is_still,
                     PresentersPanel.FROM_KEY: style != "slide",
                     PresentersPanel.SEQUENCE_KEY: style != PresentersPanel.SEQUENCE_KEY,
                     PresentersPanel.WHEN_KEY: style == "stay"]
      refused.filter(\.value).keys.forEach(changed.remove)

      set_field(motion.rawValue, changed.count == 0 ? .null : .object(changed),
                label: "Set \(motion == .enter ? "entrance" : "exit")")
   }

   private func choose_sequence(_ motion: Motion)
   {
      let folder = Files.folder(of: project.battle.path)

      if let path = host.open_file(FileQuestion("Presenter sequence", ["json"], folder: folder))
      {
         set_motion(motion, PresentersPanel.SEQUENCE_KEY, .string(Files.relative(path, to: folder)))
      }
   }

   // -- texts ---------------------------------------------------------------------------------------------------------

   private var showing_parties: [String]
   {
      return project.rows("parties").filter { $0.texts("presenters").contains(picked ?? "") }.compactMap {
         $0.text("name")
      }
   }

   private var users_text: String
   {
      let parties = showing_parties
      let word = word("party", many: true)
      return parties.isEmpty ? "No \(word.lowercased()) show it yet (attach it on the \(word) page)."
                             : "Shown by: \(parties.joined(separator: ", "))"
   }

   private func text_group(_ entry: JsonObject) -> Node
   {
      let party = showing_parties.first ?? PresentersPanel.NO_PARTY

      return .group("Texts", .column(
         [.label("{party}: the \(word("party"))'s name; {@concept}: a term", .muted)] +
         BattlePresenters.PRESENTER_TEXTS.flatMap { key -> [Node] in
            let text = entry.text(key) ?? ""
            let field = Node.text(key.capitalized, text, placeholder: "(none)") { [weak self] in
               self?.set_field(key, .optional($0.isEmpty ? nil : $0), label: "Set \(key) text")
            }
            return [field] + (text.isEmpty ? [] : [text_note(text, party)])
         }))
   }

   /// What the build would refuse in a text, or how it reads.
   private func text_note(_ text: String, _ party: String) -> Node
   {
      if let problem = project.text_problem(text, "text", BattlePresenters.PRESENTER_TEXT_ARGS)
      {
         let place = "text: "
         return .label(problem.hasPrefix(place) ? String(problem.dropFirst(place.count)) : problem, .error)
      }

      let shown = (try? PresenterPreview.text(project, text, party: party)) ?? text
      return .label("Reads: \(shown)", .muted)
   }
}
