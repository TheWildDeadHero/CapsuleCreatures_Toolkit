/// Where the game's field scripts use the record's roles: statements that read or write one, and placeholders.
extension RecordEdits
{
   private static let ROLE_STATEMENTS: Set = ["role_get", "role_set"]

   /// The game's scripts when they use this battle's record: a manifest that names another battle reads another record.
   private static func scripts(_ project: BattleProject) -> (path: String, data: JsonObject)?
   {
      guard let path = project.scripts_manifest(), let data = try? JsonText.load(path) else
      {
         return nil
      }

      if let battle = data.text("battle"),
         Files.full_path(Files.join(Files.folder(of: path), battle)) != Files.full_path(project.battle.path)
      {
         return nil
      }

      return (path, data)
   }

   private static func text(of file: String) -> String
   {
      return (try? Files.read(file)).map { String(decoding: $0, as: UTF8.self) } ?? ""
   }

   /// The roles a source's statements name: the text after the first comma of each.
   private static func roles(in source: String, _ file: String) -> [(line: Int, statement: String, role: String)]
   {
      guard let tokens = try? ScriptLexer.tokens(source, file: file, keywords: ScriptLanguage.WORDS) else
      {
         return []
      }

      return tokens.indices.filter { index in
         tokens[index].kind == .name && ROLE_STATEMENTS.contains(tokens[index].text) && tokens[index + 1].text == "("
      }.compactMap { index in
         var depth = 0

         for place in index + 2..<max(tokens.count - 1, index + 2)
         {
            let mark = tokens[place].kind == .symbol ? tokens[place].text : ""

            if mark == ",", depth == 0
            {
               return (tokens[index].line, tokens[index].text, tokens[place + 1].text)
            }

            depth += mark == "(" ? 1 : mark == ")" ? -1 : 0

            if depth < 0
            {
               return nil
            }
         }

         return nil
      }
   }

   /// What removing a role would change, besides the role itself.
   public enum Change
   {
      /// Nothing: only its name counts.
      case none

      /// The roles after it get other numbers.
      case remove

      /// It is stored again, so it takes a number among the stored ones.
      case store
   }

   /// The number a role of the game has while the record stores it.
   private static func stored_id(_ rows: [Row], _ row: Row) -> Int
   {
      return RecordRoleTable.CUSTOM_ROLE_BASE + rows.count { $0.kind == .custom && $0.stored && $0.index < row.index }
   }

   /// Where the game's scripts use a role, or a number that a change moves.
   public static func script_users(_ project: BattleProject, _ name: String,
                                   changing change: Change = .none) -> [String]
   {
      guard let (path, data) = scripts(project) else
      {
         return []
      }

      let rows = rows(project)
      let own = change == .none ? nil : rows.first { $0.name == name && $0.kind == .custom }
      let first = own.flatMap { change == .store ? stored_id(rows, $0) : $0.id }
      let end = RecordRoleTable.CUSTOM_ROLE_BASE + rows.count { $0.kind == .custom }
      var found: [String] = []

      for source in data.array("sources")?.items.map(\.words) ?? []
      {
         let file = Files.join(Files.folder(of: path), source)

         for (line, statement, role) in roles(in: text(of: file), Files.name(of: file))
         {
            let place = "scripts: \(source) line \(line)"

            if role == name
            {
               found.append("\(place) (\(statement) \(name))")
            }
            else if let first, let number = role.first?.isNumber == true ? PythonNumber.parse(role) ?? Int(role) : nil,
                    number >= first, number < end
            {
               found.append("\(place) (\(statement) role ID \(role): a custom role's ID moves)")
            }
         }
      }

      for (key, binding) in data.child("placeholders").map({ Array($0.entries) }) ?? []
         where binding.object?.text("record") == name
      {
         found.append("scripts: placeholder {\(key)} (record \(name))")
      }

      return found
   }
}
