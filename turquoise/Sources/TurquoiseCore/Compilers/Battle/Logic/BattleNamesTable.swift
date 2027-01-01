/// The names of everything a battle's code and conditions may ask for, by list (what the engine's compile_battle()
/// calls "names").
public struct BattleNamesTable
{
   /// The lists of plain names.
   public internal(set) var lists: OrderedMap<String, [String]> = OrderedMap()

   /// The engine's messages and the battle's own, at their numbers; nil where the battle leaves one out.
   public internal(set) var messages: [String?] = []

   /// The roles of the combinations' creatures and items, with their slot; nil when two methods disagree.
   public internal(set) var combine_slots: [(name: String, input: Int?)] = []
   public internal(set) var combine_items: [(name: String, input: Int?)] = []

   /// The names of a list; none when the battle has no such list.
   public subscript(list: String) -> [String]
   {
      get { lists[list] ?? [] }
      set { lists[list] = newValue }
   }
}
