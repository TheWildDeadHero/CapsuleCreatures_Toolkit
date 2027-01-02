/// Follows renames into the combination methods: their recipes, results, tables and expressions.
enum CombineReferences
{
   private static let TYPE = CombineScope.INPUT_PARTS[2]
   private static let METHODS = CombineRecord.COMBINE_KEY

   private static func place(_ method: JsonObject) -> String { "\(METHODS) \(method["name"].words)" }

   private static func recipe(_ rule: JsonObject) -> JsonArray? { rule.array("recipe") }

   private static func tables(_ method: JsonObject) -> [(String, JsonObject)]
   {
      return (method.child("tables")?.entries).map(Array.init)?.compactMap { name, table in
         table.object.map { (name, $0) }
      } ?? []
   }

   /// What a species field or a part may follow: the slot roles, the candidate and the result.
   private static func is_record(_ head: String, _ place: ExpressionPlace) -> Bool
   {
      return place.roles.contains(head) || head == CombineScope.CANDIDATE || head == CombineScope.RESULT
   }

   /// Exact words, in every expression and condition.
   private static func words(_ data: JsonObject, _ walk: inout ReferenceWalk, _ old: String, _ new: String)
   {
      walk.words(ExpressionPlaces.combination(data, with_conditions: true)) { word, _ in word == old ? new : nil }
   }

   /// PREFIX.OLD words, a part after a record's name.
   private static func parts(_ data: JsonObject, _ walk: inout ReferenceWalk, _ old: String, _ new: String,
                             _ is_prefix: (String, ExpressionPlace) -> Bool)
   {
      walk.words(ExpressionPlaces.combination(data, with_conditions: false))
      { word, place in
         guard let (head, tail) = ExpressionWords.parts(word), tail == old, is_prefix(head, place) else
         {
            return nil
         }

         return "\(head).\(new)"
      }
   }

   /// The rename of an entry of a list: only species, types and items are named here.
   static func follow_entry(_ data: JsonObject, _ kind: String, _ old: String, to new: String?) -> [String]
   {
      switch kind
      {
         case "items":
            return follow_item(data, old, to: new)

         case "species":
            return follow_species(data, old, to: new)

         case "types":
            return follow_type(data, old, to: new)

         default:
            return []
      }
   }

   private static func follow_species(_ data: JsonObject, _ old: String, to new: String?) -> [String]
   {
      var walk = ReferenceWalk(old, to: new)

      for method in ExpressionPlaces.methods(data)
      {
         for (index, rule) in method.objects("results").enumerated()
         {
            walk.items(recipe(rule), "\(place(method)): rule \(index) recipe")
            walk.value(rule, "result", "\(place(method)): rule \(index) result")
         }
      }

      let word = { ExpressionWords.word(CombineScope.SPECIES_WORD, $0) }
      words(data, &walk, word(old), word(new ?? old))
      return walk.found
   }

   private static func follow_type(_ data: JsonObject, _ old: String, to new: String?) -> [String]
   {
      var walk = ReferenceWalk(old, to: new)

      for method in ExpressionPlaces.methods(data)
      {
         for (index, rule) in method.objects("results").enumerated()
         {
            recipe(rule)?.objects.forEach { walk.value($0, TYPE, "\(place(method)): rule \(index) recipe") }
         }

         for (name, table) in tables(method) where table.text("key") == TYPE
         {
            table.array("cells")?.arrays.forEach { walk.any_item($0, "\(place(method)): table \(name)") }
         }
      }

      let word = { ExpressionWords.word(CombineScope.TYPE_WORD, $0) }
      words(data, &walk, word(old), word(new ?? old))

      // has_type.NAME: bare in a condition, after a record's name in an expression.
      let before = CombineScope.has_type_word(old)
      let after = CombineScope.has_type_word(new ?? old)

      walk.words(ExpressionPlaces.combination(data, with_conditions: true))
      { word, place in
         if word == before
         {
            return after
         }

         guard let (head, tail) = ExpressionWords.parts(word), tail == before, is_record(head, place) else
         {
            return nil
         }

         return "\(head).\(after)"
      }

      return walk.found
   }

   private static func follow_item(_ data: JsonObject, _ old: String, to new: String?) -> [String]
   {
      var walk = ReferenceWalk(old, to: new)

      for method in ExpressionPlaces.methods(data)
      {
         for (index, slot) in ExpressionPlaces.slots(of: method).enumerated()
         {
            let label = "\(place(method)): slot \(index) item"
            walk.value(slot, "item", label)
            walk.any_item(slot.array("item"), label)
         }

         for (index, rule) in method.objects("results").enumerated()
         {
            recipe(rule)?.objects.forEach { walk.value($0, "item", "\(place(method)): rule \(index) recipe") }
         }
      }

      return walk.found
   }

   /// A species field's rename: RECORD.FIELD and FIELD.VALUE words, table keys, matchers and pick orders.
   static func follow_species_field(_ data: JsonObject, _ old: String, to new: String?) -> [String]
   {
      var walk = ReferenceWalk(old, to: new)
      parts(data, &walk, old, new ?? old, is_record)

      let value_words = { (word: String, place: ExpressionPlace) -> String? in
         guard let (head, tail) = ExpressionWords.parts(word), head == old, !is_record(head, place) else
         {
            return nil
         }

         return "\(new ?? old).\(tail)"
      }

      for method in ExpressionPlaces.methods(data)
      {
         // The conditions are read with the method's roles here.
         let roles = Set(ExpressionPlaces.roles(of: method))
         let conditions = ExpressionPlaces.conditions(of: method).map {
            ExpressionPlace(holder: $0.holder, key: $0.key, label: $0.label, roles: roles)
         }
         walk.words(ExpressionPlaces.values(of: method) + conditions, value_words)

         for (name, table) in tables(method)
         {
            walk.value(table, "key", "\(place(method)): table \(name) key")
         }

         for (index, rule) in method.objects("results").enumerated()
         {
            for matcher in recipe(rule)?.objects ?? [] where matcher.has(old)
            {
               walk.found.append("\(place(method)): rule \(index) recipe")

               if let new
               {
                  let value = matcher[old]
                  matcher.remove(old)
                  matcher[new] = value
               }
            }

            walk.value(rule.child("pick"), "order", "\(place(method)): rule \(index) pick order")
         }
      }

      walk.words(ExpressionPlaces.nurseries(data), value_words)
      walk.words(ExpressionPlaces.calls(data), value_words)
      return walk.found
   }

   /// A species field value's rename: FIELD.VALUE words, the cells of the field's tables and field matchers.
   static func follow_field_value(_ data: JsonObject, field: String, _ old: String, to new: String?) -> [String]
   {
      var walk = ReferenceWalk(old, to: new)
      words(data, &walk, "\(field).\(old)", "\(field).\(new ?? old)")

      for method in ExpressionPlaces.methods(data)
      {
         for (name, table) in tables(method) where table.text("key") == field
         {
            table.array("cells")?.arrays.forEach { walk.any_item($0, "\(place(method)): table \(name)") }
         }

         for (index, rule) in method.objects("results").enumerated()
         {
            recipe(rule)?.objects.forEach { walk.value($0, field, "\(place(method)): rule \(index) recipe") }
         }
      }

      return walk.found
   }

   /// A record role's rename: ROLE.R and its halves after every slot role, and the lists of the role.
   static func follow_role(_ data: JsonObject, _ old: String, to new: String?) -> [String]
   {
      var walk = ReferenceWalk(old, to: new)

      for (before, after) in zip(FieldReferences.role_words(old), FieldReferences.role_words(new ?? old))
      {
         parts(data, &walk, before, after) { $1.roles.contains($0) }
      }

      for method in ExpressionPlaces.methods(data)
      {
         for (index, list) in method.objects("lists").enumerated()
         {
            ["role", "amounts"].forEach { walk.value(list, $0, "\(place(method)): list \(index) \($0)") }
         }
      }

      return walk.found
   }

   /// A context value's rename, or one of its value names': the bare word.
   static func follow_context(_ data: JsonObject, _ old: String, to new: String?) -> [String]
   {
      var walk = ReferenceWalk(old, to: new)
      words(data, &walk, old, new ?? old)
      return walk.found
   }

   /// A battle message's rename: the messages the methods show.
   static func follow_message(_ data: JsonObject, _ old: String, to new: String?) -> [String]
   {
      var walk = ReferenceWalk(old, to: new)

      for method in ExpressionPlaces.methods(data)
      {
         let messages = method.child("messages")
         messages?.keys.forEach { walk.value(messages, $0, "\(place(method)): messages.\($0)") }
      }

      return walk.found
   }

   /// The messages of the methods that take items, which may name the item.
   static func messages_with_items(_ data: JsonObject) -> Set<String>
   {
      let methods = ExpressionPlaces.methods(data).filter { method in
         ExpressionPlaces.slots(of: method).contains { $0.has(CombineRecord.ITEM_KEY) }
      }

      return Set(methods.flatMap { $0.child("messages")?.entries.compactMap(\.1.text) ?? [] })
   }
}
