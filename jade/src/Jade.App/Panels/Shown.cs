using Jade.Core.Panels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Jade.App.Panels;

/// <summary>
/// A node on screen: the control that shows it. <see cref="update"/> gives it a newer node of the same type, so a
/// control keeps its focus, its scrolling and what is being typed.
/// </summary>
internal abstract class Shown
{
   private Node? current;

   /// <summary>The control.</summary>
   public abstract FrameworkElement element { get; }

   /// <summary>The node shown.</summary>
   protected Node node => current!;

   /// <summary>True while the control is being filled: its events are not the user's.</summary>
   protected bool filling { get; private set; }

   /// <summary>Makes the control for a node.</summary>
   public static Shown make(Node node)
   {
      Shown made = node switch
      {
         Column or Row => new ShownStack(node),
         Split split => new ShownSplit(split),
         Scroll => new ShownScroll(),
         Group group => new ShownGroup(group),
         Tabs => new ShownTabs(),
         Label => new ShownLabel(),
         Core.Panels.Button => new ShownButton(),
         Toggle => new ShownToggle(),
         MenuButton => new ShownMenuButton(),
         TextField field => field.suggestions.Count > 0 ? new ShownSuggestField() : new ShownTextField(),
         NumberField => new ShownNumberField(),
         Choice => new ShownChoice(),
         Check => new ShownCheck(),
         Core.Panels.Slider => new ShownSlider(),
         ColorField => new ShownColorField(),
         CodeField => new ShownCodeField(),
         EntryList => new ShownEntryList(),
         Table => new ShownTable(),
         Core.Panels.Canvas => new ShownCanvas(),
         Embedded embedded => new ShownPanel(embedded.panel),
         MapEditor => new ShownMapEditor(),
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

   /// <summary>Fills the control from <see cref="node"/>.</summary>
   /// <param name="before">The node shown until now, or null.</param>
   protected abstract void show(Node? before);

   /// <summary>Runs something the user did, unless the control is being filled.</summary>
   protected void user_did(Action action)
   {
      if (!filling)
      {
         action();
      }
   }

   /// <summary>What the control adds to the height its node asks for.</summary>
   protected virtual double extra_height => 0;

   private void show_common(Node? before)
   {
      if (before?.tip != node.tip)
      {
         ToolTipService.SetToolTip(element, node.tip);
      }

      if (element is Control control)
      {
         control.IsEnabled = node.enabled;
      }

      // A pane's size is the user's once it is shown (see ShownSplit).
      if (before is null || before.width != node.width)
      {
         element.Width = node.width ?? double.NaN;
      }

      if (before is null || before.height != node.height)
      {
         element.Height = node.height + extra_height ?? double.NaN;
      }
   }
}
