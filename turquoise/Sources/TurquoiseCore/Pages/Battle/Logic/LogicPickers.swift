/// Builds a read of something in the battle, such as "holder.stat(attack)": what it is of, the field, and what the
/// field asks for.
struct ReadPicker
{
   enum Label
   {
      static let SUBJECT = "Of"
      static let FIELD = "Field"
      static let ARGUMENT = "Argument"
      static let INSERT = "Insert read"
   }

   private static let BATTLER = "battler"
   private static let GLOBAL = "global"

   /// What can be read besides the battlers, each with its group of fields.
   private static let OTHERS = [("move", "move"), ("field", "field"), ("side(holder)", "side"), ("side(other)", "side"),
                                ("(global)", GLOBAL)]

   private static let SUBJECTS = LogicLanguage.BATTLER_SUBJECTS.map { ($0, BATTLER) } + OTHERS

   /// The lists of names some arguments are of; others are named like their list.
   private static let LISTS = ["has": ["volatiles", "tags", "statuses"]]

   private static let INDEX = "index"
   private static let INDEX_NAMES = ["0", "1"]

   private var subject = 0
   private var field = 0
   private var argument: String?

   private var group: String { ReadPicker.SUBJECTS[subject].1 }

   /// The fields of what is picked, each with what it asks for.
   private var fields: [(name: String, reference: EffectReference)]
   {
      return (LogicLanguage.REFERENCES[group]?.entries).map { $0.map { ($0, $1) } } ?? []
   }

   private func names(_ lists: OrderedMap<String, [String]>) -> [String]
   {
      guard fields.indices.contains(field), let wanted = fields[field].reference.arg else
      {
         return []
      }

      var seen: Set<String> = []
      return wanted == ReadPicker.INDEX ? ReadPicker.INDEX_NAMES
             : (ReadPicker.LISTS[wanted] ?? [wanted]).flatMap { lists[$0] ?? [] }.filter { seen.insert($0).inserted }
   }

   /// The read as code.
   func text(_ lists: OrderedMap<String, [String]>) -> String
   {
      guard fields.indices.contains(field) else
      {
         return ""
      }

      let (name, reference) = fields[field]
      let head = group == ReadPicker.GLOBAL ? name : "\(ReadPicker.SUBJECTS[subject].0).\(name)"

      guard reference.arg != nil else
      {
         return head
      }

      let given = (argument ?? names(lists).first ?? "").trimmed
      return "\(head)(\(given.isEmpty ? "" : EffectFormatter.format_id(given)))"
   }

   /// - Parameters:
   ///   - change: takes the picker after a pick.
   ///   - insert: takes the read.
   func view(_ lists: OrderedMap<String, [String]>, change: @escaping (ReadPicker) -> Void,
             insert: @escaping (String) -> Void) -> Node
   {
      let set = { (edit: (inout ReadPicker) -> Void) in
         var next = self
         edit(&next)
         change(next)
      }
      let subjects = ReadPicker.SUBJECTS.map(\.0)
      let fields = self.fields.map { "\($0.name)  (\($0.reference.kind))" }
      let names = names(lists)
      let asks = self.fields.indices.contains(field) && self.fields[field].reference.arg != nil

      return .group("Values: read a field", .column(
         .row(Node(.choice(Choice(label: Label.SUBJECT, options: subjects, selected: subject) { index in
                 set { ($0.subject, $0.field, $0.argument) = (index, 0, nil) }
              })),
              Node(.choice(Choice(label: Label.FIELD, options: fields, selected: field) { index in
                 set { ($0.field, $0.argument) = (index, nil) }
              }))),
         asks ? .text(Label.ARGUMENT, argument ?? names.first ?? "", names: names) { name in
                   set { $0.argument = name }
                } : nil,
         .row(.label(text(lists), .mono).with(fills: true),
              .button(Label.INSERT) { insert(text(lists)) }
                 .with(tip: "Insert this read into the expression field being edited"))))
   }
}

/// Builds a call of a function of the effect language, such as "odds(1, 2, user)".
struct CallPicker
{
   enum Label
   {
      static let FUNCTION = "Function"
      static let COUNT = "Arguments"
      static let INSERT = "Insert call"
   }

   private static let COUNT_TIP = "odds(n, m) runs user on target; a third names the battler it is by, a fourth the " +
                                  "battler it is on"

   private var function = 0
   private var count: Int?

   private var picked: LogicLanguage.Function { LogicLanguage.FUNCTIONS[function] }

   /// The call as code.
   var text: String { (try? LogicLanguage.call(picked.name, count: count ?? picked.fewest)) ?? "" }

   func view(change: @escaping (CallPicker) -> Void, insert: @escaping (String) -> Void) -> Node
   {
      let set = { (edit: (inout CallPicker) -> Void) in
         var next = self
         edit(&next)
         change(next)
      }
      let signatures = LogicLanguage.FUNCTIONS.map(\.signature)
      let help = picked.help.isEmpty ? picked.signature : "\(picked.signature): \(picked.help)"

      return .group("Values: call a function", .column(
         .row(Node(.choice(Choice(label: Label.FUNCTION, options: signatures, selected: function) { index in
                 set { ($0.function, $0.count) = (index, nil) }
              })),
              .number(Label.COUNT, count ?? picked.fewest, picked.fewest...picked.most) { number in
                 set { $0.count = number }
              }.with(tip: CallPicker.COUNT_TIP, enabled: picked.most > picked.fewest)),
         .label(help, .muted),
         .row(.label(text, .mono).with(fills: true),
              .button(Label.INSERT) { insert(text) }
                 .with(tip: "Insert this call into the expression field being edited"))))
   }
}
