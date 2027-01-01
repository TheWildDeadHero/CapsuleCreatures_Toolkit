using Agate.App.Native;

namespace Agate.App.Controls;

/// <summary>The tips that come up while the mouse rests on a control.</summary>
internal sealed unsafe class Tips : SystemControl
{
   /// <summary>Width from which a tip goes on in the next line.</summary>
   private const int WIDEST = 320;

   /// <summary>How long a tip stays, in milliseconds: the longest every system takes.</summary>
   private const int TIME_SHOWN = 30000;

   private readonly Window owner;
   private readonly Dictionary<nint, string> known = [];

   /// <summary>Creates the tips of a window.</summary>
   public Tips(Window owner) : base(
      owner, "tooltips_class32", "", WindowStyle.POPUP | TipCode.STYLE_ALWAYS | TipCode.STYLE_NO_PREFIX,
      WindowStyle.EX_TOPMOST)
   {
      this.owner = owner;

      // A tip lies over the window, not inside it, so it does not go with it by itself.
      owner.ending += destroy;
      send(TipCode.SET_WIDTH, 0, WIDEST);
      send(TipCode.SET_LONGEST, TipCode.TIME_SHOWN, TIME_SHOWN);
   }

   /// <summary>Gives a control a tip.</summary>
   public void add(Element element, string tip) => set(element.handle, tip);

   /// <summary>Gives a control a tip, another one, or none (null).</summary>
   public void set(nint control, string? tip)
   {
      string? old = known.GetValueOrDefault(control);

      if (old == tip)
      {
         return;
      }

      fixed (char* start = tip ?? "")
      {
         ToolInfo info = new()
         {
            size = (uint)sizeof(ToolInfo),
            flags = TipCode.ID_IS_WINDOW | TipCode.WATCHES_MOUSE,
            window = owner.handle,
            id = control,
            text = start,
         };
         send(tip is null ? TipCode.REMOVE : old is null ? TipCode.ADD : TipCode.CHANGE_TEXT, 0, (nint)(&info));
      }

      if (tip is null)
      {
         known.Remove(control);
      }
      else
      {
         known[control] = tip;
      }

      // The old tip may be on the screen.
      if (old is not null)
      {
         send(TipCode.POP);
      }
   }
}
