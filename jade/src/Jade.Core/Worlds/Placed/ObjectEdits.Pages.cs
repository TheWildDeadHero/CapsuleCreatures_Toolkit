using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <content>An object's pages: what it is while flags, variables or self switches hold.</content>
public static partial class ObjectEdits
{
   private const string PAGES = "pages";
   private const string WHEN = "when";
   private const string HIDDEN = "hidden";
   private const string OLD_PAGES = "overrides";
   private const int MAX_PAGES = 255;
   private const long NEW_VALUE = 1;

   private static readonly string[] page_fields =
   [
      "sprite", "facing", "movement", "range", "route", "speed", "frequency", "options", "script", "trigger", HIDDEN,
      ARGUMENTS,
   ];

   private static readonly string[] condition_fields = ["flag", "var", "value", "equal", "self"];
   private static readonly string[] conditions = ["flag", "var", "self"];

   /// <summary>An object's pages.</summary>
   public static List<JsonObject> pages(JsonObject data) => data.array(PAGES)?.objects().ToList() ?? [];

   /// <summary>Adds a page.</summary>
   /// <param name="map">The map.</param>
   /// <param name="index">The object.</param>
   /// <param name="when">When it applies.</param>
   /// <param name="given">What it changes, or null.</param>
   /// <returns>Its number.</returns>
   public static int add_page(JsonObject map, int index, JsonObject when, JsonObject? given = null)
   {
      JsonObject owner = find(map, index);

      if (owner.array(PAGES)?.Count >= MAX_PAGES)
      {
         throw new DocumentError($"an object has at most {MAX_PAGES} pages");
      }

      JsonObject page = [];
      set_when(page, when);
      set_page_fields(page, given ?? []);
      JsonArray all = owner.array_or_new(PAGES);
      all.Add(page);
      return all.Count - 1;
   }

   /// <summary>Changes a page.</summary>
   /// <param name="map">The map.</param>
   /// <param name="index">The object.</param>
   /// <param name="page">The page.</param>
   /// <param name="when">Conditions to change, or null; one that is null goes.</param>
   /// <param name="given">Fields to change, or null; one that is null goes.</param>
   public static void set_page(JsonObject map, int index, int page, JsonObject? when, JsonObject? given = null)
   {
      JsonObject changed = target(map, index, page);

      if (when is not null)
      {
         set_when(changed, when);
      }

      set_page_fields(changed, given ?? []);
   }

   /// <summary>Moves a page to another place in the order.</summary>
   public static void move_page(JsonObject map, int index, int page, int to)
   {
      JsonArray all = pages_with(map, index, page);

      if (to < 0 || to >= all.Count)
      {
         throw new DocumentError($"a page index is 0-{all.Count - 1}");
      }

      object? moved = all[page];
      all.RemoveAt(page);
      all.Insert(to, moved);
   }

   /// <summary>Removes a page.</summary>
   public static void remove_page(JsonObject map, int index, int page)
   {
      JsonArray all = pages_with(map, index, page);
      all.RemoveAt(page);

      if (all.Count == 0)
      {
         find(map, index).Remove(PAGES);
      }
   }

   private static JsonArray pages_with(JsonObject map, int index, int page)
   {
      return find(map, index).array(PAGES) is JsonArray all && page >= 0 && page < all.Count
         ? all
         : throw new DocumentError($"object {index} has no page {page}");
   }

   private static void set_when(JsonObject page, JsonObject given)
   {
      List<string> unknown = given.Keys.Except(condition_fields).Order(StringComparer.Ordinal).ToList();

      if (unknown.Count > 0)
      {
         throw new DocumentError($"page conditions have no {string.Join(", ", unknown)} (known: " +
                                 $"{string.Join(", ", condition_fields)})");
      }

      JsonObject when = JsonValues.copy_object(page.child(WHEN) ?? []);

      foreach ((string key, object? value) in given)
      {
         if (condition(key, value) is object wanted)
         {
            when[key] = wanted;
         }
         else
         {
            when.Remove(key);
         }
      }

      if (!when.ContainsKey("var"))
      {
         when.Remove("value");
         when.Remove("equal");
      }
      else if (!when.ContainsKey("value"))
      {
         when["value"] = NEW_VALUE;
      }

      if (!conditions.Any(when.ContainsKey))
      {
         throw new DocumentError("a page needs a condition: a flag, a variable or self switches");
      }

      page[WHEN] = when;
   }

   /// <summary>A condition as the map writes it, or null for none.</summary>
   private static object? condition(string key, object? value)
   {
      if (value is null || key == "equal" && value is false || key == "self" && value is "" or JsonArray { Count: 0 })
      {
         return null;
      }

      switch (key)
      {
         case "flag" or "var" when value is not string { Length: > 0 }:
            throw new DocumentError($"a page's {key} is a name from the scripts manifest");

         case "value":
            return whole(value, int.MinValue, int.MaxValue, "a page's value");

         case "equal" when value is not true:
            throw new DocumentError("a page's equal is true or false");

         case "self":
            IEnumerable<object?> letters = value is string one ? [one] : value as JsonArray ?? [null];

            if (!letters.All(ObjectCompiler.SELF_SWITCHES.holds))
            {
               throw new DocumentError("a page's self switches are A, B, C or D (or a list of them)");
            }

            List<string> held = ObjectCompiler.SELF_SWITCHES.Where(letter => letters.Contains(letter)).ToList();
            return held.Count == 1 ? held[0] : new JsonArray(held);

         default:
            return value;
      }
   }

   private static void set_page_fields(JsonObject page, JsonObject given)
   {
      check_fields(given, page_fields, "a page");

      foreach ((string key, object? value) in given)
      {
         if (value is null || key == HIDDEN && value is false)
         {
            page.Remove(key);
            continue;
         }

         page[key] = cleaned(key, value);

         if (key != HIDDEN)
         {
            page.Remove(HIDDEN);
         }
      }

      follow_route(page, given);
      tidy_page(page);
   }

   private static void tidy_page(JsonObject page)
   {
      if (Rules.is_set(page.get(HIDDEN)))
      {
         foreach (string key in page.Keys.Where(k => k is not (WHEN or HIDDEN)).ToList())
         {
            page.Remove(key);
         }

         return;
      }

      page.Remove(HIDDEN);
      string? movement = page.text("movement");

      if (movement is not null && !RANGED.Contains(movement))
      {
         page.Remove("range");
      }

      if (movement is not null && movement != CUSTOM)
      {
         page.Remove("route");
      }

      tidy_arguments(page, movement);

      if (movement == CUSTOM && !page.ContainsKey("route"))
      {
         page["route"] = new_route();
      }
   }

   /// <summary>Turns the "overrides" of old maps into pages.</summary>
   private static void pages_from_overrides(JsonObject data)
   {
      JsonArray old = data.array(OLD_PAGES) ?? [];
      data.Remove(OLD_PAGES);
      List<JsonObject> made = [];

      foreach (JsonObject entry in Enumerable.Reverse(old.objects()).Where(e => e.ContainsKey("flag")))
      {
         JsonObject page = new() { [WHEN] = new JsonObject { ["flag"] = entry.get("flag") } };

         foreach ((string key, object? value) in entry.Where(field => field.Key != "flag"))
         {
            page[key] = value;
         }

         made.Add(page);
      }

      if (made.Count > 0)
      {
         data[PAGES] = new JsonArray((data.array(PAGES) ?? []).Concat(made));
      }
   }
}
