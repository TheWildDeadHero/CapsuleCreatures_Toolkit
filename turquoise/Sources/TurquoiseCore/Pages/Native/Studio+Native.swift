import Foundation

/// What the Mac view needs of the Studio: the places to go to, the way back, and the page taken apart.
extension Studio
{
   private static let START = "start"
   private static let START_TITLE = "Start"
   private static let BETWEEN = " \u{203A} "

   /// Whether no game is open and nothing was skipped: then there is only the start page.
   public var is_at_start: Bool { front !== page }

   /// The place in front.
   public var place: Place { Place(page.id, page.front_part) }

   /// The name of what is in front: the part of the page, or the page where it is one piece.
   public var front_title: String { is_at_start ? Studio.START_TITLE : front_part?.title ?? page.title }

   /// The way to what is in front, such as "World > Levels"; empty on the start page.
   public var place_title: String
   {
      let names = is_at_start ? [] : [page.title, front_part?.title].compactMap { $0 }
      return names.joined(separator: Studio.BETWEEN)
   }

   private var front_part: PagePart? { page.parts.first { $0.id == page.front_part } }

   public var can_go_back: Bool { !is_at_start && trail.can_go_back }
   public var can_go_forward: Bool { !is_at_start && trail.can_go_forward }

   /// Notes the place in front, which a page may have changed on its own. Call it after every change.
   public func note_place()
   {
      if !is_at_start
      {
         trail.note(place)
      }
   }

   /// Brings a place to the front.
   public func go_to(_ wanted: Place)
   {
      note_place()
      show(wanted)
      note_place()
   }

   public func go_back() { step(-1) }
   public func go_forward() { step(1) }

   private func step(_ step: Int)
   {
      if !is_at_start, let wanted = trail.go(step)
      {
         show(wanted)
      }
   }

   private func show(_ wanted: Place)
   {
      show_page(wanted.page)

      if let part = wanted.part, part != page.front_part, page.parts.contains(where: { $0.id == part })
      {
         page.show_part(part)
      }

      on_change()
   }

   /// The part in front, with what its page shows around it.
   public var front_shell: PageShell
   {
      let view = front.view()
      return is_at_start || page.parts.isEmpty ? PageShell(view) : PageShell.open(view) ?? PageShell(view)
   }

   /// What the part in front is called in the program.
   public var front_id: String { is_at_start ? Studio.START : page.front_part ?? page.id }

   // -- the sidebar --------------------------------------------------------------------------------------------------

   /// The pages and their parts, as the sidebar lists them.
   /// - Parameter open: the ids of the pages whose parts are listed.
   /// - Parameter search: words; then every page is open and only what has all of them in its name, or in its page's or
   ///   group's, is listed.
   public func navigation(open: Set<String>, search: String = "") -> [NavigationRow]
   {
      let words = search.split(separator: " ")
      let fits = { (names: [String?]) in
         words.allSatisfy { word in names.contains { $0?.range(of: word, options: .caseInsensitive) != nil } }
      }

      return pages.flatMap { page -> [NavigationRow] in
         let parts = page.parts
         let is_open = words.isEmpty ? open.contains(page.id) : true
         let found = is_open ? parts.filter { fits([page.title, $0.group, $0.title]) } : []

         guard words.isEmpty || !found.isEmpty || fits([page.title]) else
         {
            return []
         }

         var rows = [NavigationRow(id: page.id, kind: .page(is_open: parts.isEmpty ? nil : is_open),
                                   title: page.title, place: Place(page.id), is_changed: page.dirty)]
         var group: String?

         for part in found
         {
            if part.group != group, let title = part.group
            {
               rows.append(NavigationRow(id: "\(page.id)/group/\(title)", kind: .group, title: title, place: nil))
            }

            group = part.group
            rows.append(NavigationRow(id: "\(page.id)/\(part.id)", kind: .part, title: part.title,
                                      place: Place(page.id, part.id)))
         }

         return rows
      }
   }
}
