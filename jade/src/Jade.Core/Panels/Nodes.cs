using Jade.Core.Compilers;

namespace Jade.Core.Panels;

/// <summary>
/// One control of a panel, described without a window. A panel's <see cref="Panel.view"/> returns a tree of nodes; the
/// application shows each with the system's own control and, after a change, updates the controls whose node changed.
/// Callbacks run on the user interface's thread.
/// </summary>
public abstract record Node
{
   /// <summary>
   /// Tells a node from its siblings when their number or order changes. A control keeps its state (text being typed,
   /// scrolling) as long as its place or key and its type stay the same.
   /// </summary>
   public string? key { get; init; }

   /// <summary>What the pointer shows over the control.</summary>
   public string? tip { get; init; }

   /// <summary>Whether the control takes input.</summary>
   public bool enabled { get; init; } = true;

   /// <summary>The share of the free space it takes in a row, column or split; 0: only what it needs.</summary>
   public double weight { get; init; }

   /// <summary>Its width in layout units, or null for what it needs.</summary>
   public double? width { get; init; }

   /// <summary>Its height in layout units, or null for what it needs.</summary>
   public double? height { get; init; }

   /// <summary>The nodes inside this one.</summary>
   public virtual IEnumerable<Node> children => [];
}

// -- layout ------------------------------------------------------------------------------------------------------

/// <summary>Nodes below each other. Null entries are left out, so a condition can stand in the list.</summary>
/// <param name="items">The nodes.</param>
public sealed record Column(params IReadOnlyList<Node?> items) : Node
{
   /// <inheritdoc/>
   public override IEnumerable<Node> children => items.OfType<Node>();
}

/// <summary>Nodes beside each other. Null entries are left out.</summary>
/// <param name="items">The nodes.</param>
public sealed record Row(params IReadOnlyList<Node?> items) : Node
{
   /// <summary>Whether nodes that don't fit go on in the next line (else the row scrolls sideways).</summary>
   public bool wraps { get; init; }

   /// <inheritdoc/>
   public override IEnumerable<Node> children => items.OfType<Node>();
}

/// <summary>Panes with boundaries the user drags. A pane's width (or height) is where it starts.</summary>
/// <param name="is_horizontal">Whether the panes are beside each other.</param>
/// <param name="panes">The panes; one of them should have a weight.</param>
public sealed record Split(bool is_horizontal, params IReadOnlyList<Node> panes) : Node
{
   /// <inheritdoc/>
   public override IEnumerable<Node> children => panes;
}

/// <summary>A node that scrolls when it is larger than its place.</summary>
/// <param name="content">The node.</param>
public sealed record Scroll(Node content) : Node
{
   /// <inheritdoc/>
   public override IEnumerable<Node> children => [content];
}

/// <summary>A titled box around nodes that belong together.</summary>
/// <param name="title">Its title.</param>
/// <param name="content">What is inside.</param>
public sealed record Group(string title, Node content) : Node
{
   /// <summary>Whether the user can fold it.</summary>
   public bool folds { get; init; }

   /// <summary>Whether a folding box starts open.</summary>
   public bool starts_open { get; init; } = true;

   /// <inheritdoc/>
   public override IEnumerable<Node> children => [content];
}

/// <summary>One page of <see cref="Tabs"/>.</summary>
/// <param name="id">Its name in the program.</param>
/// <param name="title">Its name on the tab.</param>
public sealed record Tab(string id, string title);

/// <summary>Tabs, of which the chosen one's content is shown.</summary>
/// <param name="tabs">The tabs.</param>
/// <param name="selected">The chosen tab's id.</param>
/// <param name="select">Called with the id of the tab the user picks.</param>
/// <param name="content">The chosen tab's content. Give it the tab's id as its key.</param>
public sealed record Tabs(IReadOnlyList<Tab> tabs, string selected, Action<string> select, Node content) : Node
{
   /// <inheritdoc/>
   public override IEnumerable<Node> children => [content];
}

// -- texts and buttons -------------------------------------------------------------------------------------------

/// <summary>How a text looks.</summary>
public enum TextStyle
{
   /// <summary>Plain text.</summary>
   Normal,

   /// <summary>A heading.</summary>
   Heading,

   /// <summary>A remark.</summary>
   Muted,

   /// <summary>A problem that stops a build.</summary>
   Error,

   /// <summary>A caution.</summary>
   Warning,

   /// <summary>Text in columns: characters of one width.</summary>
   Mono,
}

/// <summary>A text, wrapped where it is too long.</summary>
/// <param name="text">The text.</param>
/// <param name="style">How it looks.</param>
public sealed record Label(string text, TextStyle style = TextStyle.Normal) : Node
{
   /// <summary>Whether the user can select and copy it.</summary>
   public bool selectable { get; init; }
}

/// <summary>A button.</summary>
/// <param name="label">Its text.</param>
/// <param name="click">What a click does.</param>
public sealed record Button(string label, Action click) : Node
{
   /// <summary>Whether it is the suggested one.</summary>
   public bool primary { get; init; }
}

/// <summary>A button that stays pressed, such as a tool.</summary>
/// <param name="label">Its text.</param>
/// <param name="pressed">Whether it is pressed.</param>
/// <param name="set">Called with the new state.</param>
public sealed record Toggle(string label, bool pressed, Action<bool> set) : Node;

/// <summary>An entry of a menu; without an action (and without entries of its own) it is a separating line.</summary>
/// <param name="label">Its text.</param>
/// <param name="click">What it does, or null.</param>
public sealed record MenuEntry(string label = "", Action? click = null)
{
   /// <summary>Whether it can be chosen.</summary>
   public bool enabled { get; init; } = true;

   /// <summary>Whether it has a check mark; null: it is no such entry.</summary>
   public bool? ticked { get; init; }

   /// <summary>Its keys in a menu bar, such as "Ctrl+Shift+S" or "F5"; null: none.</summary>
   public string? shortcut { get; init; }

   /// <summary>What the pointer shows over it.</summary>
   public string? tip { get; init; }

   /// <summary>The menu it opens.</summary>
   public IReadOnlyList<MenuEntry> entries { get; init; } = [];
}

/// <summary>A menu of the window's menu bar.</summary>
/// <param name="title">Its name.</param>
/// <param name="entries">What it offers.</param>
public sealed record Menu(string title, IReadOnlyList<MenuEntry> entries);

/// <summary>A button that opens a menu.</summary>
/// <param name="label">Its text.</param>
/// <param name="entries">The menu.</param>
public sealed record MenuButton(string label, IReadOnlyList<MenuEntry> entries) : Node;

// -- fields ------------------------------------------------------------------------------------------------------

/// <summary>A field for text. The change is taken when the user leaves the field or presses Enter.</summary>
/// <param name="label">Its label, or null.</param>
/// <param name="value">The text shown.</param>
/// <param name="commit">Called with the new text; the field shows the node's value again after the panel's
/// update.</param>
public sealed record TextField(string? label, string value, Action<string> commit) : Node
{
   /// <summary>Shown while the field is empty.</summary>
   public string? placeholder { get; init; }

   /// <summary>Lines shown; more than one makes Enter start a new line.</summary>
   public int lines { get; init; } = 1;

   /// <summary>Whether every keystroke is taken (a search field).</summary>
   public bool live { get; init; }

   /// <summary>Whether its characters have one width.</summary>
   public bool mono { get; init; }

   /// <summary>Whether it can be read but not changed.</summary>
   public bool read_only { get; init; }

   /// <summary>What is wrong with the value, or null.</summary>
   public string? problem { get; init; }

   /// <summary>Texts offered while typing.</summary>
   public IReadOnlyList<string> suggestions { get; init; } = [];
}

/// <summary>A field for a number.</summary>
/// <param name="label">Its label, or null.</param>
/// <param name="value">The number, or null for an empty field.</param>
/// <param name="lowest">Smallest number taken.</param>
/// <param name="highest">Largest number taken.</param>
/// <param name="commit">Called with the new number.</param>
public sealed record NumberField(string? label, double? value, double lowest, double highest, Action<double> commit)
   : Node
{
   /// <summary>What an arrow click adds.</summary>
   public double step { get; init; } = 1;

   /// <summary>Digits after the point.</summary>
   public int decimals { get; init; }

   /// <summary>Called when the field is emptied; null: it can't be.</summary>
   public Action? clear { get; init; }

   /// <summary>Shown while the field is empty.</summary>
   public string? placeholder { get; init; }
}

/// <summary>A drop-down list.</summary>
/// <param name="label">Its label, or null.</param>
/// <param name="options">What it offers.</param>
/// <param name="selected">The chosen one's position, or -1.</param>
/// <param name="select">Called with the position the user picks.</param>
public sealed record Choice(string? label, IReadOnlyList<string> options, int selected, Action<int> select) : Node
{
   /// <summary>A list of names of which one is chosen by name.</summary>
   public static Choice of(string? label, IReadOnlyList<string> names, string? chosen, Action<string> select)
   {
      return new Choice(label, names, names.ToList().IndexOf(chosen ?? ""), i => select(names[i]));
   }
}

/// <summary>A check box.</summary>
/// <param name="label">Its text.</param>
/// <param name="value">Whether it is ticked.</param>
/// <param name="set">Called with the new state.</param>
public sealed record Check(string label, bool value, Action<bool> set) : Node;

/// <summary>A bar the user drags to a whole number.</summary>
/// <param name="label">Its label, or null.</param>
/// <param name="value">The number.</param>
/// <param name="lowest">The left end.</param>
/// <param name="highest">The right end.</param>
/// <param name="set">Called while it is dragged.</param>
public sealed record Slider(string? label, int value, int lowest, int highest, Action<int> set) : Node;

/// <summary>A color the user picks.</summary>
/// <param name="label">Its label, or null.</param>
/// <param name="value">The color as "#rrggbb".</param>
/// <param name="commit">Called with the new color, "#rrggbb".</param>
public sealed record ColorField(string? label, string value, Action<string> commit) : Node;

/// <summary>A stretch of source text with one meaning, for coloring.</summary>
/// <param name="start">Its first character.</param>
/// <param name="length">Its length.</param>
/// <param name="kind">What it is.</param>
public readonly record struct TextSpan(int start, int length, SpanKind kind);

/// <summary>Meanings of a stretch of source text.</summary>
public enum SpanKind
{
   /// <summary>A word of the language.</summary>
   Keyword,

   /// <summary>A command or function.</summary>
   Command,

   /// <summary>A quoted text.</summary>
   Text,

   /// <summary>A number.</summary>
   Number,

   /// <summary>A remark.</summary>
   Comment,

   /// <summary>A name the game defines.</summary>
   Name,

   /// <summary>Something wrong; it is underlined.</summary>
   Error,
}

/// <summary>An editor for source text, with line numbers and colors.</summary>
/// <param name="text">The text.</param>
/// <param name="commit">Called with the new text shortly after the user stops typing.</param>
/// <param name="color">Finds what to color.</param>
public sealed record CodeField(string text, Action<string> commit, Func<string, IReadOnlyList<TextSpan>> color) : Node
{
   /// <summary>Whether it can be read but not changed.</summary>
   public bool read_only { get; init; }

   /// <summary>Offers words for a cursor position: the start of the word being typed and the words.</summary>
   public Func<string, int, (int start, IReadOnlyList<string> words)>? complete { get; init; }

   /// <summary>A line to scroll to (from 1). Each new <see cref="goto_request"/> scrolls once.</summary>
   public int goto_line { get; init; }

   /// <summary>Counts the requests to scroll to <see cref="goto_line"/>.</summary>
   public int goto_request { get; init; }

   /// <summary>The column of <see cref="goto_line"/>, from 1.</summary>
   public int goto_column { get; init; } = 1;

   /// <summary>A text to put in at the cursor when <see cref="insert_request"/> changes.</summary>
   public string insert_text { get; init; } = "";

   /// <summary>Counts the texts put in: another number than before puts in the text once.</summary>
   public int insert_request { get; init; }

   /// <summary>What a tooltip says of the text at a place, given the text and the place; null for nothing.</summary>
   public Func<string, int, string?>? help { get; init; }
}

// -- lists -------------------------------------------------------------------------------------------------------

/// <summary>What a button does, where systems have an icon or a key for it.</summary>
public enum ActionRole
{
   /// <summary>Something else: it shows its text.</summary>
   None,

   /// <summary>Adds an entry to a list.</summary>
   Add,

   /// <summary>Adds a copy of an entry.</summary>
   Duplicate,

   /// <summary>Gives an entry another name.</summary>
   Rename,

   /// <summary>Takes an entry away.</summary>
   Remove,

   /// <summary>Moves an entry towards the start.</summary>
   Up,

   /// <summary>Moves an entry towards the end.</summary>
   Down,

   /// <summary>Empties a value.</summary>
   Clear,

   /// <summary>Chooses a file or folder.</summary>
   Browse,

   /// <summary>Starts a playback.</summary>
   Play,

   /// <summary>Ends a playback.</summary>
   Stop,

   /// <summary>Goes to the first frame.</summary>
   First,

   /// <summary>Goes a frame back.</summary>
   Previous,

   /// <summary>Goes a frame on.</summary>
   Next,

   /// <summary>Writes the file.</summary>
   Save,

   /// <summary>Takes a change back.</summary>
   Undo,

   /// <summary>Makes it again.</summary>
   Redo,
}

/// <summary>A button that changes the entries of the list it belongs to.</summary>
/// <param name="role">What it does to them.</param>
/// <param name="button">The button.</param>
public sealed record ListAction(ActionRole role, Button button);

/// <summary>An entry of a list or tree.</summary>
/// <param name="id">Its name in the program, unique in the list.</param>
/// <param name="text">What it shows.</param>
public sealed record ListEntry(string id, string text)
{
   /// <summary>A remark after the text.</summary>
   public string? detail { get; init; }

   /// <summary>How the text looks.</summary>
   public TextStyle style { get; init; }

   /// <summary>A small picture before the text.</summary>
   public PixelImage? picture { get; init; }

   /// <summary>What the pointer shows over it.</summary>
   public string? tip { get; init; }

   /// <summary>Whether it is ticked; null: it has no check box.</summary>
   public bool? ticked { get; init; }

   /// <summary>Whether it can be picked (a heading can't).</summary>
   public bool selectable { get; init; } = true;

   /// <summary>The entries below it, in a tree.</summary>
   public IReadOnlyList<ListEntry> entries { get; init; } = [];
}

/// <summary>A list of entries, or a tree when entries have entries.</summary>
/// <param name="entries">The entries.</param>
/// <param name="selected">The picked entry's id, or null.</param>
/// <param name="select">Called with the id the user picks.</param>
public sealed record EntryList(IReadOnlyList<ListEntry> entries, string? selected, Action<string> select) : Node
{
   /// <summary>The buttons shown with it, in its menu and on keys. Only the system's own view sets them; elsewhere they
   /// stand below it.</summary>
   public IReadOnlyList<ListAction> actions { get; init; } = [];

   /// <summary>Called on a double click or Enter.</summary>
   public Action<string>? activate { get; init; }

   /// <summary>Called when an entry's check box is clicked.</summary>
   public Action<string, bool>? tick { get; init; }

   /// <summary>The menu of an entry (null: of the list itself), or null for none.</summary>
   public Func<string?, IReadOnlyList<MenuEntry>>? menu { get; init; }

   /// <summary>Called when an entry is dropped before another one (null: at the end); null: no dragging.</summary>
   public Action<string, string?>? move { get; init; }

   /// <summary>Called when an entry is dropped onto another one (null: onto the free space); null: not
   /// possible.</summary>
   public Action<string, string?>? drop_into { get; init; }

   /// <summary>Called when something carried from a <see cref="Canvas"/> is dropped here, with its text.</summary>
   public Action<string>? receive { get; init; }

   /// <summary>Whether a tree starts with every branch open.</summary>
   public bool starts_expanded { get; init; } = true;
}

/// <summary>How a table's cell is changed.</summary>
public enum CellKind
{
   /// <summary>It can't be.</summary>
   Fixed,

   /// <summary>By typing.</summary>
   Text,

   /// <summary>By picking one of the column's options.</summary>
   Choice,

   /// <summary>By ticking; its text is "true" or "false".</summary>
   Check,
}

/// <summary>A column of a <see cref="Table"/>.</summary>
/// <param name="title">Its heading.</param>
/// <param name="kind">How its cells are changed.</param>
public sealed record TableColumn(string title, CellKind kind = CellKind.Fixed)
{
   /// <summary>Its width in layout units, or null for what it needs.</summary>
   public double? width { get; init; }

   /// <summary>What a <see cref="CellKind.Choice"/> column offers.</summary>
   public IReadOnlyList<string> options { get; init; } = [];

   /// <summary>What the pointer shows over the heading.</summary>
   public string? tip { get; init; }
}

/// <summary>A cell of a <see cref="Table"/>.</summary>
/// <param name="text">What it shows.</param>
public sealed record TableCell(string text)
{
   /// <summary>How it looks.</summary>
   public TextStyle style { get; init; }

   /// <summary>Its background as "#rrggbb", or null.</summary>
   public string? background { get; init; }

   /// <summary>What the pointer shows over it.</summary>
   public string? tip { get; init; }

   /// <summary>Whether it can be changed, in a column that can.</summary>
   public bool enabled { get; init; } = true;

   /// <summary>A cell with only a text.</summary>
   public static implicit operator TableCell(string text) => new(text);
}

/// <summary>A table.</summary>
/// <param name="columns">Its columns.</param>
/// <param name="rows">Its rows, each with a cell per column.</param>
public sealed record Table(IReadOnlyList<TableColumn> columns, IReadOnlyList<IReadOnlyList<TableCell>> rows) : Node
{
   /// <summary>The buttons shown with it, in its menu and on keys. Only the system's own view sets them; elsewhere they
   /// stand below it.</summary>
   public IReadOnlyList<ListAction> actions { get; init; } = [];

   /// <summary>The picked row, or -1.</summary>
   public int selected_row { get; init; } = -1;

   /// <summary>Called with the row and column the user picks.</summary>
   public Action<int, int>? select { get; init; }

   /// <summary>Called with a row, a column and the cell's new text.</summary>
   public Action<int, int, string>? commit { get; init; }

   /// <summary>Called on a double click.</summary>
   public Action<int, int>? activate { get; init; }

   /// <summary>The menu of a row (-1: of the table itself), or null for none.</summary>
   public Func<int, IReadOnlyList<MenuEntry>>? menu { get; init; }
}

// -- pictures ----------------------------------------------------------------------------------------------------

/// <summary>What a pointer did.</summary>
public enum PointerPhase
{
   /// <summary>A button went down.</summary>
   Press,

   /// <summary>The pointer moved.</summary>
   Move,

   /// <summary>The button came up.</summary>
   Release,

   /// <summary>The pointer left the picture.</summary>
   Leave,
}

/// <summary>A pointer event on a <see cref="Canvas"/>.</summary>
/// <param name="phase">What happened.</param>
/// <param name="x">The picture's pixel under the pointer, from the left (outside the picture during a drag).</param>
/// <param name="y">The same from the top.</param>
/// <param name="is_down">Whether the left button is held.</param>
/// <param name="is_right">Whether it is the right button.</param>
/// <param name="shift">Whether Shift is held.</param>
/// <param name="control">Whether Ctrl is held.</param>
/// <param name="clicks">2 for a double click.</param>
public readonly record struct PointerInput(PointerPhase phase, int x, int y, bool is_down, bool is_right, bool shift,
                                           bool control, int clicks = 1);

/// <summary>A picture the panel draws, pixel by pixel, that can be painted on.</summary>
/// <param name="w">Its width in pixels.</param>
/// <param name="h">Its height in pixels.</param>
/// <param name="revision">Changes whenever the picture has to be drawn again.</param>
/// <param name="paint">Draws it.</param>
public sealed record Canvas(int w, int h, object? revision, Func<PixelImage> paint) : Node
{
   /// <summary>Screen pixels per pixel of the picture (whole steps keep the pixels square).</summary>
   public double zoom { get; init; } = 1;

   /// <summary>Called for the pointer's events, or null.</summary>
   public Action<PointerInput>? pointer { get; init; }

   /// <summary>Called with 1 or -1 when the wheel turns with Ctrl held, or null.</summary>
   public Action<int>? wheel_zoom { get; init; }

   /// <summary>Called with a key's name ("Left", "Delete", "A") while the picture has the focus; true: it was
   /// used.</summary>
   public Func<string, bool>? press_key { get; init; }

   /// <summary>
   /// Asked when a drag with the left button leaves the picture: what is carried, as a text, or null for nothing.
   /// </summary>
   public Func<string?>? drag { get; init; }

   /// <summary>Called with a carried text and the pixel it is dropped on; null: nothing can be dropped here.</summary>
   public Action<string, int, int>? drop { get; init; }

   /// <summary>Whether a checkerboard shows behind clear pixels.</summary>
   public bool checkered { get; init; } = true;
}

// -- parts of a page ----------------------------------------------------------------------------------------------

/// <summary>
/// Another panel inside this one. A change in it updates only its own part of the window, so a page isn't built again
/// for each change on one of its tabs.
/// </summary>
/// <param name="panel">The panel.</param>
public sealed record Embedded(Panel panel) : Node
{
   /// <inheritdoc/>
   public override IEnumerable<Node> children => [panel.view()];
}

/// <summary>The map editor, the one control drawn by the application itself: maps are too large for a
/// picture.</summary>
/// <param name="session">Its state.</param>
public sealed record MapEditor(Editing.MapSession session) : Node;
