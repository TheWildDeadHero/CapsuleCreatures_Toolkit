/// A part of a page that is shown alone, such as a tab.
public struct PagePart: Equatable
{
   public let id: String
   public let title: String

   /// The title of the group it is in, or nil.
   public var group: String?

   init(_ id: String, _ title: String, group: String? = nil)
   {
      self.id = id
      self.title = title
      self.group = group
   }
}

/// Where the user can go: a page, or a part of one.
public struct Place: Hashable
{
   public let page: String
   public let part: String?

   public init(_ page: String, _ part: String? = nil)
   {
      self.page = page
      self.part = part
   }
}

/// The places the user was at, for going back and forward.
struct Trail
{
   private static let MOST_PLACES = 50

   private var places: [Place] = []
   private var at = 0

   var can_go_back: Bool { at > 0 }
   var can_go_forward: Bool { at + 1 < places.count }

   /// Notes the place in front. Going on from an earlier place forgets those after it.
   mutating func note(_ place: Place)
   {
      guard !places.indices.contains(at) || places[at] != place else
      {
         return
      }

      places = Array((places.prefix(at + 1) + [place]).suffix(Trail.MOST_PLACES))
      at = places.count - 1
   }

   /// Goes a step along the places: -1 back, 1 forward.
   /// - Returns: the place there, or nil at the end of the way.
   mutating func go(_ step: Int) -> Place?
   {
      guard places.indices.contains(at + step) else
      {
         return nil
      }

      at += step
      return places[at]
   }
}

/// A row of the sidebar.
public struct NavigationRow: Identifiable, Equatable
{
   public enum Kind: Equatable
   {
      /// A page; whether its parts are listed below it, or nil when it has none.
      case page(is_open: Bool?)

      /// The title of a group of parts.
      case group
      case part
   }

   public let id: String
   public let kind: Kind
   public let title: String

   /// Where it leads; nil for a group's title.
   public let place: Place?

   /// Whether it has changes that are not saved.
   public var is_changed = false
}
