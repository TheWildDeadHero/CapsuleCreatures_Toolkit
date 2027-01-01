namespace Jade.Core.Json;

/// <summary>
/// A JSON object that keeps its keys in file order, so a saved manifest diffs cleanly.
/// Values are null, bool, long, BigInteger, double, string, <see cref="JsonObject"/> or <see cref="JsonArray"/>.
/// </summary>
public sealed class JsonObject : OrderedDictionary<string, object?>
{
   /// <summary>Makes an empty object.</summary>
   public JsonObject()
   {
   }

   /// <summary>Makes an object of some keys and their values.</summary>
   public JsonObject(IEnumerable<KeyValuePair<string, object?>> entries) : base(entries)
   {
   }

   /// <summary>The value of a key, or null when it is missing (or null).</summary>
   public object? get(string key) => TryGetValue(key, out object? value) ? value : null;

   /// <summary>The value of a key, or a default when the key is missing.</summary>
   public object? get(string key, object? missing) => TryGetValue(key, out object? value) ? value : missing;

   /// <summary>The array a key holds, or null when it holds something else.</summary>
   public JsonArray? array(string key) => get(key) as JsonArray;

   /// <summary>The object a key holds, or null when it holds something else.</summary>
   public JsonObject? child(string key) => get(key) as JsonObject;

   /// <summary>The text a key holds, or null when it holds something else.</summary>
   public string? text(string key) => get(key) as string;

   /// <summary>The whole number a key holds, or a default when it holds something else.</summary>
   public long integer(string key, long missing) => get(key) is long value ? value : missing;

   /// <summary>The array a key holds, added empty when the key is missing.</summary>
   public JsonArray array_or_new(string key)
   {
      if (get(key) is JsonArray found)
      {
         return found;
      }

      JsonArray made = [];
      this[key] = made;
      return made;
   }

   /// <summary>The object a key holds, added empty when the key is missing.</summary>
   public JsonObject child_or_new(string key)
   {
      if (get(key) is JsonObject found)
      {
         return found;
      }

      JsonObject made = [];
      this[key] = made;
      return made;
   }
}

/// <summary>A JSON array (see <see cref="JsonObject"/> for the values it holds).</summary>
public sealed class JsonArray : List<object?>
{
   /// <summary>An empty array.</summary>
   public JsonArray()
   {
   }

   /// <summary>An array holding some values.</summary>
   public JsonArray(IEnumerable<object?> values) : base(values)
   {
   }

   /// <summary>An array holding one value a number of times.</summary>
   public static JsonArray repeat(object? value, int count) => new(Enumerable.Repeat(value, count));

   /// <summary>The objects among the entries.</summary>
   public IEnumerable<JsonObject> objects() => this.OfType<JsonObject>();
}

/// <summary>Copying and comparing JSON values.</summary>
public static class JsonValues
{
   /// <summary>A copy sharing no container with the original (scalars never change, so they are shared).</summary>
   public static object? copy(object? value)
   {
      switch (value)
      {
         case JsonObject source:
            JsonObject target = [];
            target.EnsureCapacity(source.Count);

            foreach ((string key, object? entry) in source)
            {
               target.Add(key, copy(entry));
            }

            return target;

         case JsonArray source:
            JsonArray list = new() { Capacity = source.Count };

            foreach (object? entry in source)
            {
               list.Add(copy(entry));
            }

            return list;

         default:
            return value;
      }
   }

   /// <summary>A copy of an object (see <see cref="copy"/>).</summary>
   public static JsonObject copy_object(JsonObject value) => (JsonObject)copy(value)!;

   /// <summary>Whether two values are the same; the order of an object's keys does not count.</summary>
   public static bool same(object? a, object? b)
   {
      if (ReferenceEquals(a, b))
      {
         return true;
      }

      if (a is JsonObject first && b is JsonObject second)
      {
         return first.Count == second.Count &&
                first.All(entry => second.TryGetValue(entry.Key, out object? other) && same(entry.Value, other));
      }

      if (a is JsonArray left && b is JsonArray right)
      {
         if (left.Count != right.Count)
         {
            return false;
         }

         for (int i = 0; i < left.Count; i++)
         {
            if (!same(left[i], right[i]))
            {
               return false;
            }
         }

         return true;
      }

      return Equals(a, b);
   }
}
