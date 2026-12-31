using System.Buffers.Binary;
using System.Numerics;
using System.Text;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Animation;

/// <summary>Builds a bank of animation scripts.</summary>
public sealed class AnimBankWriter
{
   private const int WORD = 4;
   private const int HALF_BITS = 16;
   private const string LETTERS = "bchswaTKSCD";

   private static readonly Dictionary<string, int> generic =
      AnimBank.GENERIC_COMMANDS.Index().ToDictionary(entry => entry.Item.name, entry => entry.Index);

   private readonly List<Symbol> symbols = [];
   private readonly Dictionary<(int kind, string name), int> symbol_places = [];
   private readonly SortedDictionary<int, (string name, string signature)> opcodes = [];
   private readonly Dictionary<string, int> opcode_names = [];
   private readonly List<(string name, string label)> scripts = [];
   private readonly Dictionary<string, int> labels = [];
   private readonly List<byte> code = [];
   private readonly List<(int place, string label)> addresses = [];

   private sealed class Symbol(int kind, string name)
   {
      public int kind { get; } = kind;
      public string name { get; } = name;
      public BigInteger? index { get; set; }
   }

   /// <summary>Names a symbol, or finds it when it is there already.</summary>
   /// <param name="kind">Its kind.</param>
   /// <param name="name">Its name.</param>
   /// <param name="index">The game's number, or null when it is not known.</param>
   /// <returns>Its place.</returns>
   public int symbol(int kind, string name, BigInteger? index = null)
   {
      if (!symbol_places.TryGetValue((kind, name), out int place))
      {
         if (symbols.Count > ushort.MaxValue)
         {
            throw new ManifestError("too many symbols");
         }

         place = symbol_places[(kind, name)] = symbols.Count;
         symbols.Add(new Symbol(kind, name));
      }

      if (index is BigInteger given)
      {
         if (symbols[place].index is BigInteger known && known != given)
         {
            throw new ManifestError($"symbol {JsonText.repr(name)} given two indices ({known}, {given})");
         }

         symbols[place].index = given;
      }

      return place;
   }

   /// <summary>Declares a command of the game.</summary>
   public void opcode(BigInteger op, string name, string signature)
   {
      if (op < AnimBank.FIRST_GAME_OPCODE || op > AnimBank.LAST_OPCODE)
      {
         throw new ManifestError(
            $"game opcode {hex(op)} outside 0x{AnimBank.FIRST_GAME_OPCODE:x}-0x{AnimBank.LAST_OPCODE:x}");
      }

      if (generic.ContainsKey(name))
      {
         throw new ManifestError($"game opcode name {JsonText.repr(name)} is a generic command's");
      }

      foreach (char letter in signature.Where(l => !LETTERS.Contains(l) && l != AnimBank.ARGUMENTS))
      {
         throw new ManifestError(
            $"unknown operand letter {JsonText.repr($"{letter}")} in signature {JsonText.repr(signature)}");
      }

      if (opcodes.TryGetValue((int)op, out (string, string) known) && known != (name, signature))
      {
         throw new ManifestError($"opcode {hex(op)} declared twice");
      }

      opcodes[(int)op] = (name, signature);
      opcode_names[name] = (int)op;
   }

   /// <summary>Names the place of the next command.</summary>
   public void label(string name)
   {
      if (!labels.TryAdd(name, code.Count))
      {
         throw new ManifestError($"label {JsonText.repr(name)} defined twice");
      }
   }

   /// <summary>Starts a script here, or at a label.</summary>
   public void script(string name, string? label = null)
   {
      if (label is null && !labels.ContainsKey(name))
      {
         this.label(name);
      }

      if (scripts.Count >= ushort.MaxValue)
      {
         throw new ManifestError("too many scripts");
      }

      scripts.Add((name, label ?? name));
   }

   /// <summary>The opcode and the operands' letters of a command.</summary>
   public (int op, string signature) signature_of(string command)
   {
      return generic.TryGetValue(command, out int op) ? (op, AnimBank.GENERIC_COMMANDS[op].signature)
         : opcode_names.TryGetValue(command, out op) ? (op, opcodes[op].signature)
         : throw new ManifestError($"unknown command {JsonText.repr(command)}");
   }

   /// <summary>Starts a command; its operands follow.</summary>
   internal void begin(int op) => code.Add((byte)op);

   /// <summary>Adds an argument list.</summary>
   internal void add_list(IReadOnlyList<BigInteger> values)
   {
      if (values.Count > AnimBank.MAX_ARGUMENTS)
      {
         throw new ManifestError($"argument list must be a list of at most {AnimBank.MAX_ARGUMENTS} values, " +
                                 $"got [{string.Join(", ", values)}]");
      }

      code.Add((byte)values.Count);

      foreach (BigInteger value in values)
      {
         add_number('s', value);
      }
   }

   /// <summary>Adds the address of a label, which may come later.</summary>
   internal void add_label(string name)
   {
      addresses.Add((code.Count, name));
      code.AddRange(new byte[WORD]);
   }

   /// <summary>Adds a number of the size a letter says.</summary>
   internal void add_number(char letter, BigInteger value)
   {
      (long low, long high) = letter switch
      {
         'b' => (0L, (long)byte.MaxValue),
         'c' => (sbyte.MinValue, sbyte.MaxValue),
         's' => (short.MinValue, short.MaxValue),
         'w' or AnimBank.ADDRESS => (0, uint.MaxValue),
         _ => (0, ushort.MaxValue),
      };

      if (value < low || value > high)
      {
         throw new ManifestError($"value {value} outside {low}..{high}");
      }

      Span<byte> bytes = stackalloc byte[sizeof(long)];
      BinaryPrimitives.WriteInt64LittleEndian(bytes, (long)value);
      code.AddRange(bytes[..AnimBank.size_of(letter)]);
   }

   /// <summary>The bank.</summary>
   /// <param name="is_indexed">Whether every symbol gets a number: the game then needs no names.</param>
   public byte[] build(bool is_indexed = false)
   {
      byte[] finished = code.ToArray();

      foreach ((int place, string label) in addresses)
      {
         BinaryPrimitives.WriteInt32LittleEndian(finished.AsSpan(place), labels.TryGetValue(label, out int target)
                                                    ? target
                                                    : throw new ManifestError($"undefined label {JsonText.repr(label)}"));
      }

      if (is_indexed)
      {
         give_indices();
      }

      List<byte> strings = [];
      Dictionary<string, uint> offsets = [];
      uint text(string value)
      {
         if (!offsets.TryGetValue(value, out uint offset))
         {
            offset = offsets[value] = (uint)strings.Count;
            strings.AddRange(Ascii.IsValid(value) ? Encoding.ASCII.GetBytes(value)
               : throw new ManifestError($"{JsonText.repr(value)} has other characters than ASCII"));
            strings.Add(0);
         }

         return offset;
      }

      List<byte> script_table = [];
      List<byte> symbol_table = [];
      List<byte> opcode_table = [];

      foreach ((string name, string label) in scripts)
      {
         int start = labels.TryGetValue(label, out int found) ? found : throw new ManifestError(
            $"script {JsonText.repr(name)} starts at undefined label {JsonText.repr(label)}");
         add_words(script_table, (uint)start, text(name));
      }

      foreach (Symbol symbol in symbols)
      {
         BigInteger index = symbol.index ?? AnimBank.UNBOUND;
         uint number = index >= 0 && index <= ushort.MaxValue ? (uint)index
            : throw new ManifestError($"symbol {JsonText.repr(symbol.name)}: index {index} is no 16-bit number");
         add_words(symbol_table, (uint)symbol.kind | number << HALF_BITS, text(symbol.name));
      }

      foreach ((int op, (string name, string signature)) in opcodes)
      {
         add_words(opcode_table, (uint)op, text(name), text(signature));
      }

      return join(is_indexed, script_table, symbol_table, opcode_table, finished, strings);
   }

   private byte[] join(bool is_indexed, params ReadOnlySpan<IReadOnlyCollection<byte>> sections)
   {
      const int CODE = 3;
      List<byte> body = [];
      List<uint> places = [];

      foreach (IReadOnlyCollection<byte> section in sections)
      {
         places.Add((uint)(AnimBank.HEADER_BYTES + body.Count));
         body.AddRange(section);
         body.AddRange(new byte[(AnimBank.SECTION_ALIGN - body.Count % AnimBank.SECTION_ALIGN) % AnimBank.SECTION_ALIGN]);
      }

      List<byte> bank = [];
      add_words(bank, AnimBank.MAGIC, AnimBank.VERSION | (is_indexed ? (uint)AnimBank.FLAG_INDEXED : 0) << HALF_BITS,
                (uint)scripts.Count | (uint)symbols.Count << HALF_BITS, (uint)opcodes.Count,
                places[0], places[1], places[CODE - 1], places[CODE], (uint)sections[CODE].Count, places[CODE + 1],
                (uint)sections[CODE + 1].Count);
      bank.AddRange(body);
      return bank.ToArray();
   }

   /// <summary>Gives symbols without a number the free ones, in the order they were named.</summary>
   private void give_indices()
   {
      foreach (IGrouping<int, Symbol> kind in symbols.GroupBy(symbol => symbol.kind))
      {
         HashSet<BigInteger> taken = kind.Select(symbol => symbol.index).OfType<BigInteger>().ToHashSet();
         int free = 0;

         foreach (Symbol symbol in kind.Where(symbol => symbol.index is null))
         {
            while (!taken.Add(free))
            {
               free++;
            }

            symbol.index = free;
         }
      }
   }

   private static string hex(BigInteger value) => value < 0 ? $"-0x{(ulong)-value:x}" : $"0x{(ulong)value:x}";

   private static void add_words(List<byte> into, params ReadOnlySpan<uint> words)
   {
      Span<byte> bytes = stackalloc byte[WORD];

      foreach (uint word in words)
      {
         BinaryPrimitives.WriteUInt32LittleEndian(bytes, word);
         into.AddRange(bytes);
      }
   }
}
