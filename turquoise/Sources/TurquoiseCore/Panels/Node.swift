/// One control of a panel, described without a window. A panel's `view()` returns a tree of nodes; the application
/// shows each with the system's own control and shows the panel again after a change.
public struct Node
{
   /// What the control is.
   public private(set) var kind: NodeKind

   /// Tells a node from its siblings when their number or order changes. A control keeps its state (text being typed,
   /// scrolling) as long as its place or key and its kind stay the same.
   public private(set) var key: String?

   /// What the pointer shows over the control.
   public private(set) var tip: String?

   /// Whether the control takes input.
   public private(set) var is_enabled = true

   /// Whether its label is for people who can't see the page only: what it is for is written beside it already.
   public private(set) var is_label_hidden = false

   /// Whether it takes the free space in a row, column or split; else only what it needs.
   public private(set) var fills = false

   /// Its size in points, or nil for what it needs. In a split it is where the pane starts.
   public private(set) var width: Double?
   public private(set) var height: Double?

   public init(_ kind: NodeKind)
   {
      self.kind = kind
   }

   /// The node with other settings; what is left out stays.
   public func with(key: String? = nil, tip: String? = nil, enabled: Bool? = nil, fills: Bool? = nil,
                    width: Double? = nil, height: Double? = nil, label_hidden: Bool? = nil) -> Node
   {
      var made = self
      made.key = key ?? self.key
      made.tip = tip ?? self.tip
      made.is_enabled = enabled ?? is_enabled
      made.fills = fills ?? self.fills
      made.width = width ?? self.width
      made.height = height ?? self.height
      made.is_label_hidden = label_hidden ?? is_label_hidden
      return made
   }

   /// The node with the same settings around something else.
   func holding(_ kind: NodeKind) -> Node
   {
      var made = self
      made.kind = kind
      return made
   }

   /// The node without a size of its own: it takes what there is.
   func filling() -> Node
   {
      var made = self
      (made.width, made.height, made.fills) = (nil, nil, true)
      return made
   }

   /// The node with what `change` gives in place of each node directly inside. An embedded panel is shown on its own,
   /// so it stays as it is.
   func with_children(_ change: (Node) -> Node) -> Node
   {
      switch kind
      {
         case .column(let items):
            return holding(.column(items.map(change)))

         case .row(let items):
            return holding(.row(items.map(change)))

         case .split(let is_horizontal, let panes):
            return holding(.split(is_horizontal: is_horizontal, panes.map(change)))

         case .scroll(let content):
            return holding(.scroll(change(content)))

         case .group(let title, let content):
            return holding(.group(title, change(content)))

         case .tabs(let tabs):
            return holding(.tabs(Tabs(tabs.tabs, selected: tabs.selected, content: change(tabs.content),
                                      select: tabs.select)))

         default:
            return self
      }
   }

   /// The nodes inside this one.
   public var children: [Node]
   {
      switch kind
      {
         case .column(let items), .row(let items), .split(_, let items):
            return items

         case .scroll(let content), .group(_, let content):
            return [content]

         case .tabs(let tabs):
            return [tabs.content]

         case .embedded(let panel):
            return [panel.view()]

         default:
            return []
      }
   }
}

/// The kinds of controls.
public indirect enum NodeKind
{
   /// Nodes below each other.
   case column([Node])

   /// Nodes beside each other.
   case row([Node])

   /// Panes beside (or below) each other, with boundaries the user drags.
   case split(is_horizontal: Bool, [Node])

   /// A node that scrolls when it is larger than its place.
   case scroll(Node)

   /// A titled box around nodes that belong together.
   case group(String, Node)
   case tabs(Tabs)
   case label(String, TextStyle)
   case button(PushButton)
   case menu_button(String, [MenuEntry])
   case text_field(TextEntry)
   case number_field(NumberEntry)

   /// A whole number set with a slider.
   case slider(NumberEntry)
   case choice(Choice)
   case check(Check)
   case code(CodeField)
   case list(EntryList)

   /// A program's output as it grows; it follows the end while that is in view.
   case log(OutputLog)
   case table(DataTable)
   case picture(PixelPicture)
   case gallery(Gallery)

   /// Another panel inside this one. A change in it shows only its own part of the window again.
   case embedded(Panel)

   /// The map editor, the one control the application draws itself: maps are too large for a picture.
   case map_editor(MapSession)
}

// Shorter ways to write the common nodes.
extension Node
{
   /// Nodes below each other. Nil entries are left out, so a condition can stand in the list.
   public static func column(_ items: Node?...) -> Node { Node(.column(items.compactMap { $0 })) }
   public static func column(_ items: [Node]) -> Node { Node(.column(items)) }

   /// Nodes beside each other. Nil entries are left out.
   public static func row(_ items: Node?...) -> Node { Node(.row(items.compactMap { $0 })) }

   public static func row(_ items: [Node]) -> Node { Node(.row(items)) }

   public static func split(is_horizontal: Bool, _ panes: Node...) -> Node
   {
      return Node(.split(is_horizontal: is_horizontal, panes))
   }

   public static func scroll(_ content: Node) -> Node { Node(.scroll(content)) }
   public static func group(_ title: String, _ content: Node) -> Node { Node(.group(title, content)) }
   public static func label(_ text: String, _ style: TextStyle = .normal) -> Node { Node(.label(text, style)) }

   public static func button(_ label: String, is_primary: Bool = false, _ click: @escaping () -> Void) -> Node
   {
      return Node(.button(PushButton(label: label, is_primary: is_primary, click: click)))
   }

   public static func text(_ label: String, _ value: String, placeholder: String = "",
                           _ commit: @escaping (String) -> Void) -> Node
   {
      return Node(.text_field(TextEntry(label: label, value: value, placeholder: placeholder, commit: commit)))
   }

   public static func number(_ label: String, _ value: Int, _ range: ClosedRange<Int>,
                             _ commit: @escaping (Int) -> Void) -> Node
   {
      return Node(.number_field(NumberEntry(label: label, value: value, range: range, commit: commit)))
   }

   public static func slider(_ label: String, _ value: Int, _ range: ClosedRange<Int>,
                             _ commit: @escaping (Int) -> Void) -> Node
   {
      return Node(.slider(NumberEntry(label: label, value: value, range: range, commit: commit)))
   }

   /// A list of names of which one is chosen.
   public static func choice(_ label: String, _ names: [String], _ chosen: String?,
                             _ select: @escaping (String) -> Void) -> Node
   {
      return Node(.choice(Choice(label: label, options: names, selected: names.firstIndex { $0 == chosen }) {
         select(names[$0])
      }))
   }

   /// A text field with a menu of names to pick from, for names that may not exist yet.
   public static func text(_ label: String, _ value: String, names: [String], placeholder: String = "",
                           _ commit: @escaping (String) -> Void) -> Node
   {
      let entries = names.map { name in MenuEntry(name, ticked: name == value) { commit(name) } }
      return .row(.text(label, value, placeholder: placeholder, commit).with(fills: true),
                  Node(.menu_button("Pick", entries)).with(enabled: !names.isEmpty))
   }

   public static func check(_ label: String, _ value: Bool, _ set: @escaping (Bool) -> Void) -> Node
   {
      return Node(.check(Check(label: label, value: value, set: set)))
   }
}

/// Tabs, of which the chosen one's content is shown.
public struct Tabs
{
   public struct Tab
   {
      /// Its name in the program.
      public let id: String

      /// Its name on the tab.
      public let title: String

      public init(_ id: String, _ title: String)
      {
         self.id = id
         self.title = title
      }
   }

   public let tabs: [Tab]
   public let selected: String
   public let select: (String) -> Void

   /// The chosen tab's content. Give it the tab's id as its key.
   public let content: Node

   public init(_ tabs: [Tab], selected: String, content: Node, select: @escaping (String) -> Void)
   {
      self.tabs = tabs
      self.selected = selected
      self.content = content
      self.select = select
   }
}

/// How a text looks.
public enum TextStyle
{
   case normal, heading, muted, error, warning, mono
}

public struct PushButton
{
   public let label: String

   /// Whether it is the suggested one.
   public let is_primary: Bool
   public let click: () -> Void
}

/// An entry of a menu; without an action and without entries of its own it is a separating line.
public struct MenuEntry
{
   public let label: String
   public let click: (() -> Void)?
   public var is_enabled = true

   /// Whether it has a check mark.
   public var is_ticked = false

   /// Its key with Command held in the menu bar, such as "s"; a capital letter needs Shift too. A function key, such
   /// as "F5" or "shift+F5", needs no Command.
   public var shortcut = ""

   /// The menu it opens.
   public var entries: [MenuEntry] = []

   public init(_ label: String = "", enabled: Bool = true, ticked: Bool = false, shortcut: String = "",
               entries: [MenuEntry] = [], _ click: (() -> Void)? = nil)
   {
      self.label = label
      self.click = click
      self.entries = entries
      self.shortcut = shortcut
      is_enabled = enabled
      is_ticked = ticked
   }
}

/// A menu of the menu bar.
public struct PageMenu
{
   public let title: String
   public let entries: [MenuEntry]

   public init(_ title: String, _ entries: [MenuEntry])
   {
      self.title = title
      self.entries = entries
   }
}

/// A field for text. The change is taken when the user leaves the field or presses Enter; the field shows the node's
/// value again after the panel's update.
public struct TextEntry
{
   public let label: String
   public let value: String
   public let placeholder: String
   public let commit: (String) -> Void
}

/// A field for a whole number.
public struct NumberEntry
{
   public let label: String
   public let value: Int
   public let range: ClosedRange<Int>
   public let commit: (Int) -> Void
}

/// A drop-down list.
public struct Choice
{
   public let label: String
   public let options: [String]

   /// The chosen one's position, or nil.
   public let selected: Int?
   public let select: (Int) -> Void

   public init(label: String, options: [String], selected: Int?, select: @escaping (Int) -> Void)
   {
      self.label = label
      self.options = options
      self.selected = selected
      self.select = select
   }
}

/// A check box.
public struct Check
{
   public let label: String
   public let value: Bool
   public let set: (Bool) -> Void
}

/// An editor for source text, with line numbers and colors. All places count UTF-16 units, as text views do.
public struct CodeField
{
   /// Meanings of a stretch of source text.
   public enum SpanKind
   {
      case keyword, type, text, number, comment, reference

      /// Text that means nothing where it stands.
      case problem
   }

   /// A stretch of text with one meaning.
   public struct Span: Equatable
   {
      public let start: Int
      public let length: Int
      public let kind: SpanKind

      public init(_ start: Int, _ length: Int, _ kind: SpanKind)
      {
         self.start = start
         self.length = length
         self.kind = kind
      }
   }

   /// A problem shown at a place: the line and column count from 1.
   public struct Mark: Equatable
   {
      public let line: Int
      public let column: Int
      public let is_error: Bool
      public let message: String
   }

   /// A place to show. Each new number moves the cursor there once.
   public struct Target: Equatable
   {
      public let number: Int
      public let line: Int
      public let column: Int

      /// Whether typing goes on there; else the place only comes into view.
      public var takes_focus = true
   }

   /// A text to put in at the cursor. Each new number puts it in once.
   public struct Insertion: Equatable
   {
      public let number: Int
      public let text: String
   }

   public let text: String
   public var is_read_only = false

   /// Whether it is a field of one line for an expression: without line numbers, and Enter ends the typing.
   public var is_line = false
   public var placeholder = ""
   public var marks: [Mark] = []
   public var target: Target?
   public var insertion: Insertion?

   /// Called with the new text after every change the user makes.
   public let commit: (String) -> Void

   /// Finds what to color.
   public let color: (String) -> [Span]

   /// The words that may follow a text, the source before the cursor.
   public var complete: (String) -> [String] = { _ in [] }

   /// The help of a word, given the source before it.
   public var help: (String, String) -> String? = { _, _ in nil }

   /// Called when the user starts typing in it, and when they leave it or press Enter in a field of one line.
   public var focus: () -> Void = {}
   public var finish: () -> Void = {}

   public init(text: String, color: @escaping (String) -> [Span], commit: @escaping (String) -> Void)
   {
      self.text = text
      self.color = color
      self.commit = commit
   }
}

/// A button that changes the entries of the list it belongs to. The Mac view shows it with the list, in the list's
/// context menu and on a key; the Python editor's layout shows it as a button beside the list.
public struct ListAction
{
   public let role: ActionRole
   public let label: String
   public let tip: String?
   public let is_enabled: Bool
   public let click: () -> Void
}

/// An entry of a list or tree.
public struct ListEntry
{
   /// Its name in the program, unique in the list.
   public let id: String
   public let text: String

   /// A remark after the text.
   public let detail: String
   public let style: TextStyle
   public let tip: String?

   /// Whether it is ticked; nil: it has no check box.
   public let ticked: Bool?

   /// Whether a branch starts open.
   public let starts_open: Bool

   /// What its text means, for the color of source text; nil: the style's color.
   public var tint: CodeField.SpanKind?

   private let given: [ListEntry]
   private let read: (() -> [ListEntry])?

   /// The entries below it, in a tree.
   public var entries: [ListEntry] { read?() ?? given }

   /// Whether there are entries below it; asking does not read them.
   public var has_entries: Bool { read != nil || !given.isEmpty }

   /// Whether the entries below it are read when it opens: big trees fill themselves so.
   public var reads_later: Bool { read != nil }

   public init(_ id: String, _ text: String, detail: String = "", style: TextStyle = .normal, tip: String? = nil,
               ticked: Bool? = nil, starts_open: Bool = true, entries: [ListEntry] = [],
               read: (() -> [ListEntry])? = nil)
   {
      self.id = id
      self.text = text
      self.detail = detail
      self.style = style
      self.tip = tip
      self.ticked = ticked
      self.starts_open = starts_open
      self.given = entries
      self.read = read
   }
}

/// A list of entries, or a tree when entries have entries.
public struct EntryList
{
   public let entries: [ListEntry]

   /// The picked entry's id, or nil.
   public let selected: String?
   public let select: (String) -> Void

   /// Called on a double click or Enter.
   public let activate: ((String) -> Void)?

   /// Called when an entry's check box is clicked.
   public let tick: ((String, Bool) -> Void)?

   /// Where a dragged entry is let go: at another one's upper or lower edge, or on it.
   public enum DropPlace
   {
      case above, below, on
   }

   /// What can be done with its entries, in the Mac view.
   public var actions: [ListAction] = []

   /// Takes an entry dragged to another one; nil: entries can't be dragged.
   public var drop: ((_ dragged: String, _ target: String, _ place: DropPlace) -> Void)?

   public init(_ entries: [ListEntry], selected: String?, activate: ((String) -> Void)? = nil,
               tick: ((String, Bool) -> Void)? = nil, select: @escaping (String) -> Void)
   {
      self.entries = entries
      self.selected = selected
      self.select = select
      self.activate = activate
      self.tick = tick
   }
}

/// A table whose rows can be picked and whose cells can be changed.
public struct DataTable
{
   /// How the cells of a column are changed.
   public enum Input: Equatable
   {
      case fixed, text

      /// By picking one of these.
      case choice([String])

      /// By a check box: a cell's text is `TICKED`, `CLEARED`, or empty where there is no box.
      case check
   }

   public struct Column
   {
      public let title: String
      public let input: Input

      /// Its width in points, or nil for a share of the rest.
      public let width: Double?

      public init(_ title: String, _ input: Input = .fixed, width: Double? = nil)
      {
         self.title = title
         self.input = input
         self.width = width
      }
   }

   /// The texts of a cell with a check box.
   public static let TICKED = "yes"
   public static let CLEARED = "no"

   public struct Cell: Equatable
   {
      public let text: String
      public let style: TextStyle

      /// Whether it can be changed, in a column whose cells can.
      public var is_enabled = true

      /// The color behind its text, or nil.
      public var shade: Color8?

      /// What the pointer shows over it; nil: its text.
      public var tip: String?

      /// How it is changed, where that differs from the rest of its column.
      public var input: Input?

      /// A color shown before the text, or nil.
      public let swatch: Color8?

      /// A picture before the text of a cell that isn't changed, or nil.
      public let image: PixelImage?

      public init(_ text: String, _ style: TextStyle = .normal, swatch: Color8? = nil, image: PixelImage? = nil)
      {
         self.text = text
         self.style = style
         self.swatch = swatch
         self.image = image
      }

      /// A cell whose change, names or color differ from its column's.
      public init(_ text: String, _ style: TextStyle = .normal, enabled: Bool, options: [String]? = nil,
                  shade: Color8? = nil, tip: String? = nil)
      {
         self.init(text, style)
         is_enabled = enabled
         input = options.map(Input.choice)
         self.shade = shade
         self.tip = tip
      }

      /// A cell that is changed in its own way.
      public init(_ text: String, _ style: TextStyle = .normal, input: Input, tip: String? = nil)
      {
         self.init(text, style)
         self.input = input
         self.tip = tip
      }

      /// A cell of a column of check boxes.
      public init(ticked: Bool, enabled: Bool = true, tip: String? = nil)
      {
         self.init(ticked ? DataTable.TICKED : DataTable.CLEARED)
         is_enabled = enabled
         self.tip = tip
      }
   }

   public let columns: [Column]

   /// The rows, each with a cell per column.
   public let rows: [[Cell]]

   /// The picked row, or nil.
   public let selected: Int?
   public let select: (Int) -> Void

   /// Called with a row on a double click or Enter.
   public let activate: (Int) -> Void

   /// Called with a row, a column and the cell's new text.
   public let commit: (Int, Int, String) -> Void

   /// The picked rows of a table in which several can be picked; `pick` is called with all of them.
   public var picked: Set<Int> = []
   public var pick: ((Set<Int>) -> Void)?

   /// What can be done with its rows, in the Mac view.
   public var actions: [ListAction] = []

   /// Called with the row and the column of a clicked cell, in a table whose cells are worked on with the mouse.
   public var click: ((Int, Int, PixelPicture.MouseButton) -> Void)?

   /// Called with a row the user drags and the place it gets; nil: rows stay where they are.
   public var reorder: ((Int, Int) -> Void)?

   /// Called with the column whose title is clicked, in a table that can be sorted.
   public var click_title: ((Int) -> Void)?

   /// The height of a row in points, or nil for a line of text.
   public var row_height: Double?

   public init(_ columns: [Column], _ rows: [[Cell]], selected: Int? = nil, select: @escaping (Int) -> Void = { _ in },
               activate: @escaping (Int) -> Void = { _ in }, commit: @escaping (Int, Int,
                                                                                String) -> Void = { _, _, _ in })
   {
      self.columns = columns
      self.rows = rows
      self.selected = selected
      self.select = select
      self.activate = activate
      self.commit = commit
   }
}

/// A picture shown in whole pixels that can be worked on with the mouse. All places count the image's own pixels.
public struct PixelPicture
{
   public enum MouseButton
   {
      case left, right
   }

   /// What the user does on it.
   public enum Event
   {
      case press(MouseButton, x: Int, y: Int)

      /// The mouse moved with the button held; the place may lie outside the image.
      case drag(x: Int, y: Int)
      case release

      /// The mouse moved without a button.
      case hover(x: Int, y: Int)
      case leave
      case key(Character)
   }

   public let image: PixelImage

   /// Points per pixel of the image.
   public let zoom: Int

   /// Pixels between light lines, and between the strong ones; 0: none.
   public var line_step = 0
   public var strong_line_step = 0

   /// Areas with a frame, and areas about to be cleared.
   public var frames: [CellArea] = []
   public var shaded: [CellArea] = []

   /// Whether a checkerboard shows through its transparent pixels.
   public var is_checkered = false

   /// A text over it.
   public var hint = ""

   /// Whether the pointer is a cross, for picking a single pixel.
   public var picks_pixel = false
   public var on_event: (Event) -> Void = { _ in }

   /// What a drag out of the picture carries: a text for the control it is dropped on, and its picture. Nil: nothing.
   public var carry: (() -> (text: String, image: PixelImage)?)?

   /// Takes what is dropped on a place; says whether it could.
   public var drop: ((String, _ x: Int, _ y: Int) -> Bool)?

   public init(_ image: PixelImage, zoom: Int = 1)
   {
      self.image = image
      self.zoom = zoom
   }
}

/// Pictures of the same kind in rows, of which one is picked.
public struct Gallery
{
   public struct Item: Equatable
   {
      public let id: String

      /// Nil: it can't be drawn now.
      public let image: PixelImage?

      /// What the pointer shows over it; nil: its id.
      public var tip: String?

      public static func == (a: Item, b: Item) -> Bool
      {
         return a.id == b.id && a.tip == b.tip && a.image?.rgba == b.image?.rgba
      }
   }

   public let items: [Item]
   public let selected: String?
   public let select: (String) -> Void

   /// Takes what is dropped on it; says whether it could.
   public let drop: ((String) -> Bool)?

   /// The side of a picture in points, or nil for the usual one.
   public var side: Int?

   /// Whether each picture has its id below it.
   public var has_names = false

   public init(items: [Item], selected: String?, select: @escaping (String) -> Void, drop: ((String) -> Bool)? = nil)
   {
      self.items = items
      self.selected = selected
      self.select = select
      self.drop = drop
   }
}
