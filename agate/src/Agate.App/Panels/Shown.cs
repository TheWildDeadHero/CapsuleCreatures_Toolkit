using Agate.App.Controls;
using Agate.Painting;
using Jade.Core.Panels;
using Button = Jade.Core.Panels.Button;
using Label = Jade.Core.Panels.Label;
using Slider = Jade.Core.Panels.Slider;

namespace Agate.App.Panels;

/// <summary>Where nodes are shown.</summary>
/// <param name="parent">The window their controls are made in.</param>
/// <param name="view">The view of the panel they belong to.</param>
/// <param name="scrolls_pictures">Whether the place scrolls a picture, which then gets all the room it wants.</param>
internal sealed record ShownPlace(Element parent, PanelView view, bool scrolls_pictures = false)
{
   /// <summary>The tips of the view's controls.</summary>
   public Tips tips => view.tips;
}

/// <summary>
/// A node on screen: the controls that show it. <see cref="update"/> gives it a newer node of the same type, so a
/// control keeps its focus, its scrolling and what is being typed.
/// </summary>
internal abstract class Shown(ShownPlace place)
{
   /// <summary>Height below which a list, table or picture is no longer of use.</summary>
   protected const int LEAST_VIEW = 90;

   private Node? current;

   /// <summary>The controls, in the order the Tab key goes. What frames others comes last.</summary>
   public abstract IEnumerable<Element> elements { get; }

   /// <summary>The controls that have the node's tip.</summary>
   protected virtual IEnumerable<Element> tipped => elements;

   /// <summary>Its share of the free space.</summary>
   public double weight => node.weight;

   /// <summary>The node shown.</summary>
   protected Node node => current!;

   /// <summary>Where it is shown.</summary>
   protected ShownPlace home => place;

   /// <summary>The nodes shown inside it.</summary>
   protected virtual IEnumerable<Shown> inside => [];

   /// <summary>True while the control is being filled: its events are not the user's.</summary>
   protected bool filling { get; private set; }

   /// <summary>Makes the controls for a node.</summary>
   public static Shown make(Node node, ShownPlace place)
   {
      place.view.freeze();
      Shown made = node switch
      {
         Column or Row => new ShownStack(place, node is Row),
         Split split => new ShownSplit(place, split.is_horizontal),
         Scroll scroll => new ShownScroll(place, scroll.content is Canvas),
         Group { folds: true } group => new ShownFold(place, group.starts_open),
         Group => new ShownGroup(place),
         Jade.Core.Panels.Tabs => new ShownTabs(place),
         Label label => new ShownLabel(place, label),
         Button => new ShownButton(place),
         Toggle => new ShownToggle(place),
         MenuButton => new ShownMenuButton(place),
         TextField { suggestions.Count: > 0 } => new ShownSuggestField(place),
         TextField field => new ShownTextField(place, field),
         NumberField => new ShownNumberField(place),
         Choice => new ShownChoice(place),
         Check => new ShownCheck(place),
         Slider => new ShownSlider(place),
         ColorField => new ShownColorField(place),
         CodeField => new ShownCodeField(place),
         EntryList list => new ShownEntryList(place, list),
         Table => new ShownTable(place),
         Canvas => place.scrolls_pictures ? new ShownCanvas(place) : new ShownWidePicture(place),
         Embedded embedded => new ShownPanel(place, embedded.panel),
         MapEditor => new ShownMapEditor(place),
         _ => throw new NotSupportedException(node.GetType().Name),
      };
      made.update(node);
      return made;
   }

   /// <summary>Whether this control can show another node.</summary>
   public virtual bool can_show(Node other)
   {
      return current is not null && current.GetType() == other.GetType() && current.key == other.key;
   }

   /// <summary>Shows a newer node.</summary>
   public void update(Node newer)
   {
      Node? before = current;
      current = newer;
      filling = true;

      try
      {
         show(before);
         show_common(before);
      }
      finally
      {
         filling = false;
      }
   }

   /// <summary>The width it wants.</summary>
   public int wanted_width => node.width is double w ? Math.Max((int)w, least_width) : natural_width();

   /// <summary>The width it takes even when the node names less: a text in it would be cut.</summary>
   protected virtual int least_width => 0;

   /// <summary>Whether it is a field of one line, which can go on in the next line of a row.</summary>
   public virtual bool is_one_line => false;

   /// <summary>The width below which it goes on in the next line of a row, where it can.</summary>
   public int least_row_width
   {
      get
      {
         const int NARROWEST = 80;
         return Math.Max(NARROWEST, least_width);
      }
   }

   /// <summary>What the control adds to the height its node asks for.</summary>
   protected virtual int extra_height => 0;

   /// <summary>The height it wants at a width.</summary>
   public int wanted_height(int w) => node.height is double h ? (int)h + extra_height : natural_height(w);

   /// <summary>The height below which it is no longer of use, at a width.</summary>
   public int least_height(int w) => node.height is double h ? (int)h + extra_height : natural_least_height(w);

   /// <summary>Puts its controls somewhere in their window.</summary>
   public abstract void arrange(PixelRect at);

   /// <summary>Puts the controls inside its own windows in front of each other in the order of reading.</summary>
   public virtual void stack_inside()
   {
      foreach (Shown inner in inside)
      {
         inner.stack_inside();
      }
   }

   /// <summary>Takes its controls off the screen for good.</summary>
   public virtual void remove()
   {
      foreach (Shown inner in inside)
      {
         inner.remove();
      }

      foreach (Element element in elements)
      {
         home.tips.set(element.handle, null);
         element.destroy();
      }
   }

   /// <summary>The width it takes when the node names none.</summary>
   protected abstract int natural_width();

   /// <summary>The height it takes at a width when the node names none.</summary>
   protected abstract int natural_height(int w);

   /// <summary>The height below which it is no longer of use: all of it, unless it scrolls.</summary>
   protected virtual int natural_least_height(int w) => natural_height(w);

   /// <summary>Fills the controls from <see cref="node"/>.</summary>
   /// <param name="before">The node shown until now, or null.</param>
   protected abstract void show(Node? before);

   /// <summary>Shows what the user's change led to.</summary>
   /// <param name="changed">The node whose value was changed.</param>
   /// <returns>Whether the panel described itself anew, as it does after a refusal too. Where it only took the value,
   /// the control goes on showing what the user gave it.</returns>
   protected bool is_shown_again(Node changed)
   {
      home.view.show_now();
      return !ReferenceEquals(node, changed);
   }

   /// <summary>Runs something the user did, unless the control is being filled.</summary>
   protected void user_did(Action action)
   {
      if (!filling)
      {
         action();
      }
   }

   /// <summary>Whether the node's tip and state are those of its controls (else: of the nodes inside it).</summary>
   protected virtual bool is_control => true;

   private void show_common(Node? before)
   {
      if (!is_control)
      {
         return;
      }

      if (before is null || before.tip != node.tip)
      {
         foreach (Element element in tipped)
         {
            home.tips.set(element.handle, node.tip);
         }
      }

      foreach (Element element in elements)
      {
         element.is_enabled = node.enabled;
      }
   }
}

/// <summary>The nodes inside a layout. A node keeps its control while the node's key (or type and order)
/// stays.</summary>
internal sealed class ShownChildren(ShownPlace place)
{
   /// <summary>The controls, in order.</summary>
   public IReadOnlyList<Shown> shown { get; private set; } = [];

   /// <summary>Shows other nodes.</summary>
   public void update(IEnumerable<Node> nodes)
   {
      List<Shown> unused = shown.ToList();
      List<Shown> next = [];

      foreach (Node node in nodes)
      {
         Shown? kept = unused.Find(control => control.can_show(node));

         if (kept is null)
         {
            next.Add(Shown.make(node, place));
         }
         else
         {
            unused.Remove(kept);
            kept.update(node);
            next.Add(kept);
         }
      }

      if (!next.SequenceEqual(shown))
      {
         place.view.note_new_controls();
      }

      shown = next;

      if (unused.Count > 0)
      {
         place.view.freeze();
      }

      unused.ForEach(control => control.remove());
   }
}
