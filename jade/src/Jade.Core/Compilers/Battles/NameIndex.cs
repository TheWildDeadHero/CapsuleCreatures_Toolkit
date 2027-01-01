using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>Finds the numbers of one kind of named entry.</summary>
internal sealed class NameIndex
{
   private readonly string kind;
   private readonly OrderedDictionary<string, int> numbers = [];

   /// <summary>Numbers some entries.</summary>
   /// <param name="kind">What they are, for messages.</param>
   /// <param name="entries">Objects with a "name".</param>
   /// <param name="where">Where they stand.</param>
   /// <param name="first">The first one's number.</param>
   public NameIndex(string kind, JsonArray entries, string where, int first = 0)
   {
      this.kind = kind;

      for (int i = 0; i < entries.Count; i++)
      {
         if ((entries[i] as JsonObject)?.text("name") is not string name || string.IsNullOrWhiteSpace(name))
         {
            throw new ManifestError($"{where}[{i}]: needs a name");
         }

         if (!numbers.TryAdd(name, first + i))
         {
            throw new ManifestError($"{where}[{i}]: duplicate {kind} {quote(name)}");
         }
      }
   }

   /// <summary>Numbers some names.</summary>
   public NameIndex(string kind, IEnumerable<string> names, string where) :
      this(kind, new JsonArray(names.Select(name => new JsonObject { ["name"] = name })), where)
   {
   }

   /// <summary>The names, in order.</summary>
   public IReadOnlyList<string> names => numbers.Keys;

   /// <summary>A name's number.</summary>
   /// <exception cref="ManifestError">There is no such name.</exception>
   public int of(object? name, string where)
   {
      return name is string text && numbers.TryGetValue(text, out int number)
         ? number
         : throw new ManifestError($"{where}: unknown {kind} {quote(name)}");
   }
}
