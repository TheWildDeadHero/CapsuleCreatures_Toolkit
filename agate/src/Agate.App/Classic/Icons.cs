using Agate.Painting;
using Jade.Core.Editing;
using Jade.Core.Panels;

namespace Agate.App.Classic;

/// <summary>The pictures of actions and tools, and the keys of actions.</summary>
internal static class Icons
{
   /// <summary>The picture of what a button does to a list, or of a command of the window.</summary>
   public static Glyph of(ActionRole role)
   {
      return role switch
      {
         ActionRole.Add => Glyph.Add,
         ActionRole.Duplicate => Glyph.Duplicate,
         ActionRole.Rename => Glyph.Rename,
         ActionRole.Remove => Glyph.Remove,
         ActionRole.Up => Glyph.Up,
         ActionRole.Down => Glyph.Down,
         ActionRole.Save => Glyph.Save,
         ActionRole.Undo => Glyph.Undo,
         ActionRole.Redo => Glyph.Redo,
         _ => throw new ArgumentOutOfRangeException(nameof(role), role, "has no picture"),
      };
   }

   /// <summary>The picture of a tool of the map editor.</summary>
   public static Glyph of(MapTool tool)
   {
      return tool switch
      {
         MapTool.Paint => Glyph.Pencil,
         MapTool.Rectangle => Glyph.Rectangle,
         MapTool.Fill => Glyph.Bucket,
         MapTool.Clear => Glyph.Clear,
         MapTool.Erase => Glyph.Eraser,
         MapTool.Pick => Glyph.Dropper,
         _ => throw new ArgumentOutOfRangeException(nameof(tool), tool, "has no picture"),
      };
   }
}
