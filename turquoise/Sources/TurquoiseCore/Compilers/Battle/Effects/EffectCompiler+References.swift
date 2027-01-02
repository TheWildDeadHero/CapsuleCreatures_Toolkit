/// Battlers and references of effect code.
extension EffectCompiler
{
   static let SUBJECT_MOVE = 4
   static let SUBJECT_FIELD = 5
   static let SUBJECT_NONE = 6
   static let SUBJECT_BATTLER = 0x20
   static let SUBJECT_SIDE = 0x80

   /// The battler of a combination's first input.
   static let FIRST_INPUT = SUBJECT_BATTLER + 1

   private static let BYTE_MASK = 0xFF

   /// A reference with its names looked up.
   struct Read
   {
      enum Form
      {
         case field(Int)
         case has(kind: Int, id: Int)
         case role(Int, element: Int)

         /// Whether a battler would change with an item.
         case item(Int)
      }

      let form: Form
      let reference: EffectReference
      let subject: Int
   }

   // -- battlers -----------------------------------------------------------------------------------------------------

   /// The number of a battler's word.
   func subject(_ name: String, _ node: JsonObject) -> Int
   {
      if let found = EffectLanguage.BATTLER_SUBJECTS.firstIndex(of: name)
      {
         return found
      }

      if name.hasPrefix(EffectLanguage.INPUT_SUBJECT + ".")
      {
         return input_subject(name, node)
      }

      guard let local = locals.find(name) else
      {
         error("unknown-subject", node, ["name": .string(name)])
         return 0
      }

      if context.is_point
      {
         error("point-subject", node, ["name": .string(name)])
      }

      return EffectAssembler.LOCAL_SUBJECT + local.slot
   }

   /// The number of a combination's input: input.N, input.ROLE or input.METHOD.ROLE.
   private func input_subject(_ name: String, _ node: JsonObject) -> Int
   {
      if context.hook != EffectHooks.COMBINE
      {
         error("combine-context", node, ["what": .string(name)])
      }

      let which = String(name.dropFirst(EffectLanguage.INPUT_SUBJECT.count + 1))
      let index = which.utf8.allSatisfy(\.is_digit) ? Int(which) : catalog.slots("combine_slots")[which] ?? nil

      guard let index, (0..<EffectLanguage.MAX_COMBINE_INPUTS).contains(index) else
      {
         error("unknown-input", node, ["name": .string(name), "limit": .int(EffectLanguage.MAX_COMBINE_INPUTS),
                                       "roles": .string(catalog.known_slots("combine_slots"))])
         return EffectCompiler.FIRST_INPUT
      }

      return EffectCompiler.FIRST_INPUT + index
   }

   /// The slot of a combination's item.
   private func item_slot(_ name: String, _ node: JsonObject) -> Int
   {
      if context.hook != EffectHooks.COMBINE
      {
         error("combine-context", node, ["what": .string("field.\(EffectReferences.COMBINE_ITEM)")])
      }

      guard let index = catalog.slots("combine_items")[name] ?? nil else
      {
         error("unknown-item-slot", node, ["name": .string(name),
                                           "roles": .string(catalog.known_slots("combine_items"))])
         return 0
      }

      return index
   }

   // -- references ---------------------------------------------------------------------------------------------------

   /// What a reference starts with and the field after it. An input of a combination is one start.
   func split(_ reference: String) -> (head: String, field: String?)
   {
      var parts = reference.split(separator: ".", omittingEmptySubsequences: false).map(String.init)
      var head = parts.removeFirst()

      if head == EffectLanguage.INPUT_SUBJECT, !parts.isEmpty
      {
         let which = parts.removeFirst()
         head += ".\(which)"

         // The role of one method wins over a field of the same name.
         if let role = parts.first, catalog.number("combine_slots", "\(which).\(role)") != nil
         {
            head += ".\(role)"
            parts.removeFirst()
         }
      }

      return (head, parts.isEmpty ? nil : parts.joined(separator: "."))
   }

   /// Looks up what a reference reads; nil when that failed, which is reported.
   func resolve(_ node: JsonObject) -> Read?
   {
      let name = node.text("ref")!
      let (head, field) = split(name)

      guard let field else
      {
         guard let reference = EffectReferences.GLOBAL[name] else
         {
            error("unknown-ref", node, ["ref": .string(name)])
            return nil
         }

         if context.is_point, name == "dealt" || name == "owner"
         {
            error("pure", node, ["what": .string("reading \(name)")])
         }

         return read_field(reference, EffectCompiler.SUBJECT_NONE, node)
      }

      guard let subject = subject(ofHead: head, field, node) else
      {
         return nil
      }

      guard let reference = EffectReferences.table(head)[field] else
      {
         error("unknown-ref", node, ["ref": .string(name)])
         return nil
      }

      if reference.has != nil
      {
         return read_has(reference, subject, node)
      }

      switch field
      {
         case "role":
            return read_role(reference, subject, node)

         case EffectReferences.TRANSFORMS_WITH:
            guard let item = node.text("arg"), !node.has("index") else
            {
               needs(node, "needs an item name")
               return nil
            }

            return Read(form: .item(number("items", item, node, "item", limit: EffectLanguage.MAX_ID16)),
                        reference: reference, subject: subject)

         default:
            return read_field(reference, subject, node)
      }
   }

   private func needs(_ node: JsonObject, _ what: String)
   {
      error("ref-arg", node, ["ref": node["ref"], "need": .string(what)])
   }

   private func subject(ofHead head: String, _ field: String, _ node: JsonObject) -> Int?
   {
      switch head
      {
         case "move":
            return EffectCompiler.SUBJECT_MOVE

         case "field":
            if field == EffectReferences.STEP_EFFECT
            {
               if context.hook != EffectHooks.STEPS
               {
                  error("steps-context", node)
               }

               return EffectCompiler.SUBJECT_NONE
            }

            if field == EffectReferences.COMBINE_METHOD || field == EffectReferences.COMBINE_INPUTS
            {
               if context.hook != EffectHooks.COMBINE
               {
                  error("combine-context", node, ["what": .string("field.\(field)")])
               }

               return EffectCompiler.SUBJECT_NONE
            }

            return EffectCompiler.SUBJECT_FIELD

         case "side":
            guard let battler = node.text("of") else
            {
               needs(node, "needs side(subject)")
               return nil
            }

            return subject(battler, node) | EffectCompiler.SUBJECT_SIDE

         default:
            return subject(head, node)
      }
   }

   private func read_role(_ reference: EffectReference, _ subject: Int, _ node: JsonObject) -> Read?
   {
      guard let name = node.text("arg") else
      {
         needs(node, "needs a role name")
         return nil
      }

      guard let role = catalog.role(name) else
      {
         error("unknown-id", node, ["what": "role", "name": .string(name)])
         return nil
      }

      return Read(form: .role(role & EffectCompiler.BYTE_MASK, element: node.integer("index") ?? 0),
                  reference: reference, subject: subject)
   }

   /// The name of what one name of a list is.
   private static func single(_ list: String) -> String
   {
      var name = list[...]

      while name.last == "s"
      {
         name.removeLast()
      }

      return String(name.map { $0 == "_" ? " " : $0 })
   }

   private func read_field(_ reference: EffectReference, _ subject: Int, _ node: JsonObject) -> Read
   {
      return Read(form: .field(field_argument(reference, node)), reference: reference, subject: subject)
   }

   private func field_argument(_ reference: EffectReference, _ node: JsonObject) -> Int
   {
      let given = node["arg"]

      if node.has("index")
      {
         needs(node, "takes one argument")
      }

      guard let wanted = reference.arg else
      {
         if !given.is_null
         {
            needs(node, "takes no argument")
         }

         return 0
      }

      guard !given.is_null else
      {
         needs(node, "needs an argument (\(wanted))")
         return 0
      }

      if wanted == "index"
      {
         guard let slot = given.integer, (0..<EffectLanguage.MAX_ACTION_ARGS).contains(slot) else
         {
            needs(node, "takes a slot number 0-\(EffectLanguage.MAX_ACTION_ARGS - 1)")
            return 0
         }

         return slot
      }

      guard let name = given.text else
      {
         needs(node, "takes a name (\(wanted))")
         return 0
      }

      switch wanted
      {
         case "combine_items":
            return item_slot(name, node)

         case "counters", "words":
            return volatile_slot(name, wanted, node)

         default:
            return number(wanted, name, node, EffectCompiler.single(wanted))
      }
   }

   /// The place of a volatile condition's counter or word.
   private func volatile_slot(_ name: String, _ wanted: String, _ node: JsonObject) -> Int
   {
      if let slot = (wanted == "counters" ? catalog.counters : catalog.words)[name]
      {
         return slot
      }

      _ = number("volatiles", name, node, "volatile")

      if catalog.number("volatiles", name) != nil
      {
         needs(node, "needs a volatile with a \(wanted.dropLast()) (\(JsonText.repr(name)) has none)")
      }

      return 0
   }

   private func read_has(_ reference: EffectReference, _ subject: Int, _ node: JsonObject) -> Read?
   {
      guard let name = node.text("arg") else
      {
         needs(node, "needs a name")
         return nil
      }

      let read = { (kind: String, id: Int) in
         Read(form: .has(kind: EffectReferences.has_number(kind), id: id), reference: reference, subject: subject)
      }

      guard reference.has == "?" else
      {
         let kind = reference.has!
         return read(kind, number(reference.arg!, name, node, kind.replacing("_", with: " ")))
      }

      guard let found = EffectLanguage.HAS_LOOKUP.first(where: { catalog.number($0.list, name) != nil }) else
      {
         error("unknown-id", node, ["what": "volatile, tag or status", "name": .string(name)])
         return nil
      }

      return read(found.kind, number(found.list, name, node, found.kind))
   }

   /// Writes the instruction of a read.
   func emit(_ read: Read)
   {
      switch read.form
      {
         case .has(let kind, let id):
            program.assembler.emit("Has", kind, read.subject, id)

         case .role(let role, let element):
            program.assembler.emit("RoleGet", read.subject, role, element)

         case .item(let item):
            program.assembler.push(item)
            program.assembler.emit("TransformsWith", read.subject)

         case .field(let argument):
            program.assembler.emit("Get", EffectReferences.number(read.reference.ref!), read.subject, argument)
      }
   }
}
