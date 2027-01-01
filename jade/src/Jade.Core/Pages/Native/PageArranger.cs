using Jade.Core.Panels;

namespace Jade.Core.Pages.Native;

/// <summary>
/// Takes what a panel shows apart for an application that looks like the system's others: its tools, the panes at its
/// sides and what is between them. A panel describes itself once, in the Python editor's layout, and doesn't know
/// which view shows it.
/// </summary>
public static class PageArranger
{
   /// <summary>The width shared by panes that only have weights, and the limits of what a pane gets of it.</summary>
   private const double SHARED_WIDTH = 1100;
   private const double NARROWEST_PANE = 240;
   private const double WIDEST_PANE = 440;

   private const double BOTTOM_HEIGHT = 160;

   /// <summary>From this number of letters on, a text at the top of a page is help that is shown on demand.</summary>
   private const int HELP_LETTERS = 100;

   /// <summary>Most letters of a text that is a pane's title.</summary>
   private const int TITLE_LETTERS = 44;

   /// <summary>How many splits inside each other are taken apart.</summary>
   private const int MOST_LEVELS = 2;

   private const string PROBLEMS = "problems";

   /// <summary>Titles of panes that don't name themselves, or need a shorter name than they give: by the panel, and
   /// the pane's place among those of its side.</summary>
   private static readonly Dictionary<string, string> titles = new()
   {
      ["movement_modes/Start/0"] = "Movement modes",
      ["encounters/Start/1"] = "Tables",
      ["interactions/End/0"] = "Rule",
      ["regions/Start/0"] = "Regions",
      ["locations/Start/0"] = "World and banners",
      ["objects/End/0"] = "Object",
      ["overrides/Start/0"] = "Sets",
      ["behaviors/Start/0"] = "Behaviors",
      ["animation/End/0"] = "Playback",
      ["anim_script/Start/0"] = "Scripts",
      ["anim_script/End/0"] = "State",
      ["anim_affine/Start/0"] = "File",
      ["anim_scanline/Start/0"] = "Settings",
      ["anim_scanline/End/0"] = "Values",
      ["menu_styles/Start/1"] = "Menu",
      ["ai/Start/0"] = "Profiles",
      ["vm_ext/Start/0"] = "Manifests",
      ["vm_ext/End/0"] = "Details",
      ["doors/End/0"] = "Preview",
      ["credits/Start/0"] = "Pages",
      ["text_boxes/Start/0"] = "Styles",
      ["screen_graphics/Start/0"] = "Graphics",
      ["screen_graphics/Start/1"] = "Settings",
      ["screen_plans/Start/0"] = "Plan",
      ["screen_plans/Start/1"] = "Item",
      ["scripts/Start/0"] = "Outline",
      ["scripts/End/0"] = "Script settings",
      ["bench/Start/0"] = "Scenarios",
      ["bench/Start/1"] = "Scenario",
      ["codepage/End/0"] = "Missing characters",
      ["pipelines/Start/0"] = "Steps",
   };

   /// <summary>A panel's view as the system's own view shows it.</summary>
   /// <param name="view">What the panel shows.</param>
   /// <param name="panel_id">The panel.</param>
   /// <param name="title">Its name for the user. The pane that chooses what the page shows has it where it has none of
   /// its own.</param>
   public static PageLayout arrange(Node view, string panel_id, string title)
   {
      Node main = ListActions.attach(view);
      List<Label> foot = [];
      List<Node> tools = [];
      List<PagePane> panes = [];
      List<string> help = [];

      for (int level = 0; level <= MOST_LEVELS; level++)
      {
         main = open(main, tools, foot, help);

         if (level == MOST_LEVELS || main is not Split { is_horizontal: true } split ||
             take_panes(split, panes) is not Node middle)
         {
            break;
         }

         main = middle;
      }

      if (take_problems(main, panes) is Node rest)
      {
         main = rest;
      }

      return new PageLayout(string.Join("\n\n", help), tools, named(panes, panel_id, title),
                            main with { width = null, weight = 1 }, foot);
   }

   /// <summary>Gives the lists of a view that is shown as it is, such as a dialog's, their actions.</summary>
   public static Node attach_actions(Node view) => ListActions.attach(view);

   // -- tools, help and remarks -----------------------------------------------------------------------------------

   /// <summary>Takes the help, the tools and the remarks around what a page is about.</summary>
   private static Node open(Node node, List<Node> tools, List<Label> foot, List<string> help)
   {
      if (node is Scroll { content: Column form } scroll)
      {
         List<Node> lines = form.children.ToList();
         return take_help(lines, help) ? scroll with { content = form with { items = lines } } : node;
      }

      if (node is not Column column)
      {
         return node;
      }

      List<Node> items = column.children.ToList();

      take_help(items, help);

      if (!items.Any(is_work))
      {
         return items.Count == column.children.Count() ? node : column with { items = items };
      }

      while (is_tools(items[0]))
      {
         tools.Add(items[0]);
         items.RemoveAt(0);
      }

      List<Label> remarks = [];

      while (remark_of(items[^1]) is IReadOnlyList<Label> last)
      {
         remarks.InsertRange(0, last);
         items.RemoveAt(items.Count - 1);
      }

      foot.InsertRange(0, remarks);

      // A page that is one thing only is that thing.
      return items.Count == 1 ? items[0] : column with { items = items };
   }

   /// <summary>Takes a long text at the top.</summary>
   private static bool take_help(List<Node> items, List<string> help)
   {
      if (items.Count < 2 || items[0] is not Label { key: null, style: TextStyle.Normal or TextStyle.Muted } first ||
          first.text.Length < HELP_LETTERS)
      {
         return false;
      }

      help.Add(first.text);
      items.RemoveAt(0);
      return true;
   }

   /// <summary>Whether a node is what a page is about: it takes the room that is left.</summary>
   private static bool is_work(Node node)
   {
      return node switch
      {
         Split or Canvas or MapEditor => true,
         Table or EntryList or CodeField or Scroll or Tabs => node.weight > 0,
         _ => false,
      };
   }

   /// <summary>Whether a node is a row of controls that can stand over the page.</summary>
   private static bool is_tools(Node node)
   {
      return node is Row && node.children.Any() && node.children.All(
         part => part is Label { text.Length: < HELP_LETTERS } or Button or Toggle or MenuButton or TextField or
                         NumberField or Choice or Check);
   }

   /// <summary>The texts of a node that only tells something, or null.</summary>
   private static IReadOnlyList<Label>? remark_of(Node node)
   {
      return node switch
      {
         Label label => [label],
         Column when node.children.Any() && node.children.All(child => child is Label) =>
            node.children.Cast<Label>().ToList(),
         _ => null,
      };
   }

   // -- panes -----------------------------------------------------------------------------------------------------

   /// <summary>Takes the panes at the sides of the largest one.</summary>
   /// <returns>What is left in the middle; null where all are equally large.</returns>
   private static Node? take_panes(Split split, List<PagePane> panes)
   {
      List<Node> parts = split.panes.ToList();
      double largest = parts.Max(part => part.weight);
      int first = parts.FindIndex(part => part.weight == largest);
      int last = parts.FindLastIndex(part => part.weight == largest);

      if (largest <= 0 || last - first + 1 == parts.Count)
      {
         return null;
      }

      double total = parts.Sum(part => part.weight);
      PagePane pane(Node part, PaneDock dock) => make_pane(part, dock, part.width ?? Math.Clamp(
                                                              part.weight / total * SHARED_WIDTH, NARROWEST_PANE,
                                                              WIDEST_PANE));

      // A split inside another one is nearer to the middle.
      int inner = panes.FindIndex(known => known.dock == PaneDock.End);
      panes.InsertRange(inner < 0 ? panes.Count : inner, parts[..first].Select(part => pane(part, PaneDock.Start)));
      inner = panes.FindIndex(known => known.dock == PaneDock.End);
      panes.InsertRange(inner < 0 ? panes.Count : inner, parts[(last + 1)..].Select(part => pane(part,
                                                                                            PaneDock.End)));
      return first == last ? parts[first] : split with { panes = parts[first..(last + 1)] };
   }

   /// <summary>A pane, with the title it gives itself.</summary>
   private static PagePane make_pane(Node part, PaneDock dock, double size)
   {
      (string title, Node content) = part switch
      {
         Group group => (group.title, group.content),
         Column when part.children.FirstOrDefault() is Label first && is_title(first) =>
            (first.text, ((Column)part) with { items = part.children.Skip(1).ToList() }),
         _ => ("", part),
      };
      return new PagePane("", title, dock, size, content with { width = null, height = null, weight = 1 });
   }

   private static bool is_title(Label label)
   {
      return label is { key: null, style: TextStyle.Normal or TextStyle.Heading, text.Length: > 0 and <= TITLE_LETTERS }
             && !label.text.EndsWith('.');
   }

   /// <summary>Takes the list of what was found in a text out of the page.</summary>
   private static Node? take_problems(Node main, List<PagePane> panes)
   {
      if (main is not Split { is_horizontal: false, panes: [Node text, Table { key: PROBLEMS } found] })
      {
         return null;
      }

      panes.Add(new PagePane("", "Problems", PaneDock.Bottom, BOTTOM_HEIGHT, found with { height = null }));
      return text;
   }

   /// <summary>Gives the panes their names and the titles they lack.</summary>
   private static List<PagePane> named(List<PagePane> panes, string panel_id, string title)
   {
      Dictionary<PaneDock, int> places = [];
      return panes.Select(pane =>
      {
         int place = places.GetValueOrDefault(pane.dock);
         places[pane.dock] = place + 1;
         string id = $"{panel_id}/{pane.dock}/{place}";
         string own = without_remark(pane.title);
         return pane with
         {
            id = id, title = titles.GetValueOrDefault(id) ?? (own.Length > 0 ? own : title),
         };
      }).ToList();
   }

   /// <summary>A title without what only explains it, in brackets.</summary>
   private static string without_remark(string title)
   {
      int at = title.IndexOf(" (", StringComparison.Ordinal);
      return at > 0 ? title[..at] : title;
   }
}
