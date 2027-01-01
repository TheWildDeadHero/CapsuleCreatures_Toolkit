using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <content>What the tab's buttons do.</content>
public sealed partial class RegionsPanel
{
   /// <inheritdoc/>
   protected override bool edit_world(string label, Action<JsonObject> change)
   {
      refused = null;
      edited = world?.file;
      return base.edit_world(label, change);
   }

   // -- levels and maps -------------------------------------------------------------------------------------------

   /// <summary>The level a new one goes into: the chosen one of the kind above, or the one above the chosen.</summary>
   private string? level_above(JsonObject data, string kind)
   {
      string wanted = WorldRegions.kind_above(kind)!;

      if (chosen is not (string at, string name))
      {
         return WorldRegions.levels(data, wanted).FirstOrDefault().level?.text("name");
      }

      if (at == MAP)
      {
         (string? top, string? region, _) = WorldRegions.place_of(data, name);
         return wanted == WorldRegions.WORLD ? top : region;
      }

      while (at != wanted && WorldRegions.kind_above(at) is string above)
      {
         name = WorldRegions.parent_of(data, at, name)?.text("name") ?? "";
         at = above;
      }

      // A world is chosen for a new subregion: its first region.
      return at == wanted
         ? name
         : WorldRegions.find(data, at, name)?.array(WorldRegions.inside_key(at))?.objects()
                       .FirstOrDefault()?.text("name");
   }

   private async Task add_level(string kind)
   {
      if (world is not World open)
      {
         return;
      }

      string? parent = kind == WorldRegions.WORLD ? null : level_above(open.file.data, kind);

      if (kind != WorldRegions.WORLD && parent is null)
      {
         say($"Add {kind}: there is no {WorldRegions.kind_above(kind)} to put it in (add one first)");
      }
      else if (await host.ask_text($"Add {kind}", $"Name of the new {kind}:") is string typed &&
               edit_world($"Add {kind}", data => WorldRegions.add_level(data, kind, typed.Trim(), parent)))
      {
         choose((kind, typed.Trim()));
      }
   }

   private async Task rename_level()
   {
      if (!is_level_chosen)
      {
         explain("Rename", "level");
         return;
      }

      (string kind, string name) = chosen!.Value;

      if (await host.ask_text("Rename", $"New name of {kind} {name}:", name) is string typed &&
          edit_world($"Rename {kind}", data => WorldRegions.rename_level(data, kind, name, typed.Trim())))
      {
         choose((kind, typed.Trim()));
      }
   }

   private void remove_level()
   {
      if (!is_level_chosen)
      {
         explain("Remove", "level");
         return;
      }

      (string kind, string name) = chosen!.Value;
      edit_world($"Remove {kind}", data => WorldRegions.remove_level(data, kind, name));
   }

   private void move_map()
   {
      if (!is_map_chosen)
      {
         explain("Move map", "map");
         return;
      }

      string map = chosen!.Value.name;
      edit_world("Move map", data => WorldRegions.move_map(data, map, target ?? ""));
   }

   private void build_from_groups() => edit_world("Worlds tree from map groups", RegionsFromGroups.build);

   // -- rules -----------------------------------------------------------------------------------------------------

   private void set_rule(bool has_value)
   {
      if (!is_level_chosen || rule is not string key)
      {
         explain(has_value ? "Set rule" : "Clear rule", is_level_chosen ? "rule" : "level");
         return;
      }

      (string kind, string name) = chosen!.Value;
      object? value = has_value ? typed_of(typed_value, rule_value(kind, name, key)) : null;
      typed_value = null;
      edit_world(value is null ? "Clear rule" : "Set rule",
                 data => RegionRules.set_rule(data, kind, name, key, value));
   }

   private object? rule_value(string kind, string name, string key)
   {
      return RegionRules.rule_of(WorldRegions.find(world!.file.data, kind, name)!, key);
   }

   /// <summary>What a field stands for: the text typed, or without one the value it shows ("" when there is none).
   /// </summary>
   private static object? typed_of(string? typed, object? shown)
   {
      return typed is null ? JsonValues.copy(shown) ?? "" : RegionRules.value_of(typed);
   }

   private async Task set_label()
   {
      if (!is_level_chosen)
      {
         explain("Set name", "level");
         return;
      }

      (string kind, string name) = chosen!.Value;
      Document file = world!.file;
      string? label = typed_label ?? RegionRules.label_of(WorldRegions.find(file.data, kind, name)!);
      typed_label = null;
      await change_checked("Set shown name", file, data => RegionRules.set_label(data, kind, name, label));
   }

   private async Task set_duplicates(bool on)
   {
      if (world is World open)
      {
         await change_checked("Advanced configuration", open.file,
                              data => RegionRules.set_duplicates_allowed(data, on));
      }
   }

   private async Task set_map_rule(bool has_value)
   {
      if (!is_map_chosen || map_rule is not string key)
      {
         explain(has_value ? "Set map rule" : "Clear map rule", is_map_chosen ? "advanced rule" : "map");
         return;
      }

      Document map = world!.map(chosen!.Value.name);
      object? value = has_value ? typed_of(typed_map_value, map.data.get(key)) : null;
      typed_map_value = null;
      await change_checked(value is null ? "Clear map rule" : "Set map rule", map,
                           data => RegionRules.set_map_rule(data, key, value));
   }

   /// <summary>
   /// Makes a change the engine must accept: when the world doesn't compile with it, it is taken back and the reason
   /// shows below.
   /// </summary>
   private async Task change_checked(string label, Document document, Action<JsonObject> change)
   {
      World open = world!;
      int before = document.revision;
      refused = null;
      edited = document;
      document.edit(label, () => change(document.data));

      if (document.revision == before)
      {
         return;
      }

      int made = document.revision;
      is_trying = true;
      string? error;

      try
      {
         error = (await host.background(open.compile_later())).error;
      }
      finally
      {
         is_trying = false;
      }

      // Another change came in between: the check of the whole world tells what is wrong now.
      if (world != open || document.revision != made)
      {
         return;
      }

      if (error is null)
      {
         check.keep(open, null);
         return;
      }

      document.undo();
      refused = (error, open.state());
   }
}
