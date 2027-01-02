/// The tables of a way to combine creatures: which group of species two creatures' groups give. Changes run inside
/// `BattleProject.edit`.
public enum CombineTableEdits
{
   private static let TABLES_KEY = "tables"
   private static let KEY_KEY = "key"
   private static let SYMMETRIC_KEY = "symmetric"
   private static let INPUTS_KEY = "inputs"
   private static let CELLS_KEY = "cells"

   /// A cell: two groups and the group they give.
   private static let CELL_LENGTH = 3
   private static let FIRST_INPUTS = [0, 1]

   /// What a table is keyed by when it is not a species field: the first type.
   public static let TYPE_KEY = CombineTable.TYPE_KEY

   /// A cell of a table; a group is a name, or a number for a field without names.
   public struct Cell: Equatable
   {
      public let a: Json
      public let b: Json
      public let group: Json
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   /// A method's tables with their names.
   public static func tables(of method: JsonObject) -> [(name: String, table: JsonObject)]
   {
      return method.child(TABLES_KEY)?.entries.compactMap { name, table in table.object.map { (name, $0) } } ?? []
   }

   public static func table(_ project: BattleProject, _ name: String, _ table: String) throws -> JsonObject
   {
      let tables = tables(of: try CombineEdits.method(project, name))

      guard let found = tables.first(where: { $0.name == table }) else
      {
         throw DocumentError("no table \(JsonText.repr(table)) in \(name) (tables: " +
                             "\(BattleEditing.listed(tables.map(\.name))))")
      }

      return found.table
   }

   private static func cell(_ value: Json) -> Cell?
   {
      guard let parts = value.array?.items, parts.count == CELL_LENGTH else
      {
         return nil
      }

      return Cell(a: parts[0], b: parts[1], group: parts[2])
   }

   public static func cells(_ project: BattleProject, _ name: String, _ table: String) throws -> [Cell]
   {
      var found: [Cell] = []

      for cell in try self.table(project, name, table).array(CELLS_KEY)?.items.compactMap(cell) ?? []
      {
         if let index = found.firstIndex(where: { $0.a == cell.a && $0.b == cell.b })
         {
            found[index] = cell
         }
         else
         {
            found.append(cell)
         }
      }

      return found
   }

   /// The groups of a table's key: a field's value names (none for a field of numbers), or the types.
   public static func key_values(_ project: BattleProject, _ key: String) -> [String]
   {
      if key == TYPE_KEY
      {
         return project.rows("types").map { $0["name"].words }
      }

      return project.merged().objects("species_fields").first { $0.text("name") == key }?.array("values")?.texts ?? []
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   private static func check_name(_ given: String, _ taken: [String]) throws -> String
   {
      let name = given.trimmed

      guard !name.isEmpty, !taken.contains(name) else
      {
         throw DocumentError("a table needs a name of its own (got \(JsonText.repr(name)))")
      }

      return name
   }

   /// Adds an empty table keyed by a species field or the type.
   public static func add(_ project: BattleProject, _ name: String, _ given: String, key: String) throws
   {
      let method = try CombineEdits.method(project, name)
      let table = try check_name(given, tables(of: method).map(\.name))

      try project.guarded {
         method.child_or_new(TABLES_KEY)[table] = .object(JsonObject([(KEY_KEY, .string(key)), (CELLS_KEY, [])]))
      }
   }

   /// Removes a table no rule uses.
   public static func remove(_ project: BattleProject, _ name: String, _ table: String) throws
   {
      let method = try CombineEdits.method(project, name)
      _ = try self.table(project, name, table)
      let users = CombineEdits.rules(of: method).indices.filter {
         CombineEdits.rules(of: method)[$0].text("table") == table
      }

      guard users.isEmpty else
      {
         throw DocumentError("table \(JsonText.repr(table)) is used by rule(s) " +
                             "\(BattleChecks.listed(users.map(String.init)))")
      }

      try project.guarded {
         let tables = method.child(TABLES_KEY)
         tables?.remove(table)

         if tables?.count == 0
         {
            method.remove(TABLES_KEY)
         }
      }
   }

   /// Renames a table; it keeps its place, and the rules follow.
   public static func rename(_ project: BattleProject, _ name: String, _ old: String, to given: String) throws
   {
      let method = try CombineEdits.method(project, name)
      _ = try table(project, name, old)
      let new = try check_name(given, tables(of: method).map(\.name).filter { $0 != old })

      try project.guarded {
         method.child(TABLES_KEY)?.rename_in_place(old, to: new)

         for rule in CombineEdits.rules(of: method) where rule.text("table") == old
         {
            rule["table"] = .string(new)
         }
      }
   }

   public static func set_key(_ project: BattleProject, _ name: String, _ table: String, _ key: String) throws
   {
      let changed = try self.table(project, name, table)
      try project.guarded { changed[KEY_KEY] = .string(key) }
   }

   /// Writes whether the creatures' order does not matter.
   public static func set_symmetric(_ project: BattleProject, _ name: String, _ table: String, _ is_on: Bool) throws
   {
      let changed = try self.table(project, name, table)
      try project.guarded { changed.set(SYMMETRIC_KEY, is_on ? .none : .some(false)) }
   }

   /// Writes which two slots a table reads.
   public static func set_inputs(_ project: BattleProject, _ name: String, _ table: String, _ slots: [Int]) throws
   {
      let changed = try self.table(project, name, table)
      try project.guarded { changed.set(INPUTS_KEY, slots == FIRST_INPUTS ? .none : .some(.integers(slots))) }
   }

   /// Writes one cell, or takes it out without a group. A table whose order does not matter has one cell for a pair.
   public static func set_cell(_ project: BattleProject, _ name: String, _ table: String, _ a: Json, _ b: Json,
                               _ group: Json?) throws
   {
      let changed = try self.table(project, name, table)
      let is_symmetric = changed[SYMMETRIC_KEY].flag != false

      try project.guarded {
         let cells = changed.array_or_new(CELLS_KEY)

         cells.items.removeAll { value in
            guard let cell = cell(value) else
            {
               return false
            }

            return (cell.a, cell.b) == (a, b) || is_symmetric && (cell.a, cell.b) == (b, a)
         }

         guard let group, !group.is_null else
         {
            return
         }

         guard cells.count < CombineTable.MAX_CELLS else
         {
            throw DocumentError("a table holds at most \(CombineTable.MAX_CELLS) cells")
         }

         cells.items.append(.array(JsonArray([a, b, group])))
      }
   }
}
