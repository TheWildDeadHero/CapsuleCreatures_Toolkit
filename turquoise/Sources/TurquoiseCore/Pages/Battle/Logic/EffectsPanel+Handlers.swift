// The handlers of the picked owner, the hooks they can run on, and what they cost.
extension EffectsPanel
{
   /// What a handler runs on: "on", "phase" or "point", and a name.
   struct Member: Equatable
   {
      let word: String
      let name: String

      /// A phase is written with its name alone.
      var text: String { word == "phase" ? name : "\(word) \(name)" }
   }

   private typealias Choice = (member: Member, help: String, per_foe: Bool)

   private static let PER_FOE_KEY = "per_foe"
   private static let HANDLERS_KEY = "handlers"
   private static let PER_FOE_TIP = "switch_in: also runs once per foe on the field; try_switch: runs when a foe of " +
                                    "the holder switches out or runs (a foe's trap), not for the holder's own"

   private var handlers: [Json] { tree?.array(EffectsPanel.HANDLERS_KEY)?.items ?? [] }

   private var shown: [(index: Int, node: JsonObject)]
   {
      return handlers.enumerated().compactMap { index, value in
         value.object.flatMap { LogicOwners.is_comment($0) ? nil : (index, $0) }
      }
   }

   private var node: JsonObject? { shown.first { $0.index == handler }?.node }

   private static func member(of node: JsonObject) -> Member?
   {
      return LogicOwners.MEMBER_KEYS.first(where: node.has).map { Member(word: $0, name: node[$0].words) }
   }

   /// Keeps the picked handler where there still is one, and reads what it runs on when it is another one or changed.
   func read_handler()
   {
      let indices = shown.map(\.index)
      handler = handler.flatMap { indices.contains($0) ? $0 : nil } ?? indices.first
      let source = (row?.file).flatMap { try? project.effect_source($0) }
      let now = "\(reference ?? "") \(handler ?? -1) \(source?.revision ?? -1)"

      if now != member_of
      {
         member_of = now
         member = node.flatMap(EffectsPanel.member) ?? member
         is_per_foe = node?[EffectsPanel.PER_FOE_KEY].is_truthy == true
      }
   }

   func follow_handler(_ index: Int)
   {
      if shown.contains(where: { $0.index == index })
      {
         handler = index
      }
   }

   /// What the picked kind of owner can have.
   private var choices: [Choice]
   {
      guard let owner else
      {
         return []
      }

      let hooks = (try? LogicLanguage.hooks(of: owner.kind)) ?? []
      let points = (try? LogicLanguage.points(project)) ?? []
      return hooks.map { hook in
                (Member(word: hook.phase ? "phase" : "on", name: hook.name), LogicLook.text(of: hook), hook.per_foe)
             } +
             points.map { (Member(word: "point", name: $0.name), LogicLook.text(of: $0), false) }
   }

   // -- what is shown ------------------------------------------------------------------------------------------------

   var handlers_view: Node
   {
      let entries = shown.map { ListEntry(String($0.index), LogicOwners.text(ofHandler: $0.node)) }
      let place = shown.firstIndex { $0.index == handler }
      let list = EntryList(entries, selected: handler.map(String.init)) { [weak self] in
         self?.handler = Int($0)
         self?.handler.map { self?.blocks.pick_handler($0) }
         self?.refresh()
      }
      let has_handler = is_editable && place != nil

      return .column(
         .label("Handlers", .heading),
         Node(.list(list)).with(key: Key.HANDLERS, fills: true),
         .row(.button("Up") { [weak self] in self?.move_handler(by: -1) }
                 .with(key: "handler up", tip: "Run it earlier", enabled: has_handler),
              .button("Down") { [weak self] in self?.move_handler(by: 1) }
                 .with(key: "handler down", tip: "Run it later", enabled: has_handler),
              .button("Remove") { [weak self] in self?.remove_handler() }
                 .with(tip: "Remove the selected handler", enabled: has_handler)),
         member_view(has_handler), budget_view)
   }

   private func member_view(_ has_handler: Bool) -> Node
   {
      let choices = self.choices
      let picked = choices.first { $0.member == member } ?? choices.first
      let choice = Node.choice(Key.HOOK, choices.map(\.member.text), picked?.member.text) { [weak self] text in
         self?.member = choices.first { $0.member.text == text }?.member
         self?.is_per_foe = self?.is_own_member == true && self?.node?[EffectsPanel.PER_FOE_KEY].is_truthy == true
         self?.refresh()
      }

      return .group("Hook / point", .column(
         choice.with(tip: "The hook, move phase or ruleset point the handler runs on"),
         picked.map { Node.scroll(.label($0.help, .muted)).with(height: EffectsPanel.HELP_HEIGHT) },
         .check(Key.PER_FOE, is_per_foe) { [weak self] in self?.set_per_foe($0) }
            .with(tip: EffectsPanel.PER_FOE_TIP, enabled: is_editable && picked?.per_foe == true),
         .row(.button("Add handler") { [weak self] in self?.add_handler(picked) }
                 .with(tip: "Add a handler on the hook, phase or point picked above",
                       enabled: is_editable && picked != nil),
              .button("Set hook") { [weak self] in self?.set_member(picked?.member) }
                 .with(tip: "Move the selected handler to the hook, phase or point picked above",
                       enabled: has_handler && picked != nil))))
   }

   private static let HELP_HEIGHT = 130.0

   private var budget_view: Node
   {
      let lines = budget_lines.map { Node.label($0.text, $0.is_over ? .error : .normal) }
      return .group("Budget of the handler", .column(lines).with(key: Key.BUDGET))
   }

   private var budget_lines: [(text: String, is_over: Bool)]
   {
      guard is_editable, let handler, let reference else
      {
         return [("stack: -", false), ("events: -", false)]
      }

      guard let rows = try? LogicCheck.budgets(project, reference) else
      {
         return [("Fix the logic's errors to see its budget.", false)]
      }

      guard let found = rows.first(where: { $0.index == handler }) else
      {
         return [("stack: -", false), ("events: -", false)]
      }

      let hook = node.flatMap(EffectsPanel.member).flatMap { $0.word == "point" ? nil : EffectHooks.hook($0.name) }
      let engine = hook?.draws ?? ""
      return [("stack \(found.stack) / \(found.stack_limit)", found.stack > found.stack_limit),
              ("events \(found.events) / \(found.events_limit)", found.events > found.events_limit),
              ((found.draws ? "may draw random numbers" : "draws nothing itself") +
               (engine.isEmpty ? "" : "; the engine: \(engine)"), false),
              ((found.yields ? "events per step (it may yield)" : "events per run (no yield)") +
               (found.asks ? ", asks" : ""), false),
              ("locals \(found.locals) / \(found.locals_limit)", found.locals > found.locals_limit)]
   }

   // -- changes ------------------------------------------------------------------------------------------------------

   /// Changes a copy of the picked owner's tree and writes it; says whether it was taken.
   func change_tree(_ label: String, _ change: @escaping BlockEditor.Change) -> Bool
   {
      typed.finish()

      guard is_editable, let reference else
      {
         return false
      }

      return self.change(label)
      {
         let tree = try LogicOwners.tree(project, reference)
         _ = try change(tree)
         try LogicOwners.set_tree(project, reference, tree, label: label)
      }
   }

   /// Changes the handlers of the picked owner, and picks one of them.
   private func change_handlers(_ label: String, then next: Int?, _ change: @escaping (JsonArray) -> Void)
   {
      blocks.fields.finish()

      let is_done = change_tree(label)
      { tree in
         change(tree.array_or_new(EffectsPanel.HANDLERS_KEY))
         return nil
      }

      if is_done
      {
         handler = next
         blocks.clear()
         refresh()
      }
   }

   private func add_handler(_ picked: Choice?)
   {
      guard let picked else
      {
         return
      }

      let made = JsonObject([(picked.member.word, .string(picked.member.name)), ("body", [])])

      if picked.per_foe && is_per_foe
      {
         made[EffectsPanel.PER_FOE_KEY] = true
      }

      change_handlers("Add handler", then: handlers.count) { $0.append(.object(made)) }
   }

   /// Puts the picked handler on another hook; its code stays.
   private func set_member(_ member: Member?)
   {
      guard let member, let handler else
      {
         return
      }

      change_handlers("Set hook", then: handler) { list in
         let node = list[handler].object
         (LogicOwners.MEMBER_KEYS + [EffectsPanel.PER_FOE_KEY]).forEach { node?.remove($0) }
         node?[member.word] = .string(member.name)
      }
   }

   /// Whether the hook shown is the picked handler's own, and not one picked for a new one.
   private var is_own_member: Bool { node.flatMap(EffectsPanel.member) == member }

   private func set_per_foe(_ on: Bool)
   {
      guard let handler, is_own_member else
      {
         // For the handler Add makes.
         is_per_foe = on
         refresh()
         return
      }

      change_handlers("per_foe", then: handler) { $0[handler].object?.set(EffectsPanel.PER_FOE_KEY, on ? true : nil) }
   }

   private func remove_handler()
   {
      if let handler
      {
         change_handlers("Remove handler", then: nil) { $0.items.remove(at: handler) }
      }
   }

   private func move_handler(by delta: Int)
   {
      if let handler, handlers.indices.contains(handler + delta)
      {
         change_handlers("Move handler", then: handler + delta) { $0.items.swapAt(handler, handler + delta) }
      }
   }
}
