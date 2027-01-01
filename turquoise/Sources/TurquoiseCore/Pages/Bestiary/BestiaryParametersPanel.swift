/// The parameters every entry has: each one's kind and the kind's settings.
final class BestiaryParametersPanel: BestiaryNamesPanel
{
   /// How a setting is entered.
   private enum Entry
   {
      case number, names, value
      case choice([String])
   }

   private typealias Field = (key: String, label: String, entry: Entry)

   private static let STORAGE = "storage"
   private static let OF = "of"

   /// The settings in the order they show; which ones depends on the kind.
   private static let FIELDS: [Field] = [
      (STORAGE, "Storage", .choice(BestiaryFormat.STORAGES)), ("bits", "Bits", .number), ("min", "Lowest", .number),
      ("max", "Highest / most characters", .number), ("choices", "Choices (a, b)", .names),
      ("flags", "Flags (a, b)", .names), (OF, "Item kind", .choice(BestiaryFormat.ITEM_KINDS)),
      ("length", "Most items", .number), ("default", "Default", .value)]

   /// What was entered and not applied yet: the kind, the settings by key, and whether values go.
   private var kind: String?
   private var entered: [String: String] = [:]
   private var drops_values = false

   init(_ bestiary: Bestiary)
   {
      super.init(bestiary, Words(title: "Parameters (every entry has each)", one: "parameter",
                                 add_tip: "A new parameter",
                                 rename_tip: "Every entry's value follows",
                                 remove_tip: "With every entry's value of it"))
   }

   override var names: [String] { bestiary.parameter_names }

   override func text(of name: String) -> String
   {
      let parameter = try? bestiary.parameter(name)
      let is_saved = parameter?.text(BestiaryParametersPanel.STORAGE) == BestiaryFormat.SAVE
      return "\(name): \(parameter?["kind"].words ?? "")\(is_saved ? " (save)" : "")"
   }

   override func add() throws -> String?
   {
      var (name, kind) = ("", BestiaryFormat.KINDS[0])
      let form = FormPanel { form in
         .column(.text("Name", name) { name = $0.trimmed },
                 .choice("Kind", BestiaryFormat.KINDS, kind) {
                    kind = $0
                    form.refresh()
                 })
      }

      guard host.show_form("Add parameter", form, action: "Add"), !name.isEmpty else
      {
         return nil
      }

      try bestiary.add_parameter(name, kind)
      return name
   }

   override func rename(_ name: String, to new: String) throws { _ = try bestiary.rename_parameter(name, to: new) }

   override func remove(_ name: String) throws { _ = try bestiary.remove_parameter(name) }

   override func move(_ name: String, by delta: Int) throws { _ = try bestiary.move_parameter(name, by: delta) }

   override func forget_form() { (kind, entered, drops_values) = (nil, [:], false) }

   // -- the form -----------------------------------------------------------------------------------------------------

   override func settings_view() -> Node
   {
      guard let name = chosen, let parameter = try? bestiary.parameter(name) else
      {
         return .column()
      }

      let kind = kind ?? parameter.text("kind") ?? ""
      let fields = shown_fields(kind).map { field(name, parameter, $0) }
      return .scroll(.column(
         [Node.choice("Kind", BestiaryFormat.KINDS, kind) { [self] in
            self.kind = $0
            refresh()
         }] + fields +
         [Node.check("Drop every entry's value of it", drops_values) { [self] in
             drops_values = $0
             refresh()
          }.with(tip: "Without it a change the existing values do not fit is refused"),
          .row(button("Apply", "Change the parameter (checked by the compiler)") { [self] in apply(name, kind) })]))
   }

   private func shown_fields(_ kind: String) -> [Field]
   {
      let taken = (try? Bestiary.settings(of: kind)) ?? []
      return BestiaryParametersPanel.FIELDS.filter { taken.contains($0.key) }
   }

   private func text(_ parameter: JsonObject, _ field: Field) -> String
   {
      if let text = entered[field.key]
      {
         return text
      }

      let value = parameter[field.key]

      switch field.entry
      {
         case .number: return value.is_null ? "" : value.words
         case .names: return BestiaryText.joined(value.array?.items.map(\.words) ?? [])
         case .value: return BestiaryText.format(parameter, value)
         case .choice(let options): return value.text ?? options[0]
      }
   }

   private func field(_ name: String, _ parameter: JsonObject, _ field: Field) -> Node
   {
      let text = text(parameter, field)

      func enter(_ text: String)
      {
         entered[field.key] = text
         refresh()
      }

      if case .choice(let options) = field.entry
      {
         return Node.choice(field.label, options, text, enter).with(key: "\(name) \(field.key)")
      }

      return Node.text(field.label, text, placeholder: "(the default)", enter).with(key: "\(name) \(field.key)")
   }

   /// The form's settings; an empty field: the setting goes, its default applies.
   private func settings(_ parameter: JsonObject, _ kind: String) throws -> [(String, Json)]
   {
      var made: [(String, Json)] = []

      for field in shown_fields(kind)
      {
         let text = text(parameter, field).trimmed

         guard !text.isEmpty else
         {
            made.append((field.key, .null))
            continue
         }

         switch field.entry
         {
            case .number:
               guard let number = WholeNumber.read(text) else
               {
                  throw DocumentError("\(field.key): a whole number, got \(JsonText.repr(text))")
               }

               made.append((field.key, .int(number)))

            case .names:
               made.append((field.key, .strings(BestiaryText.names(text))))

            case .value:
               let of = made.first { $0.0 == BestiaryParametersPanel.OF }?.1 ?? .null
               made.append((field.key, try BestiaryText.value(JsonObject([("kind", .string(kind)), ("of", of)]), text)))

            case .choice:
               // The usual storage is not written.
               made.append((field.key, text == BestiaryFormat.STORAGES[0] ? .null : .string(text)))
         }
      }

      return made
   }

   private func apply(_ name: String, _ kind: String)
   {
      let is_done = attempt("Parameter \(name)")
      {
         try bestiary.set_parameter(name, kind: kind, try settings(try bestiary.parameter(name), kind),
                                    clears_values: drops_values)
      }

      if is_done
      {
         forget_form()
         refresh()
      }
   }
}
