/// A text table a manifest reaches.
struct TableReference
{
   /// Its file, and its path from the manifest's folder.
   let path: String
   let label: String

   /// Its language; empty when it has none or can't be read.
   let language: String

   /// Whether the manifest lists it; else it is another language's table of the same name beside one.
   let is_listed: Bool
}

/// The includes, text tables and languages of an asset manifest.
enum AssetTables
{
   static let INCLUDES = "includes"
   static let TABLES = "text_tables"
   static let LANGUAGE = "language"
   static let FALLBACK = "fallback_language"

   private static let LIST_KEYS = [INCLUDES, TABLES]
   private static let LANGUAGE_KEYS = [LANGUAGE, FALLBACK]
   private static let TEXTS = "texts"
   private static let TABLE_FONT = "table font "

   // -- lists --------------------------------------------------------------------------------------------------------

   /// The paths a list of the manifest holds.
   static func entries(_ project: AssetProject, _ key: String) -> [String]
   {
      return project.data.array(key)?.items.map(\.words) ?? []
   }

   /// The manifest with its includes merged and its tables read.
   static func expanded(_ project: AssetProject) throws -> ExpandedManifest
   {
      return try AssetIncludes.expand(project.data, in: project.folder)
   }

   /// Adds a file to a list; the whole manifest has to stay readable. Call it inside an edit, as all changes below.
   /// - Returns: its path as the manifest writes it.
   @discardableResult
   static func add(_ project: AssetProject, _ key: String, _ path: String) throws -> String
   {
      let relative = Manifests.is_absolute(path) ? Files.relative(path, to: project.folder) : path
      let have = entries(project, key)

      guard !have.contains(relative) else
      {
         throw DocumentError("\(relative) is in \(key) already")
      }

      let full = Files.join(project.folder, relative)
      let wanted = key == INCLUDES ? AssetCompiler.SCHEMA : TableTexts.SCHEMA

      guard try read(full, relative).text("schema") == wanted else
      {
         throw DocumentError("\(relative) is not a \(wanted) file")
      }

      var seen: Set<String> = []

      guard key != INCLUDES || !reaches(full, project.document.path, &seen) else
      {
         throw DocumentError("includes: \(relative) includes this manifest (a cycle)")
      }

      project.data[key] = .strings(have + [relative])
      _ = try expanded(project)
      return relative
   }

   private static func read(_ path: String, _ name: String) throws -> JsonObject
   {
      do
      {
         return try JsonText.load(path)
      }
      catch
      {
         throw DocumentError("cannot read \(name): \(words(for: error))")
      }
   }

   /// Whether a manifest is another one, or includes it.
   private static func reaches(_ path: String, _ target: String, _ seen: inout Set<String>) -> Bool
   {
      if path == target
      {
         return true
      }

      guard seen.insert(path).inserted, let data = try? JsonText.load(path) else
      {
         return false
      }

      for name in data.array(INCLUDES)?.items ?? []
         where reaches(Files.join(Files.folder(of: path), name.words), target, &seen)
      {
         return true
      }

      return false
   }

   /// Removes a file from a list. The file stays.
   static func remove(_ project: AssetProject, _ key: String, _ path: String) throws
   {
      var have = entries(project, key)
      have.remove(at: try place(have, key, path))
      project.data[key] = .strings(have)

      if have.isEmpty
      {
         project.data.remove(key)
      }
   }

   /// Moves a file of a list up or down. Includes are merged in order.
   static func move(_ project: AssetProject, _ key: String, _ path: String, by step: Int) throws
   {
      var have = entries(project, key)
      let from = try place(have, key, path)
      let to = min(max(from + step, 0), have.count - 1)
      have.insert(have.remove(at: from), at: to)
      project.data[key] = .strings(have)
   }

   private static func place(_ have: [String], _ key: String, _ path: String) throws -> Int
   {
      guard let found = have.firstIndex(of: path) else
      {
         throw DocumentError("\(path) is not in \(key)")
      }

      return found
   }

   // -- tables -------------------------------------------------------------------------------------------------------

   /// Every text table the manifest reaches: its own, then those of its includes.
   static func tables(_ project: AssetProject) -> [TableReference]
   {
      var found: [TableReference] = []
      var seen: Set = [project.document.path]

      func walk(_ data: JsonObject, _ folder: String)
      {
         for name in data.array(TABLES)?.items ?? []
         {
            let path = Files.join(folder, name.words)
            let language = (try? JsonText.load(path))?.get(LANGUAGE, missing: "").words ?? ""
            found.append(TableReference(path: path, label: Files.relative(path, to: project.folder),
                                        language: language, is_listed: true))
         }

         for name in data.array(INCLUDES)?.items ?? []
         {
            let path = Files.join(folder, name.words)

            if seen.insert(path).inserted, let inner = try? JsonText.load(path)
            {
               walk(inner, Files.folder(of: path))
            }
         }
      }

      walk(project.data, project.folder)
      return found
   }

   /// A table in other languages: the tables of its name in the folders beside its own (text/LANGUAGE/NAME.json).
   static func translations(of table: TableReference, _ project: AssetProject) -> [TableReference]
   {
      let folder = Files.folder(of: Files.folder(of: table.path))
      let paths = Files.folders(in: folder).map { Files.join($0, Files.name(of: table.path)) }

      return paths.compactMap { path in
         guard path != table.path, Files.exists(path), let data = try? JsonText.load(path),
               data.text("schema") == TableTexts.SCHEMA else
         {
            return nil
         }

         let language = data.get(LANGUAGE, missing: "").words

         guard !language.isEmpty, language != table.language else
         {
            return nil
         }

         return TableReference(path: path, label: Files.relative(path, to: project.folder), language: language,
                               is_listed: false)
      }
   }

   /// The tables the manifest reaches, then those of other languages, each once.
   static func table_set(_ project: AssetProject) -> [TableReference]
   {
      let reached = tables(project)
      var seen = Set(reached.map(\.path))
      return reached + reached.flatMap { translations(of: $0, project) }.filter { seen.insert($0.path).inserted }
   }

   /// For each text key, the table that holds it in each language; "" is a table without a language, for all of them.
   typealias KeyMatrix = [(key: String, tables: [String: String])]

   static func key_matrix(_ tables: [(path: String, data: JsonObject)]) -> KeyMatrix
   {
      var places: [String: Int] = [:]
      var matrix: KeyMatrix = []

      for (path, data) in tables
      {
         let language = data.get(LANGUAGE, missing: "").words

         for key in data.child(TEXTS)?.keys ?? []
         {
            if places[key] == nil
            {
               places[key] = matrix.count
               matrix.append((key, [:]))
            }

            matrix[places[key]!].tables[language] = path
         }
      }

      return matrix
   }

   /// The keys each language lacks that another has.
   static func missing_translations(_ tables: [(path: String, data: JsonObject)]) -> [(language: String,
                                                                                       keys: [String])]
   {
      let matrix = key_matrix(tables)
      let languages = Set(tables.map { $0.data.get(LANGUAGE, missing: "").words }).subtracting([""]).sorted()

      return languages.compactMap { language in
         let keys = matrix.filter { $0.tables[language] == nil && $0.tables[""] == nil }.map(\.key).sorted(by: by_code)
         return keys.isEmpty ? nil : (language, keys)
      }
   }

   /// The keys a build in a language takes from its fallback language.
   static func fallback_keys(_ tables: [(path: String, data: JsonObject)], _ language: String,
                             fallback: String?) -> [String]
   {
      guard let fallback, !fallback.isEmpty, fallback != language else
      {
         return []
      }

      return key_matrix(tables).filter { $0.tables[fallback] != nil && $0.tables[language] == nil &&
                                        $0.tables[""] == nil }
         .map(\.key).sorted(by: by_code)
   }

   /// The order of characters' numbers, as the files' other tools sort.
   private static func by_code(_ a: String, _ b: String) -> Bool
   {
      return a.unicodeScalars.lexicographicallyPrecedes(b.unicodeScalars)
   }

   // -- languages ----------------------------------------------------------------------------------------------------

   /// The build's language or the fallback the manifest names, or nil.
   static func language(_ project: AssetProject, _ key: String) -> String?
   {
      return project.data.text(key).flatMap { $0.isEmpty ? nil : $0 }
   }

   /// The keys of the listed tables with their languages.
   /// - Parameter open: the data of tables being edited, by path, used instead of their files.
   private static func labelled(_ project: AssetProject, _ open: [String: JsonObject]) -> [TableTexts.Labelled]
   {
      return tables(project).flatMap { table -> [TableTexts.Labelled] in
         guard let data = open[table.path] ?? (try? JsonText.load(table.path)) else
         {
            return []
         }

         return (data.child(TEXTS)?.keys ?? []).map { ($0, data[LANGUAGE].is_null ? nil : data[LANGUAGE].words) }
      }
   }

   /// The languages of the listed tables.
   static func languages(_ project: AssetProject, open: [String: JsonObject] = [:]) -> [String]
   {
      return Set(labelled(project, open).compactMap(\.language)).sorted()
   }

   /// What the compiler says against the manifest's languages, or nil.
   static func language_problem(_ project: AssetProject, open: [String: JsonObject] = [:],
                                settings: JsonObject? = nil) -> String?
   {
      do
      {
         _ = try TableTexts.select(labelled(project, open), settings ?? project.data)
         return nil
      }
      catch
      {
         return words(for: error)
      }
   }

   /// The language a build takes, or nil.
   static func build_language(_ project: AssetProject, open: [String: JsonObject] = [:]) -> String?
   {
      let languages = languages(project, open: open)
      let chosen = language(project, LANGUAGE) ?? (languages.count == 1 ? languages[0] : nil)
      return chosen.flatMap { languages.contains($0) ? $0 : nil }
   }

   /// Sets the build's language or the fallback; nil removes it.
   static func set_language(_ project: AssetProject, _ key: String, _ value: String?,
                            open: [String: JsonObject] = [:]) throws
   {
      guard let value, !value.isEmpty else
      {
         project.data.remove(key)
         return
      }

      let wanted = JsonObject(LANGUAGE_KEYS.filter(project.data.has).map { ($0, project.data[$0]) })
      wanted[key] = .string(value)

      if let problem = language_problem(project, open: open, settings: wanted)
      {
         throw DocumentError(problem)
      }

      project.data[key] = .string(value)
   }

   // -- fonts --------------------------------------------------------------------------------------------------------

   /// The fonts the manifest reaches: its font assets by key, then its tables' fonts as "table font NAME". Each file is
   /// listed once.
   static func fonts(_ project: AssetProject) -> [(label: String, path: String)]
   {
      var seen: Set<String> = []
      let manifest = (try? expanded(project).manifest) ?? project.data
      var found: [(label: String, path: String)] = []

      func add(_ label: String, _ path: String)
      {
         if seen.insert(path).inserted
         {
            found.append((label, path))
         }
      }

      for asset in manifest.objects("assets") where asset.text("kind") == AssetCompiler.Kind.FONT
      {
         if let file = asset.text("font")
         {
            add(asset["key"].words, Files.join(project.folder, file))
         }
      }

      for table in tables(project)
      {
         for (name, file) in (try? JsonText.load(table.path))?.child("fonts")?.entries ?? JsonObject().entries
         {
            add(TABLE_FONT + name, Files.join(Files.folder(of: table.path), file.words))
         }
      }

      return found
   }

   /// The font assets a text box style may name: the manifest's own, then those of its includes.
   static func font_keys(_ project: AssetProject) -> [String]
   {
      let own = project.assets(AssetCompiler.Kind.FONT).map { $0["key"].words }
      return (own + fonts(project).map(\.label).filter { $0.hasPrefix("font:") }).distinct()
   }
}
