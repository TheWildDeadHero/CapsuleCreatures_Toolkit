using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Editing;

/// <summary>How a tool collects cells.</summary>
public enum StrokeShape
{
   /// <summary>A drag gives a line of cells.</summary>
   Line,

   /// <summary>A drag gives a rectangle.</summary>
   Rectangle,

   /// <summary>A click gives one cell.</summary>
   Click,
}

/// <summary>What an overlay draws on a cell.</summary>
/// <param name="color">A see-through color over the cell, or null.</param>
/// <param name="text">A short text in its corner, or null.</param>
public readonly record struct CellMark((byte r, byte g, byte b, byte a)? color, string? text);

/// <summary>A tool a part of the world adds to the map editor: placing events, objects and the like.</summary>
public abstract class AddedTool
{
   /// <summary>The button's text.</summary>
   public abstract string label { get; }

   /// <summary>What it does.</summary>
   public abstract string tip { get; }

   /// <summary>How it collects cells.</summary>
   public abstract StrokeShape shape { get; }

   /// <summary>Uses it on cells of the open map.</summary>
   public abstract void apply(MapSession session, IReadOnlyList<Cell> cells);

   /// <summary>Its settings, shown above the map while it is chosen; null without any.</summary>
   /// <param name="session">The map editor's state.</param>
   /// <param name="refresh">Shows the settings again after one changed.</param>
   public virtual Node? options(MapSession session, Action refresh) => null;
}

/// <summary>Something a part of the world draws over the map's cells.</summary>
/// <param name="title">Its name in the Overlay list.</param>
/// <param name="prepare">Gets what it needs of the open map and returns what draws a painted cell.</param>
public sealed record AddedOverlay(string title, Func<MapSession, Func<Cell, long, CellMark?>> prepare);

/// <summary>What the parts of the world add to the map editor.</summary>
public sealed class MapAdditions
{
   /// <summary>Tools, after the editor's own.</summary>
   public List<AddedTool> tools { get; } = [];

   /// <summary>Overlays, after the attributes.</summary>
   public List<AddedOverlay> overlays { get; } = [];

   /// <summary>Texts about the cell under the mouse; null says nothing.</summary>
   public List<Func<MapSession, Cell, string?>> hover_texts { get; } = [];

   /// <summary>Checks of a map, shown below it.</summary>
   public List<Func<World, string, IEnumerable<MapNotice>>> checks { get; } = [];
}
