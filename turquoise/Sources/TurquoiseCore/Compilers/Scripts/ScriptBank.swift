/// An error or a warning of a script check.
public struct ScriptDiagnostic: Equatable
{
   public let is_error: Bool
   public let reason: String

   /// The source, or nothing for the manifest.
   public let file: String

   /// The line and column, from 1; 0 when there is none.
   public let line: Int
   public let column: Int

   /// The whole message, with its place.
   public var message: String
   {
      return "\(ScriptError.place(file, line, column)): \(is_error ? "error" : "warning"): \(reason)"
   }
}

/// A game's compiled scripts.
public struct ScriptBank
{
   /// A script's code in the bank.
   public struct Script: Equatable
   {
      public let name: String
      public let offset: Int
      public let length: Int
      public let waits: Bool
   }

   /// A variable's range and its place in a save.
   public struct Variable: Equatable
   {
      public let name: String
      public let lowest: Int
      public let highest: Int
      public let offset: Int
      public let lifetime: Int
      public let bytes: Int
   }

   /// What starts a script on a map.
   public struct Trigger: Equatable
   {
      public let script: Int

      /// The script that decides, or `ScriptBank.NO_SCRIPT`.
      public let condition: Int
      public let first_dependency: Int
      public let dependency_count: Int
      public let kind: Int
   }

   /// A map's triggers.
   public struct Map: Equatable
   {
      public let name: String
      public let key: UInt32
      public let first_trigger: Int
      public let trigger_count: Int
   }

   /// A placeholder of field texts as the engine reads it.
   public struct Placeholder: Equatable
   {
      public let name: String
      public let kind: Int
      public let slot: Int
      public let id: Int
      public let text: Int
   }

   /// Stands for no script, and for no variable.
   public static let NO_SCRIPT = 0xFFFF

   public var code: [UInt8] = []

   /// The scripts, then the conditions of triggers.
   public var scripts: [Script] = []

   /// How many of them are scripts.
   public var script_count = 0
   public var texts: [Int] = []

   /// The flags by number, and per lifetime the first one; the end last.
   public var flags: [String] = []
   public var first_flags: [Int] = []

   /// Bytes of flags and variables, per lifetime.
   public var flag_bytes: [Int] = []
   public var variable_bytes: [Int] = []
   public var variables: [Variable] = []
   public var natives: [String] = []
   public var maps: [Map] = []
   public var triggers: [Trigger] = []

   /// The flags and variables triggers read.
   public var dependencies: [Int] = []
   public var placeholders: [Placeholder] = []
   public var name_bytes = 0

   /// The scripts that read or set switches of their own object.
   public var self_switch_users: Set<String> = []

   /// The records of field effects, step effects, field actions, flight points, eggs and calls.
   public var field_effects: [[Int]] = []
   public var step_effects: [[Int]] = []
   public var field_actions: [[Int]] = []
   public var requirements: [(name: ScriptName, id: Int)] = []
   public var flight_points: [[Int]] = []
   public var hatch: [Int]?
   public var calls: [Int]?
}
