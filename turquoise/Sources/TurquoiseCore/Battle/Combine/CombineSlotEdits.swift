/// The inputs of a way to combine creatures: how many, what each takes and what it is called. Changes run inside
/// `BattleProject.edit`.
public enum CombineSlotEdits
{
   private static let INPUTS_KEY = "inputs"
   private static let SLOTS_KEY = "slots"
   private static let ROLE_KEY = "role"
   private static let REQUIRES_KEY = "requires"
   private static let AFTERWARDS_KEY = "afterwards"
   private static let ITEM_KEY = CombineRecord.ITEM_KEY
   private static let QUANTITY_KEY = CombineRecord.QUANTITY_KEY

   /// The word for every item of an item slot, and for every input of a recipe.
   public static let ANY_WORD = CombineMethod.ANY_MATCHER

   // -- reading ------------------------------------------------------------------------------------------------------

   /// Whether a slot takes an item from the bag.
   public static func is_item(_ slot: JsonObject) -> Bool { slot.has(ITEM_KEY) }

   /// What may happen to a slot's own input; an item can't be changed.
   public static func afterwards_choices(is_item: Bool) -> [String]
   {
      return is_item ? CombineRecord.AFTERWARDS : CombineRecord.SLOT_AFTERWARDS
   }

   /// The items an item slot takes, as the manifest names them.
   static func items(of slot: JsonObject) -> [String]
   {
      let given = slot[ITEM_KEY]
      return given.array?.items.map(\.words) ?? (given.is_null ? [] : [given.words])
   }

   /// The items of the battle one slot takes.
   public static func item_choices(_ project: BattleProject, _ slot: JsonObject) -> [String]
   {
      let given = items(of: slot)
      return given == [ANY_WORD] ? project.rows("items").map { $0["name"].words } : given
   }

   private static func slot(_ project: BattleProject, _ name: String, _ index: Int) throws -> JsonObject
   {
      let slots = CombineEdits.slots(of: try CombineEdits.method(project, name))

      guard slots.indices.contains(index) else
      {
         throw DocumentError("slot \(index): \(name) has slots 0 to \(slots.count - 1)")
      }

      return slots[index]
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   /// Writes how many inputs a method takes; slots are added, or taken from the end.
   public static func set_count(_ project: BattleProject, _ name: String, _ least: Int, _ most: Int) throws
   {
      try CombineEdits.check_count(least, most)
      let method = try CombineEdits.method(project, name)

      try project.guarded {
         let inputs = method.child_or_new(INPUTS_KEY)
         let slots = inputs.array_or_new(SLOTS_KEY)
         var roles = CombineEdits.roles(of: method)

         while slots.count < most
         {
            roles.append(CombineEdits.free_role(roles, count: most))
            slots.items.append(.object(JsonObject([(ROLE_KEY, .string(roles.last!))])))
         }

         slots.items.removeLast(slots.count - most)
         inputs["count"] = least == most ? .int(least) : .integers([least, most])
      }
   }

   /// Writes what a slot takes: some items from the bag, or a creature without them. What only the other kind of slot
   /// has goes.
   public static func set_items(_ project: BattleProject, _ name: String, _ index: Int, _ items: [String]?) throws
   {
      let slot = try slot(project, name, index)

      try project.guarded {
         guard let items else
         {
            slot.remove(ITEM_KEY)
            slot.remove(QUANTITY_KEY)
            return
         }

         slot[ITEM_KEY] = items.count == 1 ? .string(items[0]) : .strings(items)
         slot.remove(REQUIRES_KEY)

         if slot.has(AFTERWARDS_KEY), !CombineRecord.AFTERWARDS.contains(slot.text(AFTERWARDS_KEY) ?? "")
         {
            slot.remove(AFTERWARDS_KEY)
         }
      }
   }

   /// Writes how many items a slot takes: a number or an expression; nothing is one.
   public static func set_quantity(_ project: BattleProject, _ name: String, _ index: Int, _ given: String?) throws
   {
      let slot = try slot(project, name, index)
      let value = CombineText.number_or_name(given?.trimmed ?? "")
      let is_one = value.text == "" || value.integer == 1

      guard is_one || is_item(slot) else
      {
         throw DocumentError("slot \(index) takes a record: only an item slot has a quantity")
      }

      try project.guarded { slot.set(QUANTITY_KEY, is_one ? .none : .some(value)) }
   }

   /// Writes what happens to a slot's own input; without it the method's word counts.
   public static func set_afterwards(_ project: BattleProject, _ name: String, _ index: Int,
                                     _ afterwards: String?) throws
   {
      let slot = try slot(project, name, index)

      if let afterwards
      {
         try CombineEdits.check_choice(afterwards, afterwards_choices(is_item: is_item(slot)), "afterwards")
      }

      try project.guarded { slot.set(AFTERWARDS_KEY, afterwards.map(Json.string)) }
   }

   /// The move sources and lists of a method that read one slot follow its new name.
   private static func follow_sources(_ method: JsonObject, _ old: String, to new: String) -> [String]
   {
      var walk = ReferenceWalk(old, to: new)
      let place = "\(CombineEdits.KEY) \(method[NamedRecords.NAME_KEY].words)"
      CombineMoveEdits.sources(of: method).forEach {
         walk.value($0, "from", "\(place): move source \($0["kind"].words) from")
      }
      CombineListEdits.lists(of: method).forEach { walk.value($0, "from", "\(place): list \($0["role"].words) from") }
      return walk.found
   }

   /// Everything that reads a slot follows its new name. Effect code that names no method reads the slots of all of
   /// them, so it follows when no other method has the name.
   private static func follow(_ project: BattleProject, _ method: JsonObject, _ old: String,
                              to new: String) throws -> [String]
   {
      let name = method[NamedRecords.NAME_KEY].words
      var walk = ReferenceWalk(old, to: new)

      walk.words(ExpressionPlaces.values(of: method)) { word, _ in
         ExpressionWords.parts(word).flatMap { $0.head == old ? "\(new).\($0.tail)" : nil }
      }

      let places = walk.found + follow_sources(method, old, to: new) +
                   (try CombineEdits.follow_role(project, "\(name).\(old)", to: "\(name).\(new)"))

      let others = CombineEdits.methods(project).filter { $0 !== method }
      let is_shared = others.contains { CombineEdits.roles(of: $0).contains(old) }
      return try places + (is_shared ? [] : CombineEdits.follow_role(project, old, to: new))
   }

   /// Renames a slot; the method's expressions and the effect code follow.
   /// - Returns: the places that followed.
   public static func rename(_ project: BattleProject, _ name: String, _ index: Int,
                             to given: String) throws -> [String]
   {
      let method = try CombineEdits.method(project, name)
      let slot = try slot(project, name, index)
      let (old, new) = (slot.get(ROLE_KEY, missing: "").words, given.trimmed)

      guard new == old || !CombineEdits.roles(of: method).contains(new) else
      {
         throw DocumentError("slot role \(JsonText.repr(new)) is taken")
      }

      return try project.guarded {
         guard !new.isEmpty, new != old else
         {
            return []
         }

         slot[ROLE_KEY] = .string(new)
         return try follow(project, method, old, to: new)
      }
   }

   /// Writes the condition a slot's creature must meet; nothing is none.
   public static func set_requires(_ project: BattleProject, _ name: String, _ index: Int, _ given: String) throws
   {
      let slot = try slot(project, name, index)
      let text = given.trimmed
      try project.guarded { slot.set(REQUIRES_KEY, text.isEmpty ? .none : .some(.string(text))) }
   }
}
