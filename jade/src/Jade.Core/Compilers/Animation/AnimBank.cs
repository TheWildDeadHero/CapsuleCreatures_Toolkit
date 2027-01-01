using System.Buffers.Binary;
using System.Text;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Animation;

/// <summary>What a bank refers to by name.</summary>
/// <param name="kind">Its kind, a place in <see cref="AnimBank.KINDS"/>.</param>
/// <param name="index">The game's number for it, or <see cref="AnimBank.UNBOUND"/>.</param>
/// <param name="name">Its name.</param>
public sealed record AnimSymbol(int kind, int index, string name);

/// <summary>A command's operand.</summary>
/// <param name="value">Its number (a symbol's place, an address, ...).</param>
/// <param name="list">The numbers, when it is an argument list.</param>
public readonly record struct AnimOperand(long value, IReadOnlyList<int>? list = null);

/// <summary>A decoded command.</summary>
/// <param name="address">Where it stands in the code.</param>
/// <param name="op">Its opcode.</param>
/// <param name="name">Its name.</param>
/// <param name="signature">A letter for each operand.</param>
/// <param name="operands">The operands.</param>
/// <param name="size">Its bytes.</param>
public sealed record AnimCommand(int address, int op, string name, string signature,
                                 IReadOnlyList<AnimOperand> operands, int size);

/// <summary>A bank of animation scripts, as the engine's script player reads it.</summary>
public sealed class AnimBank
{
   /// <summary>The kinds of symbols.</summary>
   public static readonly IReadOnlyList<string> KINDS = ["template", "task", "sound_task", "callback", "data"];

   /// <summary>The generic commands with their operands' letters; an opcode is a place in this list.</summary>
   public static readonly IReadOnlyList<(string name, string signature)> GENERIC_COMMANDS =
   [
      ("end", ""), ("delay", "b"), ("wait_visual", ""), ("wait_sound", ""), ("jump", "a"), ("call", "a"),
      ("return", ""), ("set_arg", "bs"), ("jump_if_arg_eq", "bsa"), ("create_sprite", "Tbv"), ("create_task", "Kbv"),
      ("create_sound_task", "Sbv"), ("load_gfx", "h"), ("unload_gfx", "h"), ("play_se", "hc"),
      ("set_blend", "bbbbb"), ("blend_off", ""), ("bg_show", "bb"), ("bg_scroll", "bss"), ("nop", ""),
   ];

   /// <summary>The first opcode a game may use for a command of its own.</summary>
   public const int FIRST_GAME_OPCODE = 0x40;

   /// <summary>The last one.</summary>
   public const int LAST_OPCODE = 0xFF;

   /// <summary>The number of a symbol that is found by its name when the game runs.</summary>
   public const int UNBOUND = 0xFFFF;

   /// <summary>Most entries of an argument list.</summary>
   public const int MAX_ARGUMENTS = 8;

   /// <summary>The letter of an argument list.</summary>
   public const char ARGUMENTS = 'v';

   /// <summary>The letter of an address in the code.</summary>
   public const char ADDRESS = 'a';

   internal const uint MAGIC = 0x4D4E4143;
   internal const int VERSION = 1;
   internal const int HEADER_BYTES = 44;
   internal const int FLAG_INDEXED = 1;
   internal const int SECTION_ALIGN = 4;
   private const string KIND_LETTERS = "TKSCD";
   private const uint NO_NAME = 0xFFFFFFFF;
   private const int SCRIPT_BYTES = 8;
   private const int SYMBOL_BYTES = 8;
   private const int OPCODE_BYTES = 12;
   private const int WORD = 4;
   private const int HALF = 2;

   /// <summary>Whether every symbol has the game's number.</summary>
   public bool is_indexed { get; private init; }

   /// <summary>The scripts: name and address.</summary>
   public required IReadOnlyList<(string name, int address)> scripts { get; init; }

   /// <summary>The symbols.</summary>
   public required IReadOnlyList<AnimSymbol> symbols { get; init; }

   /// <summary>The game's own commands by opcode.</summary>
   public required IReadOnlyDictionary<int, (string name, string signature)> opcodes { get; init; }

   /// <summary>The code.</summary>
   public required byte[] code { get; init; }

   /// <summary>The kind of symbol a letter stands for, or -1.</summary>
   public static int kind_of(char letter) => KIND_LETTERS.IndexOf(letter);

   /// <summary>The letter of a kind of symbol.</summary>
   public static char letter_of(int kind) => KIND_LETTERS[kind];

   /// <summary>Bytes of an operand, or 0 for an unknown letter.</summary>
   public static int size_of(char letter)
   {
      return letter switch
      {
         'b' or 'c' => 1,
         'h' or 's' => HALF,
         'w' or ADDRESS => WORD,
         _ => kind_of(letter) >= 0 ? HALF : 0,
      };
   }

   /// <summary>The name and letters of an opcode, or null when the bank does not know it.</summary>
   public (string name, string signature)? command_of(int op)
   {
      return op < GENERIC_COMMANDS.Count ? GENERIC_COMMANDS[op]
         : opcodes.TryGetValue(op, out (string, string) found) ? found : null;
   }

   /// <summary>Reads a bank.</summary>
   /// <exception cref="ManifestError">It is damaged, or no bank.</exception>
   public static AnimBank read(ReadOnlyMemory<byte> data)
   {
      const int COUNTS = 8;
      const int OFFSETS = 16;
      const int SCRIPTS = 0;
      const int SYMBOLS = 1;
      const int OPCODES = 2;
      const int CODE = 3;
      const int CODE_SIZE = 4;
      const int STRINGS = 5;
      const int STRINGS_SIZE = 6;
      ReadOnlySpan<byte> bytes = data.Span;

      if (bytes.Length < HEADER_BYTES)
      {
         throw new ManifestError("shorter than the header");
      }

      if (word(bytes, 0) != MAGIC)
      {
         throw new ManifestError("not an animation bank (magic)");
      }

      int version = half(bytes, WORD);

      if (version != VERSION)
      {
         throw new ManifestError($"version {version}, this tool reads {VERSION}");
      }

      long offset(int field) => word(data.Span, OFFSETS + field * WORD);
      int count(int field) => half(data.Span, COUNTS + field * HALF);
      ReadOnlyMemory<byte> section(int field, long size)
      {
         long at = offset(field);
         return at % SECTION_ALIGN == 0 && at + size <= data.Length ? data.Slice((int)at, (int)size)
            : throw new ManifestError($"section at {at} ({size} bytes) misaligned or past the bank");
      }

      ReadOnlyMemory<byte> script_table = section(SCRIPTS, count(SCRIPTS) * SCRIPT_BYTES);
      ReadOnlyMemory<byte> symbol_table = section(SYMBOLS, count(SYMBOLS) * SYMBOL_BYTES);
      ReadOnlyMemory<byte> opcode_table = section(OPCODES, count(OPCODES) * OPCODE_BYTES);
      byte[] code = section(CODE, offset(CODE_SIZE)).ToArray();
      byte[] strings = section(STRINGS, offset(STRINGS_SIZE)).ToArray();
      Dictionary<int, (string, string)> opcodes = [];
      List<(string, int)> scripts = rows(script_table, SCRIPT_BYTES)
         .Select(row => (text(strings, word(row.Span, WORD)), (int)word(row.Span, 0))).ToList();
      List<AnimSymbol> symbols = rows(symbol_table, SYMBOL_BYTES)
         .Select(row => new AnimSymbol(row.Span[0], half(row.Span, HALF),
                                       text(strings, word(row.Span, WORD)))).ToList();

      foreach (ReadOnlyMemory<byte> row in rows(opcode_table, OPCODE_BYTES))
      {
         opcodes[row.Span[0]] = (text(strings, word(row.Span, WORD)), text(strings, word(row.Span, WORD + WORD)));
      }

      return new AnimBank
      {
         is_indexed = (half(bytes, WORD + HALF) & FLAG_INDEXED) != 0, scripts = scripts, symbols = symbols,
         opcodes = opcodes, code = code,
      };
   }

   /// <summary>Decodes the command at an address.</summary>
   /// <exception cref="ManifestError">There is none.</exception>
   public AnimCommand decode(int address)
   {
      if (address < 0 || address >= code.Length)
      {
         throw new ManifestError($"address {(uint)address} past the code");
      }

      int op = code[address];
      (string name, string signature) = command_of(op) ??
                                        throw new ManifestError($"unknown opcode 0x{op:x} at {address}");
      int at = address + 1;
      List<AnimOperand> operands = [];

      foreach (char letter in signature)
      {
         if (letter == ARGUMENTS)
         {
            operands.Add(new AnimOperand(0, read_list(address, ref at)));
            continue;
         }

         int size = size_of(letter);

         if (size == 0)
         {
            throw new ManifestError($"opcode 0x{op:x} has unknown operand letter {JsonText.repr($"{letter}")}");
         }

         if (at + size > code.Length)
         {
            throw new ManifestError($"command at {address} runs past the code");
         }

         operands.Add(new AnimOperand(read_number(letter, at)));
         at += size;
      }

      return new AnimCommand(address, op, name, signature, operands, at - address);
   }

   /// <summary>Every command, in the order of the code.</summary>
   /// <exception cref="ManifestError">The code is damaged.</exception>
   public List<AnimCommand> commands()
   {
      List<AnimCommand> found = [];

      for (int at = 0; at < code.Length; at += found[^1].size)
      {
         found.Add(decode(at));
      }

      return found;
   }

   /// <summary>What is wrong with the bank.</summary>
   public List<string> problems()
   {
      List<AnimCommand> decoded;

      try
      {
         decoded = commands();
      }
      catch (ManifestError e)
      {
         return [e.Message];
      }

      HashSet<long> starts = decoded.Select(command => (long)command.address).ToHashSet();
      List<string> found = scripts.Where(script => !starts.Contains((uint)script.address)).Select(
         script => $"script {JsonText.repr(script.name)} starts at {(uint)script.address}, not on a command").ToList();
      found.AddRange(decoded.SelectMany(command => command.signature.Zip(
         command.operands, (letter, operand) => problem_of(command, letter, operand.value, starts))).OfType<string>());

      if (is_indexed)
      {
         found.AddRange(symbols.Index().Where(entry => entry.Item.index == UNBOUND).Select(
            entry => $"indexed bank: symbol {entry.Index} ({kind_name(entry.Item.kind)} " +
                     $"{JsonText.repr(entry.Item.name)}) has no index"));
      }

      return found;
   }

   /// <summary>The name of a kind of symbol.</summary>
   internal static string kind_name(int kind)
   {
      return kind < KINDS.Count ? KINDS[kind] : throw new ManifestError($"unknown symbol kind {kind}");
   }

   private string? problem_of(AnimCommand command, char letter, long value, HashSet<long> starts)
   {
      if (letter == ADDRESS && !starts.Contains(value))
      {
         return $"{command.name} at {command.address}: address {value} is not on a command";
      }

      int kind = kind_of(letter);
      return kind < 0 ? null
         : value >= symbols.Count ? $"{command.name} at {command.address}: symbol {value} past the symbol table"
         : symbols[(int)value].kind != kind
            ? $"{command.name} at {command.address}: symbol {value} is not a {KINDS[kind]}"
         : null;
   }

   private List<int> read_list(int address, ref int at)
   {
      if (at >= code.Length)
      {
         throw new ManifestError($"argument list past the code at {address}");
      }

      int count = code[at++];

      if (count > MAX_ARGUMENTS || at + count * HALF > code.Length)
      {
         throw new ManifestError($"bad argument list at {address}");
      }

      int start = at;
      at += count * HALF;
      return Enumerable.Range(0, count).Select(i => (int)(short)half(code, start + i * HALF)).ToList();
   }

   private long read_number(char letter, int at)
   {
      return letter switch
      {
         'b' => code[at],
         'c' => (sbyte)code[at],
         's' => (short)half(code, at),
         'w' or ADDRESS => word(code, at),
         _ => half(code, at),
      };
   }

   private static IEnumerable<ReadOnlyMemory<byte>> rows(ReadOnlyMemory<byte> table, int size)
   {
      return Enumerable.Range(0, table.Length / size).Select(i => table.Slice(i * size, size));
   }

   private static string text(byte[] strings, uint offset)
   {
      if (offset == NO_NAME)
      {
         return "";
      }

      int end = offset < strings.Length ? Array.IndexOf(strings, (byte)0, (int)offset) : -1;

      if (end < 0)
      {
         throw new ManifestError($"string offset {offset} past the strings");
      }

      ReadOnlySpan<byte> bytes = strings.AsSpan((int)offset..end);
      return Ascii.IsValid(bytes) ? Encoding.ASCII.GetString(bytes)
         : throw new ManifestError("a name has other characters than ASCII");
   }

   private static uint word(ReadOnlySpan<byte> data, int at) => BinaryPrimitives.ReadUInt32LittleEndian(data[at..]);

   private static int half(ReadOnlySpan<byte> data, int at) => BinaryPrimitives.ReadUInt16LittleEndian(data[at..]);
}
