/// The names a game's bestiary gives scripts.
public struct ScriptBestiary
{
   /// What a name of a dex statement may name.
   enum Space: String
   {
      case entries, parameters = "params", areas, dexes, subjects, saved_parameters = "save_params"

      /// What it is in messages.
      var word: String
      {
         switch self
         {
            case .entries: return "entry"
            case .parameters: return "parameter"
            case .areas: return "area"
            case .dexes: return "dex"
            case .subjects: return "parameter or function"
            case .saved_parameters: return "save parameter"
         }
      }
   }

   public typealias Names = [(name: String, id: Int)]

   public var entries: Names = []
   public var parameters: Names = []
   public var functions: Names = []
   public var areas: Names = []
   public var dexes: Names = []

   /// The parameters a save keeps.
   public var saved_parameters: [String] = []

   /// The constants of the bestiary's header.
   public var constants: [String: Int] = [:]

   public init() {}

   func names(_ space: Space) -> Names
   {
      switch space
      {
         case .entries:
            return entries

         case .parameters:
            return parameters

         case .areas:
            return areas

         case .dexes:
            return dexes

         case .subjects:
            return parameters + functions

         case .saved_parameters:
            return saved_parameters.compactMap { name in parameters.first { $0.name == name } }
      }
   }
}
