using Jade.Core.Drawing;
using Jade.Core.Worlds;

namespace Jade.Core.Editing;

/// <summary>A tileset's metatiles in the palette.</summary>
/// <param name="tileset">The tileset.</param>
/// <param name="names">Its metatiles as "tileset/metatile", in order.</param>
public sealed record PaletteSection(string tileset, IReadOnlyList<string> names);

/// <summary>A place in the palette.</summary>
/// <param name="section">Section index.</param>
/// <param name="column">Column inside it.</param>
/// <param name="row">Row inside it.</param>
public readonly record struct PalettePosition(int section, int column, int row);

/// <summary>
/// Where the palette's pictures go at a width: a grid one pixel apart, each tileset starting a new row.
/// </summary>
public sealed class PaletteLayout
{
   /// <summary>Screen pixels per picture.</summary>
   public const int PICTURE = MetatileAtlas.METATILE + MetatileAtlas.METATILE;

   /// <summary>Pixels between pictures.</summary>
   private const int GAP = 1;

   /// <summary>Pixels between tilesets.</summary>
   private const int SECTION_GAP = 6;

   private const int STEP = PICTURE + GAP;

   private readonly IReadOnlyList<PaletteSection> sections;
   private readonly List<int> tops = [];

   /// <summary>Lays the palette out.</summary>
   public PaletteLayout(IReadOnlyList<PaletteSection> sections, double width)
   {
      this.sections = sections;
      columns = Math.Max(1, ((int)width - GAP) / STEP);
      int y = GAP;

      foreach (PaletteSection section in sections)
      {
         tops.Add(y);
         y += section.names.Count == 0 ? 0 : (section.names.Count + columns - 1) / columns * STEP + SECTION_GAP;
      }

      height = Math.Max(STEP + GAP, y);
   }

   /// <summary>Pictures per row.</summary>
   public int columns { get; }

   /// <summary>Pixels the whole palette is high.</summary>
   public int height { get; }

   /// <summary>Every picture with its top-left pixel.</summary>
   public IEnumerable<(string name, int x, int y)> pictures()
   {
      for (int s = 0; s < sections.Count; s++)
      {
         for (int i = 0; i < sections[s].names.Count; i++)
         {
            yield return (sections[s].names[i], GAP + i % columns * STEP, tops[s] + i / columns * STEP);
         }
      }
   }

   /// <summary>The place under a pixel, or null between and beside pictures.</summary>
   public PalettePosition? position_at(double x, double y)
   {
      int section = tops.FindLastIndex(top => y >= top);
      int column = (int)Math.Floor((x - GAP) / STEP);

      if (section < 0 || column < 0 || column >= columns)
      {
         return null;
      }

      PalettePosition found = new(section, column, (int)((y - tops[section]) / STEP));
      return name_at(found) is null ? null : found;
   }

   /// <summary>The metatile at a place, or null past the tileset's end.</summary>
   public string? name_at(PalettePosition position)
   {
      int index = position.row * columns + position.column;
      IReadOnlyList<string> names = sections[position.section].names;
      return index < names.Count ? names[index] : null;
   }

   /// <summary>The metatiles between two places of one tileset as a stamp, or null across tilesets.</summary>
   public Stamp? stamp_between(PalettePosition a, PalettePosition b)
   {
      if (a.section != b.section)
      {
         return null;
      }

      CellArea area = CellArea.between(new Cell(a.column, a.row), new Cell(b.column, b.row));
      return new Stamp(Enumerable.Range(area.y, area.h).Select(
         row => Enumerable.Range(area.x, area.w).Select(
            column => name_at(new PalettePosition(a.section, column, row)))));
   }
}
