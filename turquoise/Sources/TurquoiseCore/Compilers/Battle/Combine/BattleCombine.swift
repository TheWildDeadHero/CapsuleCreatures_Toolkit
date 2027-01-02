/// The ways to combine creatures of a battle (the engine's tools/battlec/combine.py, compile_combine).
public struct BattleCombine
{
   public private(set) var methods: [CombineMethod] = []

   /// The expressions of the methods, the nurseries and the calls.
   public internal(set) var exprs = CombineExpressions()

   /// The moves each species may get by a combination.
   public let combine_moves: [[Int]]

   /// The first species each species grew from.
   public internal(set) var base: [Int] = []

   public private(set) var slot_roles: OrderedMap<String, Int?> = OrderedMap()

   /// What a condition over one creature reads; nil without methods and calls.
   var scope: WhenScope?

   /// The structure's eggs and nurseries.
   public internal(set) var eggs: BattleEggs?
   public internal(set) var nurseries: [BattleNursery] = []

   /// What the section's checks read.
   struct Context
   {
      let content: CombineScope.Content
      let layout: RecordLayout
      let stats: [BattleStats.Stat]
      let messages: [String?]
      let max_inputs: Int
      let refs: [FieldActions.GameReference]
      let texts: BattleTexts
   }

   /// Reads the methods; their conditions join the growth conditions.
   init(_ battle: JsonObject, _ growth: inout BattleGrowth, _ context: Context, structure_where: String,
        _ where_: String) throws
   {
      let records = try CombineRecord.records(battle[CombineRecord.COMBINE_KEY], max_inputs: context.max_inputs,
                                              structure_where)
      combine_moves = try CombineMoves.combine_moves(battle.array("species")?.items ?? [], context.content, where_)

      guard !records.isEmpty else
      {
         return
      }

      let requirement = CombineScope.requirement(growth.scope, context.content, context.refs)
      var reader = CombineMethod.Reader(content: context.content, layout: context.layout, stats: context.stats,
                                        messages: context.messages, texts: context.texts, when: growth.scope,
                                        record: requirement, growth: growth)
      methods = try records.enumerated().map {
         try CombineMethod($1, &reader, "\(structure_where): \(CombineRecord.COMBINE_KEY)[\($0)] (\($1.name))")
      }
      growth = reader.growth
      exprs = reader.expressions
      scope = requirement
      base = BattleCombine.base_stages(growth)
      slot_roles = CombineRecord.slot_roles(records)
   }

   /// The first species each species grew from: the changes followed backwards.
   static func base_stages(_ growth: BattleGrowth) -> [Int]
   {
      let count = growth.species.count
      var parents = [Int?](repeating: nil, count: count)

      for (index, species) in growth.species.enumerated()
      {
         for transform in species.transforms where parents[transform.into] == nil && transform.into != index
         {
            parents[transform.into] = index
         }
      }

      return (0..<count).map { index in
         var (found, steps) = (index, 0)

         while let parent = parents[found], steps < count
         {
            (found, steps) = (parent, steps + 1)
         }

         return found
      }
   }
}
