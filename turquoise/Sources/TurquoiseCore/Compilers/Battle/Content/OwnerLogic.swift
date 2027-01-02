/// Who owns a piece of effect code: a move, a passive, a status...
public struct OwnerKey: Hashable
{
   /// The effect language's word for the kind.
   public let kind: String

   public let name: String

   public init(_ kind: String, _ name: String)
   {
      self.kind = kind
      self.name = name
   }
}

/// What an owner's code does, as far as other checks and the opponents' choices read it (parts of the engine's
/// tools/battlec/content.py). The code is the effect compiler's tree.
enum OwnerLogic
{
   private static let SHARE_SHIFT = 8

   /// The fixed damage of a move.
   struct Hints
   {
      var fixed_amount = 0
      var fixed_levels = 0
      var fixed_fraction = 0
   }

   /// Every statement of a body and its blocks, in the order they are written.
   static func statements(_ body: JsonArray) -> [JsonObject]
   {
      return body.objects.flatMap { statement in
         [statement] + ["then", "else", "body"].compactMap(statement.array).flatMap(statements)
      }
   }

   /// Every statement of an owner's handlers.
   static func statements(of owner: JsonObject) -> [JsonObject]
   {
      return owner.objects("handlers").compactMap { $0.array("body") }.flatMap(statements)
   }

   /// Whether each damaging or status statement of a move does damage, in order.
   static func effects(of owner: JsonObject) -> (damage: Int, status: Int)
   {
      let words = statements(of: owner).compactMap { $0.text("stmt") }
      return (words.count { $0 == "damage" }, words.count { $0 == "inflict" })
   }

   /// The fixed damage a move's code deals.
   static func hints(of owner: JsonObject?) -> Hints
   {
      var found = Hints()

      for statement in owner.map(statements(of:)) ?? []
         where statement.text("stmt") == "damage_hp" && statement.text("who") == "target" &&
               statement["typed"].is_truthy
      {
         let amount = statement["amount"]

         if let number = amount.integer
         {
            found.fixed_amount += number
         }
         else if amount == ["ref": "user.level"]
         {
            found.fixed_levels += 1
         }
         else if found.fixed_fraction == 0
         {
            found.fixed_fraction = share_of_hit_points(amount)
         }
      }

      return found
   }

   /// The share in "max(1, target.hp * SHARE >> 8)", or 0 for anything else.
   private static func share_of_hit_points(_ value: Json) -> Int
   {
      let arguments = { (value: Json, key: String, word: String) -> [Json]? in
         guard let found = value.object, found.text(key) == word, let list = found.array("args"),
               list.count == BattleChecks.PAIR else
         {
            return nil
         }

         return list.items
      }

      guard let most = arguments(value, "call", "max"), most[0] == 1, let shift = arguments(most[1], "op", ">>"),
            shift[1] == .int(SHARE_SHIFT), let product = arguments(shift[0], "op", "*"),
            product[0] == ["ref": "target.hp"], let share = product[1].integer,
            (1...BattleChecks.Q8_ONE).contains(share) else
      {
         return 0
      }

      return share
   }
}
