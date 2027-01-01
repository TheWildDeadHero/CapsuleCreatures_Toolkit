using Jade.Core.Panels;

namespace Agate.App.Controls;

/// <summary>How a panel's texts look with the system's fonts and colors.</summary>
internal static class Looks
{
   /// <summary>The look of a style.</summary>
   public static LabelLook of(TextStyle style)
   {
      return style switch
      {
         TextStyle.Heading => LabelLook.Heading,
         TextStyle.Muted => LabelLook.Muted,
         TextStyle.Error => LabelLook.Error,
         TextStyle.Warning => LabelLook.Warning,
         TextStyle.Mono => LabelLook.Mono,
         _ => LabelLook.Plain,
      };
   }
}
