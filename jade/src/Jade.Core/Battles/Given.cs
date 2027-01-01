using System.Diagnostics.CodeAnalysis;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles;

/// <summary>Reading and changing manifests that may hold odd values: what has the wrong kind counts as
/// missing.</summary>
internal static class Given
{
   /// <summary>The key of an entry's name.</summary>
   public const string NAME = "name";

   /// <summary>The key the editor keeps its own notes under.</summary>
   public const string EDITOR = "editor";

   /// <summary>How many users a refusal names.</summary>
   public const int SHOWN_USERS = 6;

   /// <summary>The objects of a list.</summary>
   public static IEnumerable<JsonObject> objects(this JsonObject data, string key) => data.array(key)?.objects() ?? [];

   /// <summary>The names of a list's objects.</summary>
   public static List<string> names(this JsonObject data, string key)
   {
      return data.objects(key).Select(one => one.text(NAME)).OfType<string>().ToList();
   }

   /// <summary>The texts of a list.</summary>
   public static List<string> texts(this JsonObject data, string key)
   {
      return data.array(key)?.OfType<string>().ToList() ?? [];
   }

   /// <summary>The object of a list with a name.</summary>
   public static JsonObject? named(this JsonObject data, string key, string name)
   {
      return data.objects(key).FirstOrDefault(one => one.text(NAME) == name);
   }

   /// <summary>A whole number within bounds.</summary>
   /// <exception cref="DocumentError">It is something else.</exception>
   public static long within(object? value, long lowest, long highest, string what)
   {
      return value is long number && number >= lowest && number <= highest ? number
         : throw new DocumentError($"{what}: a whole number from {lowest} to {highest} (got {JsonText.repr(value)})");
   }

   /// <summary>Whether a list is two whole numbers.</summary>
   public static bool is_pair(object? value, out long first, out long second)
   {
      bool is_pair = value is JsonArray { Count: 2 } list && list[0] is long && list[1] is long;
      (first, second) = is_pair ? ((long)((JsonArray)value!)[0]!, (long)((JsonArray)value)[1]!) : (0, 0);
      return is_pair;
   }

   /// <summary>Whether a text holds something but spaces.</summary>
   public static bool is_filled([NotNullWhen(true)] string? text) => !string.IsNullOrWhiteSpace(text);

   /// <summary>Gives a key a value, or takes it away for null.</summary>
   public static void put(this JsonObject data, string key, object? value)
   {
      if (value is null)
      {
         data.Remove(key);
      }
      else
      {
         data[key] = value;
      }
   }

   /// <summary>A note the editor keeps in an entry.</summary>
   public static string? note(this JsonObject entry, string key) => entry.child(EDITOR)?.text(key);

   /// <summary>Changes a note the editor keeps in an entry; null takes it away.</summary>
   public static void set_note(this JsonObject entry, string key, string? value)
   {
      JsonObject notes = entry.child(EDITOR) ?? [];
      notes.put(key, value);
      entry.put(EDITOR, notes.Count > 0 ? notes : null);
   }

   /// <summary>Renames a key in its place.</summary>
   public static void rename_key(this JsonObject data, string old, string name)
   {
      int at = data.IndexOf(old);

      if (at >= 0 && old != name)
      {
         object? value = data[old];
         data.RemoveAt(at);

         if (data.IndexOf(name) is >= 0 and int taken)
         {
            data.RemoveAt(taken);
            at -= taken < at ? 1 : 0;
         }

         data.Insert(at, name, value);
      }
   }

   /// <summary>Puts a key in front of the others.</summary>
   public static void put_first(this JsonObject data, string key, object? value)
   {
      data.Remove(key);
      data.Insert(0, key, value);
   }

   /// <summary>Exchanges an entry with the one some places further.</summary>
   /// <returns>Whether there is one.</returns>
   public static bool move(this JsonArray list, object? entry, int by)
   {
      int from = list.position_of(entry);
      int to = from + by;

      if (from < 0 || to < 0 || to >= list.Count)
      {
         return false;
      }

      (list[from], list[to]) = (list[to], list[from]);
      return true;
   }

   /// <summary>The place of an entry: this very object, or an equal text or number.</summary>
   public static int position_of(this JsonArray list, object? entry)
   {
      return list.FindIndex(one => entry is JsonObject or JsonArray ? ReferenceEquals(one, entry) : Equals(one, entry));
   }

   /// <summary>Takes an entry out.</summary>
   public static void take(this JsonArray list, object? entry) => list.RemoveAt(list.position_of(entry));

   /// <summary>Puts an entry in, at the end for no place.</summary>
   /// <returns>Its place.</returns>
   public static int insert(this JsonArray list, object? entry, int? at)
   {
      int place = Math.Clamp(at ?? list.Count, 0, list.Count);
      list.Insert(place, entry);
      return place;
   }

   /// <summary>Notes the label of a reference, and lets it follow a new name.</summary>
   public static void follow(this JsonObject? holder, string key, string old, string? name, string label,
                             List<string> found)
   {
      if (holder?.text(key) == old)
      {
         found.Add(label);

         if (name is not null)
         {
            holder[key] = name;
         }
      }
   }

   /// <summary>Notes the label of each reference in a list, and lets them follow a new name.</summary>
   public static void follow_list(this JsonObject? holder, string key, string old, string? name, string label,
                                  List<string> found)
   {
      JsonArray list = holder?.array(key) ?? [];

      for (int i = 0; i < list.Count; i++)
      {
         if (list[i] is string text && text == old)
         {
            found.Add(label);
            list[i] = name ?? old;
         }
      }
   }

   /// <summary>The first few distinct users, for a refusal.</summary>
   public static string users(IEnumerable<string> found)
   {
      return string.Join(", ", found.Distinct().Order(Text.PythonText.order).Take(SHOWN_USERS));
   }
}
