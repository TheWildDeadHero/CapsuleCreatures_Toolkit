/// A combination tried out on the page: what some creatures and items would give, and that as a line.
public struct CombineOutcome
{
   /// How a line says who picks, in the order of the choosers after the first.
   private static let CHOOSER_WORDS = ["player": "the player picks one", "random": "a draw picks one",
                                       "best": "the highest weight"]

   public let result: CombinePreview.Result

   /// The moves the result may choose from, and what its lists offer.
   public let moves: [String]
   public let lists: [CombinePreview.Offer]

   /// Who picks among the results.
   public let chooser: String

   /// Tries a combination out.
   /// - Parameter given: the inputs: a record for a creature, {"item": NAME} for an item, which may say how many
   ///   the bag has ("held").
   public static func of(_ project: BattleProject, _ name: String, _ given: [JsonObject],
                         _ state: CombineText.State = CombineText.State()) throws -> CombineOutcome
   {
      let battle: CompiledBattle

      do
      {
         battle = try project.compiled()
      }
      catch
      {
         throw DocumentError("the battle data does not compile: \(words(for: error))")
      }

      let preview = try CombinePreview(battle, name, context: state.context.dictionary,
                                       game: state.game.dictionary)
      var result = try preview.result(given)
      let moves = try result.species.map { try preview.moves(for: $0, given) } ?? []
      let lists = try result.species.map { try preview.offers(for: $0, given) } ?? []

      let group_name = { (group: Int?, rule: Int?) -> String? in
         guard let group, let rule, let table = preview.method.rules[rule].table else
         {
            return nil
         }

         let names = CombineTableEdits.key_values(project, preview.method.table(table).key)
         return names.indices.contains(group) ? names[group] : "\(group)"
      }

      result.group_name = group_name(result.group, result.rule)
      result.options.indices.forEach {
         result.options[$0].group_name = group_name(result.options[$0].group, result.options[$0].rule)
      }

      let chooser = CombineEdits.result_chooser(of: try CombineEdits.method(project, name))
      return CombineOutcome(result: result, moves: moves, lists: lists, chooser: chooser)
   }

   // -- as text ------------------------------------------------------------------------------------------------------

   private static func text(_ species: String?, _ group: String?) -> String
   {
      return species ?? "a random member of \(group ?? "None")"
   }

   private func text(_ option: CombinePreview.Option) -> String
   {
      var parts = ["rule \(option.rule)"]
      parts += option.fee == 0 ? [] : ["fee \(option.fee)"]

      switch chooser
      {
         case "random":
            parts.append("weight \(option.weight) of \(result.options.reduce(0) { $0 + $1.weight })")

         case "best":
            parts.append("weight \(option.weight)")

         default:
            break
      }

      parts += option.chance ? ["by chance"] : []
      return "\(CombineOutcome.text(option.species, option.group_name)) (\(BattleChecks.listed(parts)))"
   }

   private var offers: Bool { chooser != CombineRecord.RESULT_CHOOSERS[0] }

   /// The other results that may come: the ones offered, or those that come by chance.
   private var others: String
   {
      guard offers else
      {
         return result.chances.isEmpty
            ? "" : "; by chance rule \(BattleChecks.listed(result.chances.map(String.init))) instead"
      }

      let options = result.options

      guard options.count > 1 || result.species == nil else
      {
         return ""
      }

      return "; \(CombineOutcome.CHOOSER_WORDS[chooser] ?? chooser) of \(options.count): " +
             BattleChecks.listed(options.map(text))
   }

   private static func text(_ given: JsonObject, _ quantity: Int) -> String
   {
      return CombineValues.is_item(given)
         ? "\(quantity == 0 ? 1 : quantity) \(given[CombineRecord.ITEM_KEY].words)"
         : "\(given["species"].words) Lv \(given.get("level", missing: 1).words)"
   }

   /// The combination as a line: "A + B -> C (level 6, rule 0, odds 1)".
   /// - Parameter given: the inputs it was tried with.
   public func text(_ given: [JsonObject]) -> String
   {
      // A refusal may leave the later quantities out.
      let head = given.enumerated().map { index, input in
         CombineOutcome.text(input, result.quantities.indices.contains(index) ? result.quantities[index] : 0)
      }.joined(separator: " + ")

      guard result.status == .ok else
      {
         return "\(head) -> refused: \(result.status.rawValue)" + (result.slot.map { " (slot \($0))" } ?? "")
      }

      let is_unknown = result.species == nil && result.rule == nil
      let given = !is_unknown ? CombineOutcome.text(result.species, result.group_name)
                              : offers ? "not known yet" : "only by chance"

      let numbers = ["level \(result.level)"] + (result.rule.map { ["rule \($0)"] } ?? []) + ["odds \(result.odds)"] +
                    (result.fee == 0 ? [] : ["fee \(result.fee)"])

      let entries = lists.filter { !$0.entries.isEmpty }.map { list in
         "; \(list.role) (\(list.chooser) picks \(list.limit)): " +
         BattleChecks.listed(list.entries.map { "\($0.name) \($0.amount)" })
      }

      return "\(head) -> \(given) (\(BattleChecks.listed(numbers)))" +
             (moves.isEmpty ? "" : "; moves \(BattleChecks.listed(moves))") + entries.joined() + others
   }
}
