using Jade.Core.Compilers.Overworld;
using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>Paints the cells where creatures appear, by the slot whose tables they roll.</summary>
internal sealed class EncounterBrush : AddedTool
{
   private const double HUE_STEP = .381966;
   private const double SATURATION = .75;
   private const double BRIGHTNESS = .95;
   private const byte ALPHA = 120;
   private const double HUE_PARTS = 6;
   private static readonly (byte, byte, byte, byte) missing_color = (230, 40, 40, 150);
   private static readonly string[] actions = ["Paint encounters in slot", "Take encounters off"];

   private int slot;
   private bool takes_off;

   /// <summary>Draws the slots; red ones have no table that steps roll.</summary>
   public static AddedOverlay overlay => new("Encounter tables", session =>
   {
      HashSet<string> steps = Encounters.step_methods(session.world);
      HashSet<long> covered = (session.map_name is string name ? Encounters.tables_of(session.world, name) : [])
         .Where(t => steps.Contains(t.text("method") ?? "")).Select(t => t.integer("slot", -1)).ToHashSet();
      return (_, value) => Encounters.slot_of(value) is int slot
         ? new CellMark(covered.Contains(slot) ? color(slot) : missing_color, $"{slot:X}")
         : null;
   });

   /// <inheritdoc/>
   public override string label => "Encounters";

   /// <inheritdoc/>
   public override string tip => "Paint encounter cells in the chosen slot (each slot rolls its own tables: the " +
                                 "Encounters tab), or take encounters off; drag for a line, shift-drag for a rectangle";

   /// <inheritdoc/>
   public override StrokeShape shape => StrokeShape.Line;

   /// <summary>What a cell's slot starts.</summary>
   public static string? hover_text(MapSession session, Cell at)
   {
      return session.map is JsonObject map && MapCells.get_attribute(map, at) is long value &&
             Encounters.slot_of(value) is int slot
         ? Encounters.describe_slot(session.world, session.map_name!, slot)
         : null;
   }

   /// <inheritdoc/>
   public override void apply(MapSession session, IReadOnlyList<Cell> cells)
   {
      if (session.map is not JsonObject data)
      {
         return;
      }

      List<Cell> painted = cells.Where(cell => MapCells.is_painted(data, cell)).ToList();

      if (painted.Count == 0)
      {
         session.tell("Encounters go on painted cells: paint a metatile there first");
         return;
      }

      session.edit(takes_off ? "No encounters" : $"Encounters (slot {slot})", map =>
      {
         foreach (Cell cell in painted)
         {
            MapCells.set_attribute(map, cell, AttributeField.Encounter, takes_off ? 0 : 1);
            MapCells.set_attribute(map, cell, AttributeField.Slot, takes_off ? 0 : slot);
         }
      });
   }

   /// <inheritdoc/>
   public override Node options(MapSession session, Action refresh)
   {
      return new Row(new Choice(null, actions, takes_off ? 1 : 0, i =>
                     {
                        takes_off = i == 1;
                        refresh();
                     }) { key = "action" },
                     FormParts.number(null, (long)slot, 0, EncounterCompiler.MAX_SLOTS - 1, n =>
                     {
                        slot = n;
                        refresh();
                     }) with
                     {
                        key = "slot", enabled = !takes_off,
                        tip = "Which of the map's encounter tables these cells use (0-15)",
                     });
   }

   /// <summary>A color per slot, far from those of its neighbors.</summary>
   private static (byte, byte, byte, byte) color(int slot)
   {
      double hue = slot * HUE_STEP % 1 * HUE_PARTS;

      byte channel(double shift)
      {
         double k = (shift + hue) % HUE_PARTS;
         return (byte)(BRIGHTNESS * (1 - SATURATION * Math.Clamp(Math.Min(k, 4 - k), 0, 1)) * byte.MaxValue);
      }

      return (channel(5), channel(3), channel(1), ALPHA);
   }
}
