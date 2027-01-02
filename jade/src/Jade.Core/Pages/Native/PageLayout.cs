using Jade.Core.Panels;

namespace Jade.Core.Pages.Native;

/// <summary>Where a pane stands.</summary>
public enum PaneDock
{
   /// <summary>Before the page: what chooses what the page shows.</summary>
   Start,

   /// <summary>After it: what tells about and changes what is chosen.</summary>
   End,

   /// <summary>Below it: what was found in it.</summary>
   Bottom,
}

/// <summary>A part at the side of a page.</summary>
/// <param name="id">Its name, the same whatever it shows.</param>
/// <param name="title">What the user reads.</param>
/// <param name="dock">Where it stands.</param>
/// <param name="size">The width it starts with (at the bottom: the height), in layout units.</param>
/// <param name="content">What it shows.</param>
public sealed record PagePane(string id, string title, PaneDock dock, double size, Node content);

/// <summary>A page as the system's own view shows it.</summary>
/// <param name="help">What explains the page; empty: nothing.</param>
/// <param name="tools">The rows of tools over it.</param>
/// <param name="panes">The panes around it, in their order.</param>
/// <param name="main">The page itself.</param>
/// <param name="foot">Remarks below it, such as whether it compiles.</param>
public sealed record PageLayout(string help, IReadOnlyList<Node> tools, IReadOnlyList<PagePane> panes, Node main,
                                IReadOnlyList<Label> foot);
