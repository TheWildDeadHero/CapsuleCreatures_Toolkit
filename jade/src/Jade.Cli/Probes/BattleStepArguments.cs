using Jade.Core.Json;

namespace Jade.Cli.Probes;

/// <summary>The arguments of one editing step of a battle.</summary>
/// <param name="given">The step's name, then its arguments.</param>
internal sealed class BattleStepArguments(JsonArray given)
{
   /// <summary>The step's name.</summary>
   public string name => (string)given[0]!;

   /// <summary>Any value.</summary>
   public object? value(int index) => index + 1 < given.Count ? given[index + 1] : null;

   /// <summary>A text.</summary>
   public string text(int index) => (string)value(index)!;

   /// <summary>A text or nothing.</summary>
   public string? word(int index) => value(index) as string;

   /// <summary>A number.</summary>
   public long number(int index) => (long)value(index)!;

   /// <summary>A number or nothing.</summary>
   public long? some(int index) => value(index) is long one ? one : null;

   /// <summary>A place in a list.</summary>
   public int place(int index) => (int)number(index);

   /// <summary>A place in a list or nothing.</summary>
   public int? at(int index) => (int?)some(index);

   /// <summary>Yes or no.</summary>
   public bool flag(int index) => value(index) is true;

   /// <summary>Yes, no or nothing.</summary>
   public bool? choice(int index) => value(index) as bool?;

   /// <summary>Texts.</summary>
   public List<string> texts(int index) => ((JsonArray)value(index)!).Cast<string>().ToList();

   /// <summary>Texts or nothing.</summary>
   public List<string>? some_texts(int index) => value(index) is JsonArray ? texts(index) : null;

   /// <summary>Two numbers or nothing.</summary>
   public (long low, long high)? pair(int index)
   {
      return value(index) is JsonArray list ? ((long)list[0]!, (long)list[1]!) : null;
   }

   /// <summary>A list or nothing.</summary>
   public JsonArray? list(int index) => value(index) as JsonArray;
}
