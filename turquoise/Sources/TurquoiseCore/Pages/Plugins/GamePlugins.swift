import Foundation

/// The open game's plugins: which it lists, the program they run in, and what they add. The tabs of the Plugins page
/// share it.
final class GamePlugins
{
   enum State
   {
      /// The game lists no plugins: Python is not needed.
      case empty
      case loading
      case loaded(PluginRegistry)

      /// None of them runs.
      case failed(String)
   }

   /// A question on its way: one thread at a time has it.
   private final class Errand: @unchecked Sendable
   {
      private let process: PluginProcess
      private let question: JsonObject
      private let take: (Result<Json, Error>) -> Void
      private var answer: Result<Json, Error>?

      init(_ process: PluginProcess, _ question: JsonObject, _ take: @escaping (Result<Json, Error>) -> Void)
      {
         self.process = process
         self.question = question
         self.take = take
      }

      /// Beside the editor.
      func run() { answer = Result { try process.ask(question) } }

      /// On the editor's thread.
      func finish() { answer.map(take) }
   }

   /// How work leaves the editor's thread and comes back to it.
   struct Threads
   {
      typealias Work = @Sendable () -> Void

      let away: (@escaping Work) -> Void
      let back: (@escaping Work) -> Void

      /// Beside the editor, one after another.
      static var beside: Threads
      {
         let line = DispatchQueue(label: "plugins")
         return Threads(away: { line.async(execute: $0) }, back: { DispatchQueue.main.async(execute: $0) })
      }

      /// At once: for tests.
      static let at_once = Threads(away: { $0() }, back: { $0() })
   }

   /// The project manifest.
   let document: Document
   let toolkit: String?
   let engine: String?

   /// Whether the toolkit is the one inside the application.
   let is_toolkit_shipped: Bool

   /// Called when a tab may show something else.
   var on_change: () -> Void = {}

   private let store: PluginStore
   private let threads: Threads
   private var process: PluginProcess?

   /// The plugins the program was started with; nil: it was not.
   private var started: [String]?

   private(set) var state = State.empty

   init(_ document: Document, _ store: PluginStore, toolkit: String?, engine: String?, is_toolkit_shipped: Bool,
        threads: Threads)
   {
      self.document = document
      self.store = store
      self.toolkit = toolkit
      self.engine = engine
      self.is_toolkit_shipped = is_toolkit_shipped
      self.threads = threads
   }

   deinit { process?.stop() }

   var registry: PluginRegistry
   {
      if case .loaded(let registry) = state { return registry }
      return PluginRegistry()
   }

   /// Why no plugin runs, or nil.
   var failure: String?
   {
      if case .failed(let words) = state { return words }
      return nil
   }

   var is_loading: Bool
   {
      if case .loading = state { return true }
      return false
   }

   /// The full paths of the plugins the game lists; none when the list can't be read.
   var folders: [String] { (try? PluginFolders.listed(document.data, at: document.path)) ?? [] }

   var data: PluginData { PluginData(document.path, registry.connectors, store) }

   func tools() throws -> PythonTools
   {
      return PythonTools(toolkit: try found_toolkit(), engine: engine, is_shipped: is_toolkit_shipped)
   }

   private func found_toolkit() throws -> String
   {
      guard let toolkit else
      {
         throw DocumentError("The toolkit's Python code, which plugins need, was not found.")
      }

      return toolkit
   }

   // -- loading ------------------------------------------------------------------------------------------------------

   /// Loads the plugins when the list is another one than before.
   func load_if_changed()
   {
      if started != folders
      {
         load()
      }
   }

   /// Loads the plugins again: their code may have changed.
   func load()
   {
      process?.stop()
      let folders = folders
      (process, started) = (nil, folders)

      guard !folders.isEmpty else
      {
         state = .empty
         on_change()
         return
      }

      do
      {
         let made = try PluginProcess(document.path, folders, toolkit: found_toolkit(), engine: engine)
         process = made
         state = .loading
         on_change()
         ask(question("describe"))
         { [weak self] answer in
            guard let self, process === made else
            {
               return
            }

            switch answer
            {
               case .success(let found):
                  state = .loaded(PluginRegistry(found.object ?? JsonObject()))

               case .failure(let error):
                  state = .failed(words(for: error))
            }

            on_change()
         }
      }
      catch
      {
         state = .failed(words(for: error))
         on_change()
      }
   }

   /// Loads the plugins if they are not yet, and waits for them.
   func load_and_wait()
   {
      load_if_changed()

      if is_loading, let found = try? ask_now(question("describe")).object
      {
         state = .loaded(PluginRegistry(found))
      }
   }

   // -- questions ----------------------------------------------------------------------------------------------------

   /// A question about the game as it is edited now.
   func question(_ name: String, _ values: [(String, Json)] = []) -> JsonObject
   {
      let changed = store.changed.filter { $0 !== document } + [document]
      let sources = JsonObject(changed.map { ($0.path, .object($0.data)) })
      return JsonObject([("do", .string(name)), ("sources", .object(sources))] + values)
   }

   /// Changes when a file does that plugins read.
   var edits: String { store.changed.map { "\($0.path):\($0.revision)" }.joined(separator: "\n") }

   /// Asks the plugins beside the editor; the answer comes on the editor's thread.
   func ask(_ question: JsonObject, _ take: @escaping (Result<Json, Error>) -> Void)
   {
      guard let process else
      {
         take(.failure(DocumentError(failure ?? "The game's plugins are not loaded.")))
         return
      }

      // A copy: the editor goes on changing the manifests meanwhile.
      let errand = Errand(process, question.copy(), take)
      let back = threads.back
      threads.away
      {
         errand.run()
         back { errand.finish() }
      }
   }

   /// Asks the plugins and waits: for what the user started and waits for.
   func ask_now(_ question: JsonObject) throws -> Json
   {
      guard let process else
      {
         throw DocumentError(failure ?? "The game's plugins are not loaded.")
      }

      return try process.ask(question)
   }
}

/// An answer of the plugins that is asked for again when what it depends on has changed.
final class KeptAnswer
{
   private var key: String?

   /// The last answer; it stays until the next one is there.
   private(set) var answer: Result<Json, Error>?

   /// Whether a newer answer is on its way.
   private(set) var is_waiting = false

   /// The answer for a key; asks for it when the key is new.
   func get(_ key: String, _ plugins: GamePlugins, _ question: () -> JsonObject) -> Result<Json, Error>?
   {
      if key != self.key
      {
         self.key = key
         is_waiting = true
         plugins.ask(question())
         { [weak self, weak plugins] answer in
            guard let self, key == self.key else
            {
               return
            }

            (self.answer, is_waiting) = (answer, false)
            plugins?.on_change()
         }
      }

      return answer
   }

   func forget() { (key, answer, is_waiting) = (nil, nil, false) }
}
