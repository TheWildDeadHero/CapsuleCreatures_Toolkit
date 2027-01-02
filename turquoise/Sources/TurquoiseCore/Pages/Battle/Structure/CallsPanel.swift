/// The contacts: lists of creatures kept outside the party, and the methods that reach one of them.
final class CallsPanel: BattlePanel
{
   static let NONE = "(none)"

   /// The level of the preview's contact to begin with, and the highest.
   private static let PREVIEW_LEVEL = 10
   static let MAX_LEVEL = Int(UInt8.max)

   private static let EVENT_LABELS = ["ring": "A call rings", "arrive": "A contact arrived",
                                      "lose": "A contact was lost"]

   /// The picked list and the picked method.
   var picked: [CallEdits.Kind: String] = [:]

   /// The picked change, and what the next one has.
   var change_row: Int?
   var moment: String?
   var role: String?
   var new_value = ""

   /// The preview's contact.
   var species: String?
   var level = PREVIEW_LEVEL

   override var id: String { "calls" }
   override var title: String { "Contacts" }
   override var group: BattleGroup { .structure }

   override func pick(_ entry: String) -> Bool
   {
      guard let kind = CallEdits.Kind.allCases.first(where: { CallEdits.names(project, $0).contains(entry) }) else
      {
         return false
      }

      picked[kind] = entry
      return true
   }

   /// The key of a control that both halves of the page have.
   static func key(_ kind: CallEdits.Kind, _ label: String) -> String { "\(kind.word) \(label)" }

   override func view() -> Node
   {
      let note = "A contact list keeps creatures outside the party and the boxes; a call method is a rule for " +
                 "reaching one of them. What they are (a phone, letters, a whistle) is the game's: scripts use them " +
                 "with `contact`. Values are numbers or expressions over the contact (callee), the first party " +
                 "member (caller), the call, the context values, flags and variables."

      return .column(
         .label(note, .muted),
         .split(is_horizontal: true,
                .scroll(.column(.group("Contact lists", lists), .group("Events (scripts)", events)))
                   .with(fills: true),
                .scroll(.group("Call methods", methods)).with(fills: true)).with(fills: true),
         compile_line)
   }

   // -- both halves --------------------------------------------------------------------------------------------------

   /// The chooser of a list or method, the buttons that change which there are, and its name.
   func entry_row(_ kind: CallEdits.Kind, may_add: Bool) -> Node
   {
      let names = CallEdits.names(project, kind)
      picked[kind] = BattlePanel.kept(picked[kind], in: names)
      let name = picked[kind]
      let most = (try? CallEdits.most(kind)) ?? names.count
      let word = kind.word

      let button = { (label: String, tip: String, is_on: Bool, run: @escaping () -> Void) in
         Node.button(label, run).with(key: CallsPanel.key(kind, label), tip: tip, enabled: is_on)
      }

      return .column(
         .choice(word.prefix(1).uppercased() + word.dropFirst(), names, name)
         { [weak self] in
            self?.picked[kind] = $0
            self?.change_row = nil
            self?.refresh()
         }.with(enabled: name != nil),
         .row(button("Add", "Add a \(word) after the others", may_add && names.count < most)
              { [weak self] in self?.add(kind) },
              button("Remove", "Remove this \(word)", name != nil) { [weak self] in self?.remove(kind) },
              button("Up", "Move this \(word) up", name != nil && name != names.first)
              { [weak self] in self?.move(kind, by: -1) },
              button("Down", "Move this \(word) down", name != nil && name != names.last)
              { [weak self] in self?.move(kind, by: 1) }),
         .text("Name", name ?? "") { [weak self] in self?.rename(kind, $0.trimmed) }
            .with(key: CallsPanel.key(kind, "Name"), enabled: name != nil))
   }

   private func add(_ kind: CallEdits.Kind)
   {
      change("Add \(kind.word)")
      {
         let name = CallEdits.new_name(project, kind)
         try kind == .lists ? CallEdits.add_list(project, name) : CallEdits.add_method(project, name)
         picked[kind] = name
      }
   }

   private func remove(_ kind: CallEdits.Kind)
   {
      if let name = picked[kind]
      {
         change("Remove \(kind.word)") { try CallEdits.remove(project, kind, name) }
      }
   }

   private func rename(_ kind: CallEdits.Kind, _ name: String)
   {
      if let old = picked[kind], name != old
      {
         change("Rename \(kind.word)")
         {
            _ = try CallEdits.rename(project, kind, old, to: name)
            picked[kind] = name
         }
      }
   }

   private func move(_ kind: CallEdits.Kind, by delta: Int)
   {
      if let name = picked[kind]
      {
         change("Move \(kind.word)") { try CallEdits.move(project, kind, name, by: delta) }
      }
   }

   /// A field for a number or an expression.
   func value(_ key: String, _ label: String, _ value: String, hint: String = "", enabled: Bool = true,
              _ set: @escaping (String) -> Void) -> Node
   {
      let words = CallEdits.RECORD_WORDS.map { "\($0).ROLE" } + CallEdits.CALL_WORDS + ["flag.NAME", "var.NAME"]

      return .text(label, value, placeholder: hint) { text in
         if text.trimmed != value
         {
            set(text)
         }
      }.with(key: key, tip: hint.isEmpty ? nil : words.joined(separator: ", "), enabled: enabled)
   }

   // -- lists --------------------------------------------------------------------------------------------------------

   private var lists: Node
   {
      let row = entry_row(.lists, may_add: true)

      guard let name = picked[.lists], let list = try? CallValues.list(project, name) else
      {
         return row
      }

      return .column(
         row,
         value(CallsPanel.key(.lists, "Label"), "Label", list.label)
         { [weak self] in
            self?.set_list(name, .label, .string($0))
         },
         .number("Holds", list.capacity, 1...CallEdits.MAX_CAPACITY)
         { [weak self] in
            if $0 != list.capacity
            {
               self?.set_list(name, .capacity, .int($0))
            }
         },
         value("Accepts", "Accepts", list.accepts, hint: "(every creature) or e.g. alike < 2")
         { [weak self] in
            self?.set_list(name, .accepts, .string($0))
         })
   }

   private func set_list(_ name: String, _ key: CallValues.ListKey, _ value: Json)
   {
      change("Set contact list") { try CallValues.set_list(project, name, key, value) }
   }

   private var events: Node
   {
      let scripts = CallEdits.script_choices(project)
      let has_list = picked[.lists] != nil

      return .column(CallEdits.EVENTS.map { event in
         let given = CallEdits.script(project, of: event)
         let choices = [CallsPanel.NONE] + scripts + (given.isEmpty || scripts.contains(given) ? [] : [given])

         return .choice(CallsPanel.EVENT_LABELS[event] ?? event, choices, given.isEmpty ? CallsPanel.NONE : given)
         { [weak self] picked in
            let script = picked == CallsPanel.NONE ? "" : picked

            if script != given
            {
               self?.change("Script of an event")
               {
                  try self.map { try CallEdits.set_script($0.project, of: event, script.isEmpty ? nil : script) }
               }
            }
         }.with(enabled: has_list)
      })
   }
}
