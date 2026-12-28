namespace Jade.Core.Worlds;

/// <summary>
/// Metatiles painted together: rows of "tileset/metatile" names, all rows the same length. A null entry leaves its
/// cell alone.
/// </summary>
public sealed class Stamp
{
   private readonly string?[][] rows;

   /// <summary>A stamp of several metatiles.</summary>
   public Stamp(IEnumerable<IEnumerable<string?>> rows)
   {
      this.rows = rows.Select(row => row.ToArray()).ToArray();

      if (this.rows.Length == 0 || this.rows[0].Length == 0 || this.rows.Any(r => r.Length != this.rows[0].Length))
      {
         throw new ArgumentException("a stamp needs rows of the same length");
      }
   }

   /// <summary>A stamp of one metatile.</summary>
   public Stamp(string name) : this([[name]])
   {
   }

   /// <summary>Columns.</summary>
   public int w => rows[0].Length;

   /// <summary>Rows.</summary>
   public int h => rows.Length;

   /// <summary>Whether it is one cell large.</summary>
   public bool is_single => w == 1 && h == 1;

   /// <summary>The names in it, row by row.</summary>
   public IEnumerable<string> names => rows.SelectMany(row => row).OfType<string>();

   /// <summary>One entry.</summary>
   public string? this[int column, int row] => rows[row][column];

   /// <summary>The entry that lands on a cell when the stamp repeats from an anchor, so repeats line up.</summary>
   public string? at(Cell anchor, Cell cell) => rows[wrap(cell.y - anchor.y, h)][wrap(cell.x - anchor.x, w)];

   /// <summary>The cells one stamp covers with its top-left entry on a cell (empty entries left out).</summary>
   public IEnumerable<Cell> cells_at(Cell corner)
   {
      return new CellArea(corner.x, corner.y, w, h).cells().Where(c => at(corner, c) is not null);
   }

   /// <summary>A position wrapped into 0 to size - 1, also when it is negative.</summary>
   public static int wrap(int position, int size) => (position % size + size) % size;
}
