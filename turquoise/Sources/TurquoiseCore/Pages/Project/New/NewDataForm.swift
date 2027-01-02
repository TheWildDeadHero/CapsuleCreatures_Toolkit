/// The form for a new game or for new battle data: a template, the folder, and the game's name or the template's parts.
/// Nothing is overwritten.
final class NewDataForm: Panel
{
   enum Kind: String
   {
      case game = "New game"
      case battle_data = "New battle data"
   }

   /// The key of the list of templates.
   static let TEMPLATES = "templates"
   static let ACTION = "Create"

   private static let FIRST_CHOICE = "starter"
   private static let LIST_WIDTH = 260.0
   private static let HEIGHT = 260.0

   let kind: Kind
   private let sources: GameSources
   private let templates: [GameTemplate]
   private var chosen: String?
   private var left_out: Set<String> = []
   private var folder: String
   private var name = ""

   /// Templates that can't be used, and why nothing was made.
   private(set) var message: String

   /// The project manifest or battle manifest that was made, or nil.
   private(set) var made: String?

   init(_ kind: Kind, _ sources: GameSources, folder: String = "")
   {
      self.kind = kind
      self.sources = sources
      self.folder = folder
      let found = sources.templates()
      templates = found.found
      message = found.problems.joined(separator: "\n")
      chosen = (templates.first { $0.id == NewDataForm.FIRST_CHOICE } ?? templates.first)?.id
      super.init()
   }

   private var template: GameTemplate? { templates.first { $0.id == chosen } }

   private var parts: [String] { (template?.parts.keys ?? []).filter { !left_out.contains($0) } }

   private func set(_ change: () -> Void)
   {
      change()
      refresh()
   }

   // -- showing ------------------------------------------------------------------------------------------------------

   override func view() -> Node
   {
      let list = EntryList(templates.map { ListEntry($0.id, $0.label, tip: $0.folder) }, selected: chosen)
      { [weak self] id in self?.set { self?.chosen = id } }

      return .column(
         .row(Node(.list(list)).with(key: NewDataForm.TEMPLATES, width: NewDataForm.LIST_WIDTH,
                                     height: NewDataForm.HEIGHT),
              .scroll(description).with(fills: true, height: NewDataForm.HEIGHT)),
         kind == .battle_data ? part_boxes : nil,
         folder_row,
         kind == .game ? .text("Name", name, placeholder: "default: the folder's name")
         { [weak self] text in self?.set { self?.name = text } } : nil,
         message.isEmpty ? nil : .label(message, .error))
   }

   private var description: Node
   {
      guard let template else
      {
         return .label("No templates found.")
      }

      let parts = template.parts.entries.map { Node.label("\($0.0): \($0.1.joined(separator: ", "))", .muted) }
      return .column([.label(template.name, .heading), .label(template.label, .muted)] +
                     (template.description.isEmpty ? [] : [.label(template.description)]) + parts)
   }

   private var part_boxes: Node
   {
      let given = template?.parts.keys ?? []

      return .row([.label("Parts")] + GameTemplate.PARTS.map { part in
         .check(part.capitalized, given.contains(part) && !left_out.contains(part))
         { [weak self] _ in
            self?.set { self?.left_out = (self?.left_out ?? []).symmetricDifference([part]) }
         }.with(enabled: given.contains(part))
      })
   }

   private var folder_row: Node
   {
      let hint = kind == .game ? "the new game's folder (new or empty)" : "the folder the battle data goes in"
      return .row(
         .text("Folder", folder, placeholder: hint)
         { [weak self] text in self?.set { self?.folder = text } }.with(fills: true),
         .button("Browse...") { [weak self] in self?.browse() }.with(tip: "Pick the folder"))
   }

   private func browse()
   {
      let title = kind == .game ? "Folder for the new game" : "Folder for the new battle data"

      if let picked = host.open_folder(title, start: folder.isEmpty ? nil : folder)
      {
         set { folder = picked }
      }
   }

   // -- making -------------------------------------------------------------------------------------------------------

   /// Makes the game or copies the battle data. A refusal shows in the form.
   /// - Returns: whether it worked.
   func create() -> Bool
   {
      do
      {
         let place = folder.trimmed

         guard let template else
         {
            throw DocumentError("no template is chosen")
         }

         guard !place.isEmpty else
         {
            throw DocumentError("name the folder")
         }

         made = kind == .game
            ? try NewGame.make(Files.full_path(place), template, name: name.trimmed.isEmpty ? nil : name.trimmed,
                               sources)
            : try copy_battle_data(template, to: Files.full_path(place))
         return true
      }
      catch
      {
         set { message = words(for: error) }
         return false
      }
   }

   private func copy_battle_data(_ template: GameTemplate, to place: String) throws -> String
   {
      guard !parts.isEmpty else
      {
         throw DocumentError("tick at least one part")
      }

      let written = try template.apply(to: place, parts)
      let present = Files.join(place, NewGame.BATTLE_FILE)

      guard let battle = NewGame.battle_manifest(written) ?? (Files.is_file(present) ? present : nil) else
      {
         throw DocumentError("copied \(written.count) file(s), but the folder has no \(NewGame.BATTLE_FILE) yet: " +
                             "copy the content part too to open it")
      }

      return battle
   }
}
