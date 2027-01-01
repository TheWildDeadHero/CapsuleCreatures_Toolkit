/// The form to copy one of the engine's sample games into a folder, as a game of the user's own.
final class SampleForm: Panel
{
   static let TITLE = "Open a sample"
   static let ACTION = "Copy and open"

   /// The key of the list of samples.
   static let SAMPLES = "samples"

   private static let LIST_WIDTH = 260.0
   private static let HEIGHT = 220.0
   private static let COPY_TEXT = "The copy is a game of your own in the folder below: the sample's files, its own " +
      "copy of the engine data it uses (data/starter) and a build-safe name."

   private let sources: GameSources
   private let samples: [SampleGame]
   private var chosen: String?
   private var folder: String
   private var name = ""

   /// Samples that can't be copied, and why a copy was refused.
   private(set) var message: String

   /// The copy's project manifest, or nil.
   private(set) var made: String?

   init(_ sources: GameSources, folder: String = "")
   {
      self.sources = sources
      self.folder = folder
      let found = sources.samples()
      samples = found.found
      message = found.problems.joined(separator: "\n")
      chosen = samples.first?.id
      super.init()
   }

   var sample: SampleGame? { samples.first { $0.id == chosen } }

   private func set(_ change: () -> Void)
   {
      change()
      refresh()
   }

   override func view() -> Node
   {
      let list = EntryList(samples.map { ListEntry($0.id, $0.name, detail: $0.description, tip: $0.folder) },
                           selected: chosen)
      { [weak self] id in self?.set { self?.chosen = id } }

      return .column(
         .row(Node(.list(list)).with(key: SampleForm.SAMPLES, width: SampleForm.LIST_WIDTH, height: SampleForm.HEIGHT),
              .scroll(description).with(fills: true, height: SampleForm.HEIGHT)),
         .row(.text("Folder", folder, placeholder: "the new game's folder (new or empty), e.g. in your home folder")
              { [weak self] text in self?.set { self?.folder = text } }.with(fills: true),
              .button("Browse...") { [weak self] in self?.browse() }.with(tip: "Pick the new game's folder")),
         .text("Name", name, placeholder: "default: the folder's name")
         { [weak self] text in self?.set { self?.name = text } },
         message.isEmpty ? nil : .label(message, .error))
   }

   private var description: Node
   {
      guard let sample else
      {
         return .label("No sample projects found in the engine.")
      }

      let shared = sample.shared.map(\.place).joined(separator: ", ")
      return .column(.label(sample.name, .heading), .label("\(sample.id), version \(sample.version)", .muted),
                     .label(sample.description), .label(SampleForm.COPY_TEXT),
                     shared.isEmpty ? nil : .label("Engine data copied along: \(shared)", .muted))
   }

   private func browse()
   {
      if let picked = host.open_folder("Folder for the copy", start: folder.isEmpty ? nil : folder)
      {
         set { folder = picked }
      }
   }

   /// Copies the sample. A refusal shows in the form.
   /// - Returns: whether it worked.
   func create() -> Bool
   {
      do
      {
         guard let sample else
         {
            throw DocumentError("no sample is chosen")
         }

         guard !folder.trimmed.isEmpty else
         {
            throw DocumentError("name the new game's folder")
         }

         made = try sample.copy(to: folder.trimmed, name: name.trimmed.isEmpty ? nil : name.trimmed, sources)
         return true
      }
      catch
      {
         set { message = words(for: error) }
         return false
      }
   }
}
