/// The moves a species learns by level and may be taught. Changes run inside `BattleProject.edit`.
public enum LearnsetEdits
{
   private static let LEARNSET_KEY = "learnset"

   /// Refuses a move the data does not have.
   private static func check_move(_ project: BattleProject, _ move: String) throws
   {
      guard project.names_of("moves").contains(move) else
      {
         throw DocumentError("no move \(JsonText.repr(move))")
      }
   }

   private static func level(of entry: Json) -> Int { entry.array?.items.first?.integer ?? 0 }

   /// Adds a move to what a species learns; the entries stay sorted by level.
   public static func learn(_ project: BattleProject, _ species: String, _ level: Int, _ move: String) throws
   {
      try check_move(project, move)
      try project.check_level(level)
      let learnset = try BattleEntries.entry(project, "species", species).array_or_new(LEARNSET_KEY)
      let entry: Json = [.int(level), .string(move)]

      guard !learnset.items.contains(entry) else
      {
         throw DocumentError("\(species) already learns \(move) at \(level)")
      }

      // The whole list is put in order, also one that was not; entries of one level stay as they came.
      learnset.items = (learnset.items + [entry]).enumerated()
         .sorted { (self.level(of: $0.element), $0.offset) < (self.level(of: $1.element), $1.offset) }
         .map(\.element)
   }

   /// Removes a move from what a species learns, at one level or at all, and says how many entries went.
   @discardableResult
   public static func forget(_ project: BattleProject, _ species: String, _ move: String,
                             level: Int? = nil) throws -> Int
   {
      let entry = try BattleEntries.entry(project, "species", species)
      let learnset = entry.array_or_new(LEARNSET_KEY)
      let before = learnset.count

      learnset.items.removeAll
      {
         $0.array?.items.last?.text == move && (level == nil || self.level(of: $0) == level)
      }

      return before - learnset.count
   }

   /// The moves a species may be taught, or nil when it lists none.
   public static func teachable(_ project: BattleProject, _ species: String) throws -> [String]?
   {
      return try BattleEntries.entry(project, "species", species).array(BattleEntries.TEACHABLE_KEY)?.texts
   }

   /// Lets a species be taught a move or not, and says whether that changed. An empty list goes.
   @discardableResult
   public static func set_teachable(_ project: BattleProject, _ species: String, _ move: String,
                                    _ on: Bool) throws -> Bool
   {
      try check_move(project, move)
      let entry = try BattleEntries.entry(project, "species", species)
      var moves = entry.texts(BattleEntries.TEACHABLE_KEY)

      guard on != moves.contains(move) else
      {
         return false
      }

      if on
      {
         moves.append(move)
      }
      else
      {
         moves.removeAll { $0 == move }
      }

      entry.set(BattleEntries.TEACHABLE_KEY, moves.isEmpty ? nil : .strings(moves))
      return true
   }
}
