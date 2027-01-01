/// Renames of other parts of the game that a bestiary follows: the battle data's species and moves, and the world's
/// maps and levels.
public enum BestiaryFollow
{
   private static let SPECIES = "species"

   // -- the places of a manifest -------------------------------------------------------------------------------------

   /// The places of a manifest that name a species: entries, and the values and defaults of species parameters.
   /// - Parameter new: its new name; nil: only look. Call it inside the document's `edit` then.
   static func species(_ data: JsonObject, _ file: String, _ name: String, to new: String?) -> [String]
   {
      var found: [String] = []

      for entry in data.objects("entries") where entry.text("species") == name
      {
         found.append("\(file): entry \(entry["key"].words)")
         new.map { entry["species"] = .string($0) }
      }

      func swap(_ owner: JsonObject, _ key: String, _ place: String)
      {
         let value = owner[key]

         guard value.text == name || value.array?.texts.contains(name) == true else
         {
            return
         }

         found.append(place)

         if let new
         {
            owner[key] = value.array.map { list in
               .array(JsonArray(list.items.map { $0.text == name ? .string(new) : $0 }))
            } ?? .string(new)
         }
      }

      let parameters = data.objects("parameters").filter {
         $0.text("kind") == SPECIES || ($0.text("kind") == BestiaryFormat.LIST && $0.text("of") == SPECIES)
      }
      parameters.forEach { swap($0, "default", "\(file): parameter \($0["name"].words) default") }

      for (key, given) in data.child("values")?.entries.map({ $0 }) ?? []
      {
         if let given = given.object
         {
            Bestiary.names(parameters).forEach { swap(given, $0, "\(file): \(key) \($0)") }
         }
      }

      return found
   }

   /// The research tasks of a manifest that name a move.
   static func moves(_ data: JsonObject, _ file: String, _ name: String, to new: String?) -> [String]
   {
      return Bestiary.tasks(of: data).filter { $0.text("move") == name }.map { task in
         new.map { task["move"] = .string($0) }
         return "\(file): research task \(task["name"].words)"
      }
   }

   /// The areas of a manifest that hold a map.
   static func maps(_ data: JsonObject, _ file: String, _ name: String, to new: String?) -> [String]
   {
      return data.objects("areas").filter { $0.texts("maps").contains(name) }.map { area in
         if let new, let maps = area.array("maps")
         {
            maps.items = maps.items.map { $0.text == name ? .string(new) : $0 }
         }

         return "\(file): area \(area["name"].words)"
      }
   }

   /// The dexes of a manifest that are a level's of the worlds tree.
   static func levels(_ data: JsonObject, _ file: String, _ kind: TreeLevel.Kind, _ name: String,
                      to new: String?) -> [String]
   {
      return data.objects("dexes").filter { $0.child("scope")?.text(kind.rawValue) == name }.map { dex in
         new.map { dex.child("scope")?[kind.rawValue] = .string($0) }
         return "\(file): dex \(dex["name"].words)"
      }
   }

   /// Runs a follower as an edit of its document.
   static func change(_ document: Document, _ label: String,
                      _ follow: (JsonObject, String) -> [String]) throws -> [String]
   {
      var found: [String] = []
      try document.edit(label) { found = follow(document.data, Files.name(of: document.path)) }
      return found
   }
}
