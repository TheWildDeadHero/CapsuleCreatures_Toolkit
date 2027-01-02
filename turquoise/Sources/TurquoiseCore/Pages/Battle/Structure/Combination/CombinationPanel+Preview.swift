/// What a combination method is tried with.
struct CombinationPreview
{
   /// An input: a species or a boxed creature with its level, or an item with how many the bag holds.
   struct Input
   {
      var name: String?
      var level = CombinationPreview.LEVELS.lowerBound
      var held = CombinationPreview.HELD_START
   }

   static let LEVELS = 1...100

   /// How many of an item the bag may hold, and how many it holds to begin with.
   static let HELD = 0...999
   static let HELD_START = 99

   /// The test save whose creatures are offered; nil: species and levels are typed.
   var save: String?

   /// The inputs by their places.
   var inputs: [Int: Input] = [:]

   /// The context values, flags and variables the conditions read.
   var state = ""
}

// What a method gives for some inputs.
extension CombinationPanel
{
   /// The words of the preview's controls.
   enum PreviewLabel
   {
      static let SAVE = "Creatures of"
      static let STATE = "State"

      static func input(_ index: Int) -> String { "Input \(index + 1)" }
      static func level(_ index: Int) -> String { "Level \(index + 1)" }
      static func held(_ index: Int) -> String { "Held \(index + 1)" }
   }

   static let NO_INPUT = "(none)"
   static let TYPED_INPUTS = "(type species and levels)"

   private func boxed() -> [JsonObject]?
   {
      return preview.save.map { (try? TestSave.open(project, $0))?.boxed_entries ?? [] }
   }

   private static func text(_ creature: JsonObject) -> String
   {
      let level = creature.get("level", missing: 1).words
      return "slot \(creature["slot"].words): \(creature["species"].words) Lv \(level)"
   }

   func preview_form(_ name: String, _ method: JsonObject) -> Node
   {
      let saves = TestSave.names(project)
      preview.save = preview.save.flatMap { saves.contains($0) ? $0 : nil }
      let (fields, given) = inputs(method)

      return .column(
         .row([.choice(PreviewLabel.SAVE, [CombinationPanel.TYPED_INPUTS] + saves,
                       preview.save ?? CombinationPanel.TYPED_INPUTS)
         { [weak self] picked in
            self?.preview.save = picked == CombinationPanel.TYPED_INPUTS ? nil : picked
            self?.preview.inputs = [:]
            self?.refresh()
         }]),
         .column(fields),
         .text(PreviewLabel.STATE, preview.state,
               placeholder: "Context values, flags and variables (NAME=VALUE, flag.NAME=1, var.NAME=5)")
         { [weak self] in
            self?.preview.state = $0
            self?.refresh()
         },
         .label(outcome(name, given)))
   }

   /// The fields of the inputs, and the records of those that are chosen.
   private func inputs(_ method: JsonObject) -> (fields: [Node], records: [JsonObject])
   {
      let slots = CombineEdits.slots(of: method)
      let creatures = boxed()
      let texts = creatures?.map(CombinationPanel.text) ?? project.names_of("species")
      var (fields, records): ([Node], [JsonObject]) = ([], [])

      // The place of the next creature's slot: the creatures of a save fill those in order.
      var place = 0

      for index in 0..<CombineEdits.count(of: method).max
      {
         let input = preview.inputs[index] ?? CombinationPreview.Input()

         if slots.indices.contains(index), CombineSlotEdits.is_item(slots[index])
         {
            let items = CombineSlotEdits.item_choices(project, slots[index])
            let item = input.name.flatMap { items.contains($0) ? $0 : nil }
            fields.append(.row(name_field(index, items, item),
                               number(PreviewLabel.held(index), index, input.held, CombinationPreview.HELD, \.held)
                                  .with(tip: "How many the bag holds")))
            records += item.map { [JsonObject([("item", .string($0)), ("held", .int(input.held))])] } ?? []
            continue
         }

         let usual = creatures != nil && texts.indices.contains(place) ? texts[place] : nil
         let is_known = input.name.map { texts.contains($0) || $0 == CombinationPanel.NO_INPUT } == true
         let shown = is_known ? input.name : usual
         let level = creatures == nil
            ? number(PreviewLabel.level(index), index, input.level, CombinationPreview.LEVELS, \.level) : nil
         fields.append(.row(name_field(index, texts, shown), level))
         place += 1

         if let shown, let at = texts.firstIndex(of: shown)
         {
            records.append(creatures?[at].copy() ?? JsonObject([("species", .string(shown)),
                                                                ("level", .int(input.level))]))
         }
      }

      return (fields, records)
   }

   private func name_field(_ index: Int, _ names: [String], _ shown: String?) -> Node
   {
      return .choice(PreviewLabel.input(index), [CombinationPanel.NO_INPUT] + names, shown ?? CombinationPanel.NO_INPUT)
      { [weak self] picked in
         self?.preview.inputs[index, default: CombinationPreview.Input()].name = picked
         self?.refresh()
      }
   }

   private func number(_ label: String, _ index: Int, _ value: Int, _ range: ClosedRange<Int>,
                       _ part: WritableKeyPath<CombinationPreview.Input, Int>) -> Node
   {
      return .number(label, value, range) { [weak self] typed in
         self?.preview.inputs[index, default: CombinationPreview.Input()][keyPath: part] = typed
         self?.refresh()
      }
   }

   private func outcome(_ name: String, _ given: [JsonObject]) -> String
   {
      guard !given.isEmpty else
      {
         return "(choose the inputs)"
      }

      do
      {
         let state = try CombineText.state(from: preview.state)
         return try CombineOutcome.of(project, name, given, state).text(given)
      }
      catch
      {
         return "(no preview: \(words(for: error)))"
      }
   }
}
