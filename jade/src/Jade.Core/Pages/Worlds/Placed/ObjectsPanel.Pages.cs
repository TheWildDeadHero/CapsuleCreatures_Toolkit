using Jade.Core.Compilers;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <content>The pages of the chosen object: how it changes with flags, variables and self switches.</content>
public sealed partial class ObjectsPanel
{
   private const string KEEP = "(the object's)";
   private const string NEW_ROUTE = "turn random\nwait 60";
   private const string FIRST_SWITCH = "A";
   private const double PAGE_LIST_HEIGHT = 90;

   private Column pages_form(World open, Compiled<ScriptNames> names, JsonObject owner)
   {
      List<JsonObject> pages = ObjectEdits.pages(owner);
      return new Column([
         new EntryList(pages.Select((page, i) => new ListEntry($"{i}", ObjectText.describe_page(page))).ToList(),
                       picked_page < 0 ? null : $"{picked_page}", row =>
                       {
                          picked_page = int.Parse(row);
                          refresh();
                       })
         {
            key = "pages", height = PAGE_LIST_HEIGHT,
         },
         new Row(new Button("Add", () => add_page(names.value, owner))
                 {
                    key = "add page", tip = "A page waiting for a flag (or self switch A)",
                 },
                 new Button("Remove", remove_page) { key = "remove page" },
                 new Button("Up", () => move_page(-1, pages.Count)) { tip = "Earlier pages lose to later ones" },
                 new Button("Down", () => move_page(1, pages.Count))),
         .. picked_page < 0 ? [] : page_rows(open, names, pages[picked_page]),
      ]);
   }

   private IEnumerable<Node?> page_rows(World open, Compiled<ScriptNames> names, JsonObject page)
   {
      JsonObject when = page.child("when") ?? [];
      bool is_seen = page.get("hidden") is not true;
      bool has_variable = when.get("var") is not null;
      bool has_range = page.array("range") is not null;
      JsonObject? own_options = page.child("options");
      yield return Choice.of("While flag", [NONE, .. names.value?.flags ?? []], when.text("flag") ?? NONE,
                             name => set_when("flag", name.Length > 0 ? name : null));
      yield return new Row(
         Choice.of("While variable", [NONE, .. names.value?.variables.Keys ?? []], when.text("var") ?? NONE,
                   name => set_when("var", name.Length > 0 ? name : null)) with { weight = 1 },
         FormParts.number(null, when.get("value") ?? 1L, int.MinValue, int.MaxValue,
                          n => set_when("value", (long)n)) with
         {
            key = "page value", enabled = has_variable,
         },
         new Check("equal (else at least)", when.get("equal") is true, on => set_when("equal", on ? true : null))
         {
            enabled = has_variable,
         });
      yield return new Row(new Label("While self"),
                           FormParts.checks("page self", ObjectCompiler.SELF_SWITCHES, self_switches(when), letters =>
         set_when("self", letters.Count > 0 ? new JsonArray(letters) : null)));
      yield return new Check("absent while this page applies", !is_seen, on => set_page("hidden", on ? true : null));
      yield return FormParts.named("Sprite", page.text("sprite") ?? KEEP, [KEEP, .. sprite_names(open)],
                                   name => set_page("sprite", kept(name))) with
      {
         key = "page sprite", enabled = is_seen,
      };
      yield return own("Movement", "movement", page, ObjectEdits.movements, is_seen);
      yield return new Check("own range", has_range, on => set_page("range", on ? new JsonArray([1L, 1L]) : null))
      {
         enabled = is_seen,
      };
      yield return range_row("Range", "page range", page.array("range"), is_seen && has_range,
                             range => set_page("range", range));
      yield return new Row(
         FormParts.number("Speed", page.get("speed") ?? 0L, 0, RouteCompiler.MAX_SPEED,
                          n => set_page("speed", n > 0 ? (long)n : null)) with
         {
            key = "page speed", enabled = is_seen, tip = $"0: {KEEP}",
         },
         FormParts.number("frequency", page.get("frequency") ?? 0L, 0, RouteCompiler.MAX_FREQUENCY,
                          n => set_page("frequency", n > 0 ? (long)n : null)) with
         {
            key = "page frequency", enabled = is_seen, tip = $"0: {KEEP}",
         });
      yield return new Check("own options", own_options is not null,
                             on => set_page("options", on ? new JsonObject() : null))
      {
         enabled = is_seen,
      };
      yield return option_row("page option", own_options, is_seen && own_options is not null, (option, on) =>
         set_page("options", with_option(own_options!, option, on)));
      yield return new Check("own move route (movement custom)", page.child("route") is not null, on =>
         set_route(on ? NEW_ROUTE : null, null, null, picked_page))
      {
         enabled = is_seen,
      };
      yield return page_route_box.view(page.child("route"), $"{map_name}/{chosen?.index}/{picked_page}",
                                       route_flags(names), is_seen && page.child("route") is not null);
      yield return own("Facing", "facing", page, Rules.DIRECTIONS, is_seen);
      yield return own("Script", "script", page, names.value?.scripts ?? [], is_seen);
      yield return own("Trigger", "trigger", page, ObjectCompiler.TRIGGERS, is_seen);
   }

   private Choice own(string label, string key, JsonObject page, IReadOnlyList<string> names, bool is_open)
   {
      return Choice.of(label, [KEEP, .. names], page.text(key) ?? KEEP, name => set_page(key, kept(name))) with
      {
         key = $"page {key}", enabled = is_open,
      };
   }

   private static string? kept(string name) => name is KEEP or "" ? null : name;

   private static List<string> self_switches(JsonObject when)
   {
      return when.get("self") is string one ? [one] : when.array("self")?.OfType<string>().ToList() ?? [];
   }

   private static JsonObject with_option(JsonObject given, string option, bool on)
   {
      JsonObject changed = JsonValues.copy_object(given);

      if (on == ObjectEdits.OPTIONS[option])
      {
         changed.Remove(option);
      }
      else
      {
         changed[option] = on;
      }

      return changed;
   }

   // -- changing them ---------------------------------------------------------------------------------------------

   private void set_page(string key, object? value)
   {
      if (chosen is { } one && picked_page >= 0 &&
          !JsonValues.same(ObjectEdits.pages(one.data)[picked_page].get(key), value))
      {
         edit_map("Change page", data => ObjectEdits.set_page(data, one.index, picked_page, null,
                                                              new JsonObject { [key] = value }));
      }
   }

   private void set_when(string key, object? value)
   {
      if (chosen is { } one && picked_page >= 0)
      {
         edit_map("Change page",
                  data => ObjectEdits.set_page(data, one.index, picked_page, new JsonObject { [key] = value }));
      }
   }

   private void add_page(ScriptNames? names, JsonObject owner)
   {
      JsonObject when = names?.flags.FirstOrDefault() is string flag ? new() { ["flag"] = flag }
                                                                     : new() { ["self"] = FIRST_SWITCH };
      JsonObject given = owner.get("script") is object script ? new() { ["script"] = script }
                                                              : new() { ["facing"] =
                                                                       owner.text("facing") ?? DEFAULT_FACING };
      edit_map("Add page", data => picked_page = ObjectEdits.add_page(data, chosen!.Value.index, when, given));
   }

   private void remove_page()
   {
      if (chosen is not { } one || picked_page < 0)
      {
         explain("Remove page", "page");
      }
      else if (edit_map("Remove page", data => ObjectEdits.remove_page(data, one.index, picked_page)))
      {
         picked_page = -1;
         refresh();
      }
   }

   private void move_page(int by, int count)
   {
      if (chosen is not { } one || picked_page < 0)
      {
         explain("Move page", "page");
      }
      else if (picked_page + by >= 0 && picked_page + by < count)
      {
         edit_map("Move page", data =>
         {
            ObjectEdits.move_page(data, one.index, picked_page, picked_page + by);
            picked_page += by;
         });
      }
   }
}
