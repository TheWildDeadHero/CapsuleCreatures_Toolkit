/// The forms of a species (Content > Species: Forms). Changes run inside `BattleProject.edit`.
public enum FormEdits
{
   static let FORMS_KEY = "forms"
   private static let NAME_KEY = "name"
   private static let WHEN_KEY = GrowthEdits.WHEN_KEY
   private static let ON_KEY = GrowthEdits.ON_KEY
   private static let LOGIC_LIST = "forms"
   private static let RENAME_LABEL = "Rename form"

   /// What a form may change of its species.
   public static let OVERRIDES = ["types", "base", "passives", "front", "back"]
   private static let FIELDS = OVERRIDES + [WHEN_KEY, ON_KEY]

   /// The name of a species' own form; an entry with it is the rule back to it.
   public static let BASE_FORM = GrowthSpecies.BASE_FORM

   /// The most forms of one species besides its own.
   public static let MAX_FORMS = GrowthSpecies.MAX_FORMS

   // -- reading ------------------------------------------------------------------------------------------------------

   private static func forms(_ species: JsonObject) -> [JsonObject] { species.objects(FORMS_KEY) }

   private static func name(_ form: JsonObject) -> String { form.get(NAME_KEY, missing: "").words }

   private static func is_base(_ name: String) -> Bool { name.lowercased() == BASE_FORM }

   /// Every form's name in the battle, the species' own first.
   public static func names(_ project: BattleProject) -> [String]
   {
      return GrowthSpecies.form_names(project.rows("species").map(Json.object))
   }

   /// A form.
   public struct Row
   {
      /// Its number; 0 for the rule back to the species' own form.
      public let form: Int
      public let name: String
      public let is_base: Bool

      /// What it changes of the species.
      public let overrides: [String]

      /// The condition that gives it, nil when only effect code does; and its triggers as given.
      public let when: String?
      public let on: [String]?
   }

   /// A species' forms.
   public static func rows(_ project: BattleProject, _ species: String) throws -> [Row]
   {
      var number = 0

      return forms(try GrowthEdits.species(project, species)).map { form in
         let name = name(form)
         let is_base = is_base(name)
         number += is_base ? 0 : 1
         return Row(form: is_base ? 0 : number, name: name, is_base: is_base, overrides: OVERRIDES.filter(form.has),
                    when: form.text(WHEN_KEY), on: form.array(ON_KEY)?.items.map(\.words))
      }
   }

   private static func find(_ project: BattleProject, _ species: String,
                            _ name: String) throws -> (form: JsonObject, entry: JsonObject)
   {
      let entry = try GrowthEdits.species(project, species)
      let forms = forms(entry)

      guard let found = forms.first(where: { self.name($0).lowercased() == name.lowercased() }) else
      {
         let known = BattleEditing.listed(forms.map { self.name($0).lowercased() })
         throw DocumentError("\(species) has no form \(JsonText.repr(name)) (forms: \(known))")
      }

      return (found, entry)
   }

   /// A copy of a form's entry.
   public static func form(_ project: BattleProject, _ species: String, _ name: String) throws -> JsonObject
   {
      return try find(project, species, name).form.copy()
   }

   /// The effect code that names a form.
   public static func users(_ project: BattleProject, _ name: String) throws -> [String]
   {
      return try LogicReferences.follow(project, [LOGIC_LIST], name, to: nil)
   }

   /// What removing a form does to saved creatures: those with a later form then have another. Nil when records hold no
   /// form.
   public static func removal_warning(_ project: BattleProject, _ species: String, _ name: String) throws -> String?
   {
      guard !is_base(name), let role = TransformationEdits.section(project).text("form_role"), !role.isEmpty else
      {
         return nil
      }

      let numbered = forms(try GrowthEdits.species(project, species)).filter { !is_base(self.name($0)) }.map {
         JsonText.repr($0[NAME_KEY].words)
      }

      guard let index = numbered.firstIndex(of: JsonText.repr(name)) else
      {
         return nil
      }

      // Form 0 is the species itself.
      let number = index + 1
      let after = numbered.indices.dropFirst(number).map { "\(numbered[$0]) (\($0 + 1) -> \($0))" }
      let moved = after.isEmpty ? "" : "; the forms after it move down: \(BattleChecks.listed(after))"
      return "Saved \(species) records keep their form number in the \(JsonText.repr(role)) role: number \(number) " +
             "(\(JsonText.repr(name))) then names \(number < numbered.count ? numbered[number] : "no form")\(moved)"
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   /// Adds a form, or the rule back to the species' own, which needs a condition. Says its place.
   /// - Parameter overrides: what it changes of the species, by its key.
   @discardableResult
   public static func add(_ project: BattleProject, _ species: String, _ given: String, when: String? = nil,
                          on: [String]? = nil, overrides: [(String, Json)] = []) throws -> Int
   {
      let entry = try GrowthEdits.species(project, species)
      let taken = forms(entry).map { self.name($0).lowercased() }
      let name = given.trimmed

      guard !name.isEmpty else
      {
         throw DocumentError("a form's name is a word")
      }

      guard !taken.contains(name.lowercased()) else
      {
         throw DocumentError("\(species) already has a form \(JsonText.repr(name))")
      }

      guard is_base(name) || taken.filter({ !is_base($0) }).count < MAX_FORMS else
      {
         throw DocumentError("at most \(MAX_FORMS) forms per species (the engine's limit)")
      }

      let form = JsonObject([(NAME_KEY, .string(name))])

      for (key, value) in overrides
      {
         guard OVERRIDES.contains(key) else
         {
            throw DocumentError("a form overrides \(BattleChecks.listed(OVERRIDES)) (got \(JsonText.repr(key)))")
         }

         form[key] = value.copy()
      }

      form.set(WHEN_KEY, when.flatMap { $0.is_blank ? .none : .some(.string($0.trimmed)) })
      form.set(ON_KEY, try GrowthEdits.check_triggers(on))

      return try project.guarded {
         let list = entry.array_or_new(FORMS_KEY)
         list.append(.object(form))
         return list.count - 1
      }
   }

   /// Removes a form; the later forms' numbers move down.
   public static func remove(_ project: BattleProject, _ species: String, _ name: String) throws
   {
      let (form, entry) = try find(project, species, name)

      try project.guarded {
         let list = entry.array_or_new(FORMS_KEY)
         list.items.removeAll { $0.object === form }

         if list.count == 0
         {
            entry.remove(FORMS_KEY)
         }
      }
   }

   /// Renames a form; the effect code follows when no other species has a form of the name. Says how much followed.
   @discardableResult
   public static func rename(_ project: BattleProject, _ species: String, _ old: String,
                             to given: String) throws -> Int
   {
      let (form, entry) = try find(project, species, old)
      let new = given.trimmed

      guard !is_base(old), !is_base(new) else
      {
         throw DocumentError("\(JsonText.repr(BASE_FORM)) is the species' own form: it is not renamed")
      }

      guard !forms(entry).contains(where: { name($0).lowercased() == new.lowercased() }) else
      {
         throw DocumentError("\(species) already has a form \(JsonText.repr(new))")
      }

      let shared = project.rows("species").filter { other in
         other !== entry && forms(other).contains { $0[NAME_KEY].words == old }
      }.map { $0[NAME_KEY].words }

      if !shared.isEmpty
      {
         let users = try users(project, old)

         guard users.isEmpty else
         {
            throw DocumentError("other species (\(BattleChecks.listed(shared))) have a form \(JsonText.repr(old)) " +
                                "too and the effect logic names it (\(BattleChecks.listed(users))): rename it in " +
                                "each species and the logic together, or give this species' form a name of its own " +
                                "in the logic first")
         }
      }

      return try project.guarded {
         let count = shared.isEmpty
            ? try LogicReferences.follow(project, [LOGIC_LIST], old, to: new, RENAME_LABEL).count : 0
         form[NAME_KEY] = .string(new)
         return count
      }
   }

   /// Sets what a form changes of its species, its condition or its triggers; null leaves it to the species, or takes
   /// the condition and the triggers away.
   public static func set(_ project: BattleProject, _ species: String, _ name: String, _ field: String,
                          _ given: Json) throws
   {
      let form = try find(project, species, name).form
      var value = given.present

      guard FIELDS.contains(field) else
      {
         throw DocumentError("a form's field is one of \(BattleChecks.listed(FIELDS)) (got \(JsonText.repr(field)))")
      }

      if field == ON_KEY
      {
         value = try GrowthEdits.check_triggers(given.array?.items.map(\.words))
      }
      else if field == WHEN_KEY, let when = given.text
      {
         value = when.is_blank ? .none : .some(.string(when.trimmed))
      }

      try project.guarded {
         form.set(field, value.map { $0.copy() })

         if field == WHEN_KEY && !form.has(WHEN_KEY)
         {
            form.remove(ON_KEY)
         }
      }
   }
}
