import Foundation

/// The paths in a game's files: none may lead out of the game's folder, so that it builds wherever it is.
enum GamePaths
{
   static let JSON_ENDING = ".json"
   private static let SOURCE_ENDINGS = [".c", ".cc", ".cpp", ".h", ".hpp", ".inc"]
   private static let INCLUDE = Pattern(#"^\s*#\s*include\s+"([^"]+)""#, .anchorsMatchLines)

   /// Longer texts are no paths.
   private static let LONGEST = 260

   /// The engine's libraries any game may use.
   private static let LIBRARIES = ["test_kit", "battle_kit"]

   /// A value as a relative path, or nil when it is none.
   static func relative(_ value: Json) -> String?
   {
      guard let text = value.text, !text.isEmpty, text.unicodeScalars.count <= LONGEST,
            !text.contains(where: { "\\\n:".contains($0) }), !PlainPath.is_absolute(text) else
      {
         return nil
      }

      return text
   }

   /// The folder a manifest's paths count from: the game's for its project manifest, else its own.
   private static func base(of file: String, in game: String) -> String
   {
      return file == NewGame.PROJECT ? game : Files.folder(of: Files.join(game, file))
   }

   /// A value with some of its texts changed.
   private static func changed(_ value: Json, _ count: inout Int, _ change: (String) -> String?) -> Json
   {
      if let object = value.object
      {
         let made = object.entries.map { ($0, changed($1, &count, change)) }
         return .object(JsonObject(made))
      }

      if let array = value.array
      {
         return .array(JsonArray(array.items.map { changed($0, &count, change) }))
      }

      if let text = value.text, let next = change(text), next != text
      {
         count += 1
         return .string(next)
      }

      return value
   }

   /// Points the paths in a copied manifest at the copies of the files they named.
   /// - Parameters:
   ///   - moved: the copies, by the files they were made from
   ///   - file: the manifest, relative to the game's folder
   ///   - origin: the folder the game was copied from
   static func follow(_ moved: [String: String], in file: String, of game: String, from origin: String) throws
   {
      let path = Files.join(game, file)
      let text = try Files.text(path)
      let data = try JsonText.parse(text)
      let (old_base, new_base) = (base(of: file, in: origin), base(of: file, in: game))
      var count = 0
      let next = changed(data, &count)
      { value in
         let target = relative(.string(value)).map { Files.real_path(Files.join(old_base, $0)) }
         return target.flatMap { moved[$0] }.map { Files.relative($0, to: new_base) }
      }

      if count > 0
      {
         try Files.write(path, Array(JsonLayout.of(text, data).file(next).utf8))
      }
   }

   private static func leaves(_ path: String, from base: String, _ game: String) -> Bool
   {
      return PlainPath.climbs(path) && !PlainPath.is_inside(Files.real_path(Files.join(base, path)), game)
   }

   /// What ties a game to files outside its folder: paths in its manifests, files its sources include, and libraries
   /// the engine has for its own programs only.
   static func leaving(_ folder: String) -> [String]
   {
      let game = Files.real_path(folder)
      var problems: [String] = []

      for file in SampleGame.files(in: game)
      {
         let path = Files.join(game, file)

         if file.hasSuffix(JSON_ENDING)
         {
            problems += manifest_problems(file, path, game)
         }
         else if SOURCE_ENDINGS.contains(where: file.hasSuffix)
         {
            problems += INCLUDE.all(in: (try? Files.text(path)) ?? "").map { $0.text(1) }
               .filter { leaves($0, from: Files.folder(of: path), game) }
               .map { "\(file): #include \"\($0)\" leads out of the game folder" }
         }
      }

      guard let data = try? JsonText.parse(Files.text(Files.join(game, NewGame.PROJECT))) else
      {
         return problems + ["\(NewGame.PROJECT): missing or unreadable"]
      }

      let given = data.object?.has("libraries") == true ? data.object?["libraries"] ?? [] : []
      return problems + (given.array?.items ?? [given]).filter { !LIBRARIES.contains($0.text ?? "") }.map {
         "\(NewGame.PROJECT): library \(JsonText.repr($0)) is not one the engine links for any game " +
         "(\(LIBRARIES.joined(separator: ", ")))"
      }
   }

   private static func manifest_problems(_ file: String, _ path: String, _ game: String) -> [String]
   {
      let data: Json

      do
      {
         data = try JsonText.parse(Files.text(path))
      }
      catch
      {
         return ["\(file): cannot read it (\(words(for: error)))"]
      }

      let base = base(of: file, in: game)
      var problems: [String] = []
      var count = 0

      _ = changed(data, &count)
      { value in
         let is_outside = value.unicodeScalars.count <= LONGEST && PlainPath.is_absolute_anywhere(value)
                          ? Files.exists(value)
                          : relative(.string(value)).map { leaves($0, from: base, game) } == true

         if is_outside
         {
            problems.append("\(file): \(value) leads out of the game folder")
         }

         return nil
      }

      return problems
   }
}
