import Foundation

/// What the Plugins page needs of the other pages, and games that other programs change.
extension Studio
{
   private static let CHANGED = "Files changed"

   func connect_plugins()
   {
      let page = plugins
      page.other_pages = { [weak self, weak page] in self?.pages.filter { $0 !== page } ?? [] }
      page.map_in_front = { [weak self] in self?.world.session?.map_name }
      page.show_map = { [weak self] name in
         guard let self, let session = world.session, session.world.map_names.contains(name) else
         {
            return
         }

         show_page(world.id)
         world.show_map(name)
      }

      // A plugin's program reads the game's files, and may change them.
      page.runs.on_start = { [weak self] in
         guard let self, save_for_programs() else
         {
            return false
         }

         if page.runs.running.isEmpty
         {
            page.runs.file_times = file_times()
         }

         return true
      }
      page.runs.on_end = { [weak self] in
         if let self, page.runs.file_times != file_times()
         {
            page.runs.file_times = read_again(than: page.runs.file_times)
         }
      }
   }

   /// Saves, and remembers that it was not a plugin that changed those files.
   func saving(_ save: () throws -> Void) rethrows
   {
      guard !plugins.runs.running.isEmpty else
      {
         return try save()
      }

      let before = file_times()
      try save()

      for (path, time) in file_times() where before[path] != time
      {
         plugins.runs.file_times[path] = time
      }
   }

   /// The files of the open game that a page may have open, with the times they changed.
   private func file_times() -> [String: Date]
   {
      guard let file else
      {
         return [:]
      }

      let folders = Set(pages.compactMap(\.file).filter { $0 != project.file }.map(Files.folder))
      let paths = [file] + pages.compactMap(\.file) + folders.flatMap { Files.all_files(in: $0) }.filter {
         $0.hasSuffix(".json")
      }
      return Dictionary(paths.map { ($0, Files.changed($0) ?? .distantPast) }) { first, _ in first }
   }

   /// Reads the game again after another program changed its files.
   /// - Returns: the times of the files now.
   private func read_again(than before: [String: Date]) -> [String: Date]
   {
      let now = file_times()

      guard let file else
      {
         return now
      }

      let names = now.filter { before[$0.key] != $0.value }.keys.sorted()
         .map { Files.relative($0, to: Files.folder(of: file)) }
      let front = page.id
      let question = "A plugin changed files of this game. Read them again? The unsaved changes made here are lost " +
                     "then; saving later would undo the plugin's.\n\n" + names.joined(separator: "\n")

      guard !dirty || host.confirm(Studio.CHANGED, question, action: "Read Again") else
      {
         return now
      }

      let map = world.session?.map_name
      let part = plugins.part
      _ = open_game(file, is_settled: true)
      map.map { world.session?.select_map($0) }
      show_page(front)
      plugins.show(part)
      on_status("The game was read again: a plugin changed \(names.count) of its files")
      return now
   }
}
