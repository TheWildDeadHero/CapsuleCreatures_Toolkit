/// The texts of a game's battle data: names, messages, labels and the game's words for the engine's concepts.
enum BattleTextUses
{
   /// The lists of battle data in the order they are shown, with the word for one entry.
   private static let LISTS = [
      ("types", "type"), ("categories", "category"), ("moves", "move"), ("species", "species"), ("parties", "party"),
      ("presenters", "presenter"), ("passives", "passive"), ("items", "item"), ("statuses", "status"),
      ("weathers", "weather"), ("traits", "trait"), ("formats", "format")]

   /// What a presenter says.
   private static let PRESENTER_TEXTS = ["intro", "defeat", "victory"]
   private static let PRESENTERS = "presenters"
   private static let LISTS_WITH_TEXTS = ["statuses", "weathers"]
   private static let CONDITIONS = [("volatiles", "volatile"), ("side_conditions", "side condition"),
                                    ("field_conditions", "field condition")]

   static func all(_ path: String) -> [TextUse]
   {
      guard let battle = try? JsonText.load(path) else
      {
         return []
      }

      let data = merged(battle, path)
      return entries(data) + conditions(data) + texts(of: data, "messages", "battle: message") + labels(data)
         + terms(data)
   }

   /// The battle manifest with the keys of the structure manifest it names; one that names none is read as it is.
   private static func merged(_ battle: JsonObject, _ path: String) -> JsonObject
   {
      guard let name = battle.text(BattleManifest.STRUCTURE_KEY), !name.isEmpty,
            let structure = try? JsonText.load(Files.join(Files.folder(of: path), name)) else
      {
         return battle
      }

      let data = battle.shallow_copy()
      structure.entries.filter { $0.0 != "schema" }.forEach { data[$0] = $1 }
      return data
   }

   private static func entries(_ data: JsonObject) -> [TextUse]
   {
      return LISTS.flatMap { list, word in
         data.objects(list).flatMap { entry -> [TextUse] in
            let name = entry["name"].is_null ? "None" : entry["name"].words
            var found = entry.text("name").map { [TextUse("battle: \(word) \(name)", $0)] } ?? []

            for key in list == PRESENTERS ? PRESENTER_TEXTS : []
            {
               found += entry.text(key).map { [TextUse("battle: \(word) \(name) \(key)", $0, has_markup: true)] } ?? []
            }

            return found + (LISTS_WITH_TEXTS.contains(list) ? texts(of: entry, "texts", "battle: \(word) \(name)") : [])
         }
      }
   }

   /// The texts of an object that maps keys to them.
   private static func texts(of entry: JsonObject, _ key: String, _ place: String) -> [TextUse]
   {
      return (entry.child(key) ?? JsonObject()).entries.compactMap { key, value in
         value.text.map { TextUse("\(place) \(key)", $0, has_markup: true) }
      }
   }

   private static func conditions(_ data: JsonObject) -> [TextUse]
   {
      return CONDITIONS.flatMap { list, word in
         data.objects(list).flatMap { entry -> [TextUse] in
            guard let name = entry.text("name") else
            {
               return []
            }

            let place = "battle: \(word) \(name)"
            return [TextUse(place, name)] + texts(of: entry, "texts", place)
         }
      }
   }

   /// The labels of stats, stages and resources; one without a label shows its name.
   private static func labels(_ data: JsonObject) -> [TextUse]
   {
      let shown = { (value: Json) in value.is_null ? "None" : value.words }
      let stats = data.objects("stats").compactMap { stat in
         stat.text("label").map { TextUse("battle: stat \(shown(stat["name"])) label", $0) }
      }
      let stages = data.objects("stages").compactMap { stage -> TextUse? in
         let name = stage.get("name", missing: stage["stat"])

         if let label = stage.text("label")
         {
            return TextUse("battle: stage \(shown(name)) label", label)
         }

         return stage.has("stat") ? nil : name.text.map { TextUse("battle: stage \($0) name", $0) }
      }
      let resources = data.objects("resources").compactMap { resource in
         resource.text("name").flatMap { name in
            resource.get("label", missing: .string(name)).text.map { TextUse("battle: resource \(name) label", $0) }
         }
      }
      return stats + stages + resources
   }

   /// The game's word for each concept, the engine's own where it gives none.
   private static func terms(_ data: JsonObject) -> [TextUse]
   {
      guard data.text("schema") == BattleManifest.SCHEMA else
      {
         return []
      }

      let given = data.child("terms") ?? JsonObject()
      let rule = given.text(BattleTerms.PLURAL_KEY) ?? BattleTerms.PLURAL_RULES[0]

      return BattleTerms.TERMS.entries.flatMap { concept, plain -> [TextUse] in
         let word = given[concept].text.map { JsonObject([("one", .string($0))]) } ?? given.child(concept)
         var forms = (plain, BattleTerms.plural_of(plain))

         if let one = word?.text("one"),
            let many = word?.get("many", missing: .string(BattleTerms.plural_of(one, rule))).text
         {
            forms = (one, many)
         }

         return [TextUse("battle: term \(concept) (one)", forms.0), TextUse("battle: term \(concept) (many)", forms.1)]
      }
   }
}
