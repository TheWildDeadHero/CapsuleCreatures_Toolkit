/// The open game's documents, one for each file: a file two pages change stays one document, so saving on one page
/// does not undo what the other changed.
///
/// A page that opens a file holds it until it lets go. A document nobody holds is forgotten once it is saved.
public final class Workspace
{
   private var documents: [String: Document] = [:]
   private var holders: [String: Set<ObjectIdentifier>] = [:]

   public init() {}

   /// The open document of a file, or nil.
   public func find(_ path: String) -> Document? { documents[Files.real_path(path)] }

   /// The document of a file: the open one, or opened now.
   public func open(_ path: String, schema: String, for owner: AnyObject) throws -> Document
   {
      let place = Files.real_path(path)
      forget_free()

      if let document = documents[place], document.schema != schema
      {
         throw DocumentError("\(place) is open as \(document.schema), not \(schema)")
      }

      let document = try documents[place] ?? Document.open(place, schema: schema)
      documents[place] = document
      holders[place, default: []].insert(ObjectIdentifier(owner))
      return document
   }

   /// Shares a document a page made itself. When its file is open already, that document is the shared one.
   public func adopt(_ document: Document, for owner: AnyObject) -> Document
   {
      let place = Files.real_path(document.path)
      let shared = documents[place] ?? document
      documents[place] = shared
      holders[place, default: []].insert(ObjectIdentifier(owner))
      return shared
   }

   /// Lets go of what a page holds, besides some documents it keeps.
   public func release(_ owner: AnyObject, keep: [Document] = [])
   {
      let kept = Set(keep.map { Files.real_path($0.path) })

      for place in holders.keys where !kept.contains(place)
      {
         holders[place]?.remove(ObjectIdentifier(owner))
      }

      forget_free()
   }

   /// Forgets a document with its unsaved changes: nothing names its file any more.
   func drop(_ document: Document)
   {
      let place = Files.real_path(document.path)
      (documents[place], holders[place]) = (nil, nil)
   }

   /// Forgets every document, also unsaved ones: another game is opened.
   public func close() { (documents, holders) = ([:], [:]) }

   private func forget_free()
   {
      holders = holders.filter { !$1.isEmpty }
      documents = documents.filter { holders[$0] != nil || $1.dirty }
   }

   /// The documents with unsaved changes.
   public var dirty: [Document] { documents.values.filter(\.dirty).sorted { $0.path < $1.path } }

   /// The unsaved documents no page holds any more: no page asks about them.
   public var orphans: [Document]
   {
      forget_free()
      return dirty.filter { holders[Files.real_path($0.path)] == nil }
   }

   /// Writes every document with unsaved changes.
   /// - Returns: the files written.
   @discardableResult
   public func save_dirty() throws -> [String]
   {
      let changed = dirty
      try changed.forEach { try $0.save() }
      forget_free()
      return changed.map(\.path)
   }
}
