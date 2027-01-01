using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>The Locations tab: named places, their banners and previews.</summary>
public sealed class LocationsPanel : MapTabPanel
{
   private const string NONE = "";
   private const string NO_PREVIEW = "no preview";
   private const double LEFT_WEIGHT = 2;
   private const double RIGHT_WEIGHT = 3;
   private const double STYLES_HEIGHT = 110;
   private const double LOCATIONS_HEIGHT = 130;
   private const double SEQUENCES_HEIGHT = 90;

   private static readonly string[] color_labels = ["Ink", "Shadow", "Fill", "Border"];

   private string? picked_style;
   private string? picked_location;
   private int picked_sequence = -1;

   /// <summary>Creates the tab.</summary>
   /// <param name="page">The page it is on.</param>
   /// <param name="additions">Where it adds its hover text and check.</param>
   public LocationsPanel(WorldPage page, MapAdditions additions) : base(page)
   {
      additions.hover_texts.Add((session, at) => session.map is JsonObject map && MapCells.is_painted(map, at) &&
                                                 Locations.of_map(map) is string key ? $"location {key}" : null);
      additions.checks.Add(Locations.notices);
   }

   /// <inheritdoc/>
   public override string id => "locations";

   /// <inheritdoc/>
   public override string title => "Locations";

   /// <inheritdoc/>
   protected override Node view(World open)
   {
      JsonObject data = open.file.data;
      List<MapNotice> found = Locations.notices(open, null);
      return new Split(
         true,
         new Scroll(new Column(
            new Group("World",
                      Choice.of("Warp transition", EventCompiler.TRANSITIONS, Locations.transition(data), name =>
               edit_world("Set transition", world => Locations.set_transition(world, name))) with
            {
               tip = "The transition of warps that name none (the Events tab sets a warp's own)",
            }),
            new Group("Banner styles", styles_box(data)))) { weight = LEFT_WEIGHT },
         new Scroll(new Column(
            new Group("Map", new Column(map_row(open), map_choice(data))), new Group("Locations", locations_box(data)),
            new Label(MapNotice.lines(found, "No location problems.")) { key = "problems" })) { weight =
                                                                                               RIGHT_WEIGHT });
   }

   private Choice map_choice(JsonObject world)
   {
      return Choice.of("Location", [NONE, .. Locations.all(world).Keys],
                       map is Document document ? Locations.of_map(document.data) ?? NONE : NONE,
                       key => edit_map("Set location",
                                       data => Locations.set_map(world, data, key.Length > 0 ? key : null))) with
      {
         key = "map location", enabled = map is not null,
      };
   }

   // -- banner styles ----------------------------------------------------------------------------------------------

   private Column styles_box(JsonObject world)
   {
      JsonObject styles = Locations.styles(world);
      picked_style = picked_style is not null && styles.ContainsKey(picked_style) ? picked_style : null;
      JsonObject? style = picked_style is null ? null : styles.child(picked_style);
      bool is_open = style is not null;

      string text(string key) => style?.get(key) is object value ? Rules.text_of(value) : "";
      NumberField frames(string label, string key, int highest) => FormParts.number(
         label, style?.get(key) ?? LocationCompiler.DEFAULTS[key], 1, highest, n => set_style(key, (long)n)) with
      {
         enabled = is_open,
      };

      return new Column([
         FormParts.list("styles",
                        styles.Select(s => new ListEntry(s.Key, $"{s.Key}: {Locations.describe_style(s.Value)}")),
                        picked_style, name =>
                        {
                           picked_style = name;
                           refresh();
                        }) with { height = STYLES_HEIGHT, weight = 0 },
         new Row(new Button("Add", () => attempt(add_style)) { key = "add style" },
                 new Button("Remove", remove_style) { key = "remove style", tip = "Only a style no location uses" }),
         new TextField("Name", picked_style ?? "", name => rename_style(name.Trim())) { enabled = is_open },
         new Row(new TextField("Frame", text("frame"), path => set_style("frame", given(path)))
                 {
                    weight = 1, enabled = is_open, placeholder = "none: a plain box in the colors",
                    tip = "A 24x24 PNG (3x3 tiles: corners, edges, interior), relative to the world file; its pixels " +
                          "in the " +
                          "fill color become the text background",
                 },
                 new Button("...", () => attempt(choose_frame)) { tip = "Choose the frame image", enabled = is_open }),
         .. Locations.COLORS.Select((key, i) =>
                                    new TextField(color_labels[i], text(key), color => set_style(key, given(color)))
         {
            enabled = is_open, placeholder = Rules.text_of(LocationCompiler.DEFAULTS[key]),
         }),
         frames("Shown for (frames)", "frames", LocationCompiler.MAX_BANNER_FRAMES),
         frames("Slides in (frames)", "slide", LocationCompiler.MAX_BANNER_SLIDE),
      ]);
   }

   private static string? given(string text) => text.Trim() is { Length: > 0 } some ? some : null;

   private void set_style(string key, object? value)
   {
      if (picked_style is not string name || world is not World open)
      {
         return;
      }

      object? standard = LocationCompiler.DEFAULTS.GetValueOrDefault(key);
      object? now = Locations.styles(open.file.data).child(name)?.get(key) ?? standard;

      if (JsonValues.same(now, value ?? standard))
      {
         refresh();
      }
      else
      {
         edit_world("Change banner style",
                    data => Locations.set_style(data, open.file.folder, name, new JsonObject { [key] = value }));
      }
   }

   private async Task add_style()
   {
      if (await ask_name("Banner style") is string name)
      {
         edit_world("Add banner style", data =>
         {
            Locations.add_style(data, name);
            picked_style = name;
         });
      }
   }

   private void rename_style(string name)
   {
      if (picked_style is string old && name.Length > 0 && name != old)
      {
         edit_world("Rename banner style", data =>
         {
            Locations.rename_style(data, old, name);
            picked_style = name;
         });
      }
      else
      {
         refresh();
      }
   }

   private void remove_style()
   {
      if (picked_style is not string name)
      {
         explain("Remove banner style", "banner style");
      }
      else
      {
         edit_world("Remove banner style", data => Locations.remove_style(data, name));
      }
   }

   private async Task choose_frame()
   {
      if (await host.open_file(new FileQuestion("Banner frame (24x24)", ".png")) is string path)
      {
         set_style("frame", path);
      }
   }

   // -- locations --------------------------------------------------------------------------------------------------

   private Column locations_box(JsonObject world)
   {
      JsonObject all = Locations.all(world);
      picked_location = picked_location is not null && all.ContainsKey(picked_location) ? picked_location : null;
      JsonObject? location = picked_location is null ? null : all.child(picked_location);
      bool is_open = location is not null;
      List<JsonObject> entries = is_open ? Locations.sequences(world, picked_location!) : [];
      picked_sequence = picked_sequence < entries.Count ? picked_sequence : -1;
      JsonObject? entry = picked_sequence < 0 ? null : entries[picked_sequence];
      return new Column(
         FormParts.list("locations", all.Select(l => new ListEntry(l.Key, $"{l.Key}: {Locations.describe(l.Value)}")),
                        picked_location, key =>
                        {
                           (picked_location, picked_sequence) = (key, -1);
                           refresh();
                        }) with { height = LOCATIONS_HEIGHT, weight = 0 },
         new Row(new Button("Add", () => attempt(add_location)) { key = "add location" },
                 new Button("Remove", remove_location)
                 {
                    key = "remove location", tip = "Its maps are in no location afterwards",
                 }),
         new TextField("Key", picked_location ?? "", key => rename_location(key.Trim()))
         {
            enabled = is_open, tip = "What maps name; renaming it changes them too",
         },
         new TextField("Banner text", location?.text("name") ?? "",
                       text => change("Change location", (data, key) => Locations.set_name(data, key, text)))
         {
            enabled = is_open,
         },
         Choice.of("Banner style", [NONE, .. Locations.styles(world).Keys], location?.text("banner") ?? NONE,
                   name => change("Change location", (data, key) => Locations.set_banner(data, key, given(name)))) with
         {
            enabled = is_open,
         },
         Choice.of("Preview", [NO_PREVIEW, .. Locations.SHOWS],
                   location?.child("preview") is JsonObject preview ? preview.text("show") ?? Locations.SHOWS[0]
                      : NO_PREVIEW,
                   show => change("Change preview", (data, key) =>
                                  Locations.set_preview(data, key, show == NO_PREVIEW ? null : show))) with
         {
            enabled = is_open, tip = "always: every time the player enters the location; first: on the first visit",
         },
         new Label("Preview sequences (the last whose conditions all hold plays)"),
         new EntryList(entries.Select((e, i) => new ListEntry($"{i}", Locations.describe_sequence(e))).ToList(),
                       picked_sequence < 0 ? null : $"{picked_sequence}", row =>
                       {
                          picked_sequence = int.Parse(row);
                          refresh();
                       })
         {
            key = "sequences", height = SEQUENCES_HEIGHT,
         },
         new Row(new Button("Add...", () => attempt(add_sequence)) { key = "add sequence",
                                                                    tip = "A capsule.sequence/1 file" },
                 new Button("Remove", remove_sequence) { key = "remove sequence" }),
         new TextField("Sequence", entry?.text("sequence") ?? "", set_sequence) { enabled = entry is not null },
         new TextField("When", entry is null ? "" : string.Join(", ", Locations.conditions_of(entry)), set_when)
         {
            enabled = entry is not null, placeholder = "always (else e.g. night)",
            tip = "Encounter condition names (the world's), comma separated",
         });
   }

   private void change(string label, Action<JsonObject, string> apply)
   {
      if (picked_location is string key)
      {
         edit_world(label, data => apply(data, key));
      }
   }

   private async Task add_location()
   {
      if ((await host.ask_text("Location", "Key (what maps name):"))?.Trim() is { Length: > 0 } key &&
          await host.ask_text("Location", "Banner text:") is string name && name.Trim().Length > 0)
      {
         edit_world("Add location", data =>
         {
            Locations.add(data, key, name, Locations.styles(data).Keys.FirstOrDefault());
            (picked_location, picked_sequence) = (key, -1);
         });
      }
   }

   private void rename_location(string name)
   {
      if (picked_location is string old && name.Length > 0 && name != old)
      {
         edit_world_and_maps(open =>
         {
            Locations.rename(open, old, name);
            picked_location = name;
         });
      }
      else
      {
         refresh();
      }
   }

   private void remove_location()
   {
      if (picked_location is not string key)
      {
         explain("Remove location", "location");
      }
      else
      {
         edit_world_and_maps(open => Locations.remove(open, key));
      }
   }

   private async Task add_sequence()
   {
      if (picked_location is null)
      {
         explain("Add preview sequence", "location");
      }
      else if (await host.open_file(new FileQuestion("Preview sequence", ".json")) is string path &&
               world is World open)
      {
         change("Add preview sequence",
                (data, key) => picked_sequence = Locations.add_sequence(data, open.file.folder, key, path));
      }
   }

   private void remove_sequence()
   {
      if (picked_sequence < 0)
      {
         explain("Remove preview sequence", "preview sequence");
      }
      else
      {
         change("Remove preview sequence", (data, key) => Locations.remove_sequence(data, key, picked_sequence));
      }
   }

   private void set_sequence(string path)
   {
      if (given(path) is string some && world is World open)
      {
         change("Change preview sequence",
                (data, key) => Locations.set_sequence(data, open.file.folder, key, picked_sequence, some));
      }
      else
      {
         refresh();
      }
   }

   private void set_when(string text)
   {
      string[] names = text.Split(',', StringSplitOptions.TrimEntries | StringSplitOptions.RemoveEmptyEntries);
      change("Change preview sequence", (data, key) => Locations.set_when(data, key, picked_sequence, names));
   }
}
