using System.Globalization;
using System.Numerics;
using System.Text.RegularExpressions;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Animation;

/// <summary>Reads and writes banks as text (.canim files).</summary>
public static partial class AnimAssembler
{
   private const char COMMENT = '#';
   private const char QUOTE = '"';

   /// <summary>A kind or a number, and a name.</summary>
   private const int PAIR = 2;

   /// <summary>Makes a bank from its text.</summary>
   /// <param name="text">The text.</param>
   /// <param name="folder">Where the manifests it names are.</param>
   /// <param name="is_indexed">Whether every symbol gets a number even when the text does not ask for it.</param>
   /// <param name="usage">Gets how often each command is used, or null.</param>
   public static byte[] assemble(string text, string folder = ".", bool is_indexed = false,
                                 IDictionary<string, int>? usage = null)
   {
      AnimBankWriter bank = new();
      string[] lines = line_ends().Split(text);

      for (int i = 0; i < lines.Length; i++)
      {
         string line = lines[i].Split(COMMENT)[0].Trim();

         if (line == ".indexed")
         {
            is_indexed = true;
         }
         else if (line.Length > 0)
         {
            try
            {
               assemble_line(bank, line, folder, usage);
            }
            catch (ManifestError e)
            {
               throw new ManifestError($"line {i + 1}: {e.Message}");
            }
         }
      }

      return bank.build(is_indexed);
   }

   /// <summary>Writes a bank as text that assembles to the same bank.</summary>
   public static string disassemble(AnimBank bank)
   {
      List<AnimCommand> commands = bank.commands();
      Dictionary<long, string> labels = [];

      foreach (long address in bank.scripts.Select(script => (long)(uint)script.address).Concat(
                  commands.SelectMany(c => c.signature.Zip(c.operands).Where(o => o.First == AnimBank.ADDRESS)
                                            .Select(o => o.Second.value))))
      {
         labels.TryAdd(address, $"L_{address:x4}");
      }

      string place(long address) => labels.GetValueOrDefault(address) ?? $"{address}";
      List<string> lines =
      [
         $"# animation bank: {bank.scripts.Count} scripts, {bank.symbols.Count} symbols, {commands.Count} commands",
         .. bank.opcodes.OrderBy(entry => entry.Key)
                .Select(entry => $".opcode 0x{entry.Key:x2} {entry.Value.name} \"{entry.Value.signature}\""),
      ];

      if (bank.is_indexed)
      {
         lines.Add(".indexed");
      }

      lines.AddRange(bank.symbols.Select(
         s => $".symbol {AnimBank.kind_name(s.kind)} {s.name}" +
              (bank.is_indexed && s.index != AnimBank.UNBOUND ? $" {s.index}" : "")));
      lines.AddRange(bank.scripts.Select(s => $".entry \"{s.name}\" {place((uint)s.address)}"));

      foreach (AnimCommand command in commands)
      {
         if (labels.TryGetValue(command.address, out string? label))
         {
            lines.Add($"{label}:");
         }

         IEnumerable<string> operands = command.signature.Zip(command.operands, (letter, operand) =>
            letter == AnimBank.ADDRESS ? place(operand.value) : operand_text(bank, letter, operand));
         lines.Add($"   {string.Join(' ', operands.Prepend(command.name))}");
      }

      return string.Join('\n', lines) + "\n";
   }

   /// <summary>A list, a symbol or a number as text.</summary>
   internal static string operand_text(AnimBank bank, char letter, AnimOperand operand)
   {
      return operand.list is IReadOnlyList<int> list ? $"[{string.Join(", ", list)}]"
         : AnimBank.kind_of(letter) >= 0 && operand.value < bank.symbols.Count
            ? $"{letter}:{bank.symbols[(int)operand.value].name}" : $"{operand.value}";
   }

   private static void assemble_line(AnimBankWriter bank, string line, string folder, IDictionary<string, int>? usage)
   {
      if (line.EndsWith(':') && !line.Contains(' '))
      {
         bank.label(line[..^1]);
         return;
      }

      string[] tokens = token().Matches(line).Select(match => match.Value).ToArray();
      string head = tokens[0];
      string[] rest = tokens[1..];

      if (head == ".manifest")
      {
         foreach ((int op, (string name, string signature)) in AnimExtensions.signatures(
                     rest.Select(file => Path.Combine(folder, file.Trim(QUOTE))).ToList()))
         {
            bank.opcode(op, name, signature);
         }

         return;
      }

      if (usage is not null && !head.StartsWith('.'))
      {
         usage[head] = usage.TryGetValue(head, out int count) ? count + 1 : 1;
      }

      switch (head)
      {
         case ".opcode":
            check_count(rest, PAIR, true);
            bank.opcode(number(rest[0]), rest[1], rest.ElementAtOrDefault(PAIR)?.Trim(QUOTE) ?? "");
            break;

         case ".symbol":
            check_count(rest, PAIR, true);
            int kind = AnimBank.KINDS.Index().Where(k => k.Item == rest[0]).Select(k =>
                                                                                   k.Index).DefaultIfEmpty(-1).First();
            BigInteger? index = rest.Length > PAIR ? number(rest[PAIR]) : null;
            bank.symbol(kind >= 0 ? kind : throw new ManifestError("tuple.index(x): x not in tuple"), rest[1], index);
            break;

         case ".script":
            bank.script(rest.Length > 0 ? rest[0] : throw new ManifestError("list index out of range"));
            break;

         case ".entry":
            check_count(rest, PAIR, false);
            bank.script(rest[0].Trim(QUOTE), rest[1]);
            break;

         default:
            assemble_command(bank, head, rest);
            break;
      }
   }

   /// <summary>Refuses too few or too many words, in the words of the engine's tool.</summary>
   private static void check_count(string[] words, int count, bool may_be_more)
   {
      if (words.Length < count)
      {
         throw new ManifestError($"not enough values to unpack (expected {(may_be_more ? "at least " : "")}{count}, " +
                                 $"got {words.Length})");
      }

      if (words.Length > count && !may_be_more)
      {
         throw new ManifestError($"too many values to unpack (expected {count})");
      }
   }

   private static void assemble_command(AnimBankWriter bank, string name, string[] words)
   {
      (int op, string signature) = bank.signature_of(name);
      List<Action> operands = [];

      foreach ((char letter, string word) in signature.Zip(words))
      {
         int kind = AnimBank.kind_of(letter);

         if (letter == AnimBank.ARGUMENTS)
         {
            string inner = word.Trim('[', ']').Trim();
            List<BigInteger> values = inner.Length > 0 ? inner.Split(',').Select(v => number(v.Trim())).ToList() : [];
            operands.Add(() => bank.add_list(values));
         }
         else if (letter == AnimBank.ADDRESS && !plain_number().IsMatch(word))
         {
            operands.Add(() => bank.add_label(word));
         }
         else if (kind >= 0)
         {
            string symbol = word.StartsWith($"{letter}:") && word.Length > PAIR ? word[PAIR..]
               : throw new ManifestError($"operand {JsonText.repr(word)} must be {letter}:name");
            operands.Add(() => bank.add_number(letter, bank.symbol(kind, symbol)));
         }
         else
         {
            BigInteger value = number(word);
            operands.Add(() => bank.add_number(letter, value));
         }
      }

      if (words.Length != signature.Length)
      {
         throw new ManifestError($"{name} takes {signature.Length} operands, got {words.Length}");
      }

      bank.begin(op);
      operands.ForEach(add => add());
   }

   /// <summary>A number, also in hexadecimal (0x), octal (0o) or binary (0b).</summary>
   private static BigInteger number(string text)
   {
      return parse_number(text) ??
             throw new ManifestError($"invalid literal for int() with base 0: {JsonText.repr(text)}");
   }

   /// <summary>A number, also in hexadecimal (0x), octal (0o) or binary (0b), or null when the text is none.</summary>
   internal static BigInteger? parse_number(string text)
   {
      Match match = any_number().Match(text.Trim());

      if (!match.Success)
      {
         return null;
      }

      const int HEX = 16;
      const int OCTAL = 8;
      const int BINARY = 2;
      const int DECIMAL = 10;
      string digits = match.Groups["digits"].Value.Replace("_", "");
      BigInteger number_base = match.Groups["base"].Value.ToLowerInvariant() switch
      {
         "0x" => HEX,
         "0o" => OCTAL,
         "0b" => BINARY,
         _ => DECIMAL,
      };
      BigInteger value = digits.Aggregate(BigInteger.Zero, (sum, digit) => sum * number_base +
                                             int.Parse($"{digit}", NumberStyles.HexNumber,
                                                       CultureInfo.InvariantCulture));
      return match.Groups["sign"].Value == "-" ? -value : value;
   }

   [GeneratedRegex("\r\n|[\n\r\v\f\u001c\u001d\u001e\u0085\u2028\u2029]")]
   private static partial Regex line_ends();

   [GeneratedRegex(@"\[[^\]]*\]|""[^""]*""|\S+")]
   private static partial Regex token();

   [GeneratedRegex(@"^-?(0[xX][0-9a-fA-F]+|[0-9]+)\z")]
   private static partial Regex plain_number();

   [GeneratedRegex(@"^(?<sign>[+-]?)((?<base>0[xX])_?(?<digits>[0-9a-fA-F]+(_[0-9a-fA-F]+)*)" +
                   @"|(?<base>0[oO])_?(?<digits>[0-7]+(_[0-7]+)*)|(?<base>0[bB])_?(?<digits>[01]+(_[01]+)*)" +
                   @"|(?<digits>[1-9][0-9]*(_[0-9]+)*|0+(_0+)*))\z")]
   private static partial Regex any_number();
}
