using System.Numerics;
using System.Text;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Rulesets;

/// <summary>What a token of a formula is.</summary>
internal enum FormulaTokenKind
{
   Number,
   Name,
   Operator,
}

/// <summary>A token of a formula.</summary>
/// <param name="kind">What it is.</param>
/// <param name="text">Its text.</param>
/// <param name="number">A number's value.</param>
internal readonly record struct FormulaToken(FormulaTokenKind kind, string text, BigInteger number = default)
{
   /// <summary>The token as a message shows it.</summary>
   public string shown => kind == FormulaTokenKind.Number ? number.ToString() : JsonText.repr(text);

   /// <summary>Whether it is an operator.</summary>
   public bool is_operator(string op) => kind == FormulaTokenKind.Operator && text == op;
}

/// <summary>Reads the expressions of rulesets: whole numbers, names, C's operators and functions.</summary>
internal class FormulaParser
{
   /// <summary>Operators of one character.</summary>
   public const string SINGLE_OPERATORS = "+-*/%()<>!,&|^~";

   /// <summary>The functions every expression has, with their number of arguments.</summary>
   public static readonly OrderedDictionary<string, int> FUNCTIONS = new()
   {
      ["min"] = 2, ["max"] = 2, ["clamp"] = 3, ["abs"] = 1, ["isqrt"] = 1, ["isqrt_ceil"] = 1, ["if"] = 3,
   };

   /// <summary>Operators before a value.</summary>
   public static readonly OrderedDictionary<string, UnaryKind> UNARY_OPERATORS = new()
   {
      ["-"] = UnaryKind.Negate, ["!"] = UnaryKind.Not, ["~"] = UnaryKind.Invert,
   };

   private static readonly string[] double_operators = ["<<", ">>", "<=", ">=", "==", "!=", "&&", "||"];

   /// <summary>Operators between values, the loosest first.</summary>
   public static readonly string[][] LEVELS =
   [
      ["||"], ["&&"], ["==", "!="], ["<", "<=", ">", ">="], ["|"], ["^"], ["&"], ["<<", ">>"], ["+", "-"],
      ["*", "/", "%"],
   ];

   private readonly IReadOnlyList<FormulaToken> tokens;
   private readonly HashSet<string> names;
   private readonly Func<string, bool> is_constant;
   private readonly IReadOnlyDictionary<string, int>? functions;

   /// <summary>Prepares the reading of some tokens.</summary>
   protected FormulaParser(IReadOnlyList<FormulaToken> tokens, IEnumerable<string> names,
                           Func<string, bool> is_constant, string where,
                           IReadOnlyDictionary<string, int>? functions)
   {
      this.tokens = tokens;
      this.names = names.ToHashSet();
      this.is_constant = is_constant;
      this.where = where;
      this.functions = functions;
   }

   /// <summary>Where the expression stands, for messages.</summary>
   protected string where { get; }

   /// <summary>The next token's position.</summary>
   protected int position { get; set; }

   /// <summary>Reads an expression.</summary>
   /// <param name="text">The expression; anything but text is refused.</param>
   /// <param name="names">The inputs and variables it may read.</param>
   /// <param name="constants">The constants it may read.</param>
   /// <param name="where">Where it stands.</param>
   /// <param name="functions">Further functions, with their number of arguments.</param>
   public static FormulaNode parse(object? text, IEnumerable<string> names, IReadOnlyDictionary<string, long> constants,
                                   string where, IReadOnlyDictionary<string, int>? functions = null)
   {
      if (text is not string words || string.IsNullOrWhiteSpace(words))
      {
         throw new ManifestError($"{where}: expression must be a non-empty string");
      }

      return new FormulaParser(tokenize(words, where), names, constants.ContainsKey, where, functions).parse_all();
   }

   /// <summary>Splits an expression into tokens.</summary>
   public static List<FormulaToken> tokenize(string text, string where)
   {
      List<FormulaToken> found = [];
      text = text.TrimEnd();
      int at = 0;

      while (true)
      {
         while (at < text.Length && char.IsWhiteSpace(text[at]))
         {
            at++;
         }

         if (at >= text.Length)
         {
            return found;
         }

         int end = at;

         if (char.IsAsciiDigit(text[at]))
         {
            end = end_of(text, at, char.IsAsciiDigit);
            found.Add(new FormulaToken(FormulaTokenKind.Number, text[at..end], BigInteger.Parse(text[at..end])));
         }
         else if (is_name_start(text[at]))
         {
            end = name_end(text, at);
            found.Add(new FormulaToken(FormulaTokenKind.Name, text[at..end]));
         }
         else
         {
            string op = double_operators.FirstOrDefault(o => string.CompareOrdinal(text, at, o, 0, o.Length) == 0) ??
                        Rune.GetRuneAt(text, at).ToString();

            if (op.Length != 2 && !SINGLE_OPERATORS.Contains(op) || char.IsSurrogate(op[0]))
            {
               throw new ManifestError($"{where}: character {JsonText.repr(op)} is not allowed");
            }

            end = at + op.Length;
            found.Add(new FormulaToken(FormulaTokenKind.Operator, op));
         }

         at = end;
      }
   }

   private static bool is_name_start(char c) => char.IsAsciiLetter(c) || c == '_';

   private static bool is_name_part(char c) => is_name_start(c) || char.IsAsciiDigit(c);

   private static int end_of(string text, int at, Func<char, bool> belongs)
   {
      while (at < text.Length && belongs(text[at]))
      {
         at++;
      }

      return at;
   }

   /// <summary>The end of a name: parts joined by points, where a later part may be a number.</summary>
   private static int name_end(string text, int at)
   {
      at = end_of(text, at, is_name_part);

      while (at + 1 < text.Length && text[at] == '.' && is_name_part(text[at + 1]))
      {
         at = end_of(text, at + 1, is_name_start(text[at + 1]) ? is_name_part : char.IsAsciiDigit);
      }

      return at;
   }

   /// <summary>The next token, or null at the end.</summary>
   protected FormulaToken? peek() => position < tokens.Count ? tokens[position] : null;

   /// <summary>Whether the next token is an operator.</summary>
   protected bool at_operator(string op) => peek()?.is_operator(op) == true;

   /// <summary>Takes the next token, which must be an operator when one is given.</summary>
   protected virtual FormulaToken take(string? op = null)
   {
      FormulaToken? next = peek();

      if (next is not FormulaToken token || (op is not null && !token.is_operator(op)))
      {
         throw new ManifestError($"{where}: expected {op ?? "a value"}" +
                                 (next is FormulaToken wrong ? $", got {wrong.shown}" : " at the end"));
      }

      position++;
      return token;
   }

   /// <summary>Reads everything.</summary>
   protected FormulaNode parse_all()
   {
      FormulaNode node = binary(0);
      return peek() is FormulaToken rest ? throw new ManifestError($"{where}: unexpected {rest.shown}") : node;
   }

   /// <summary>Reads operators of a level and those that bind tighter.</summary>
   protected FormulaNode binary(int level)
   {
      if (level == LEVELS.Length)
      {
         return unary();
      }

      FormulaNode node = binary(level + 1);

      while (peek() is { kind: FormulaTokenKind.Operator } token && LEVELS[level].Contains(token.text))
      {
         position++;
         node = new BinaryNode(token.text, node, binary(level + 1));
      }

      return node;
   }

   private FormulaNode unary()
   {
      if (peek() is { kind: FormulaTokenKind.Operator } token &&
          UNARY_OPERATORS.TryGetValue(token.text, out UnaryKind kind))
      {
         position++;
         return new UnaryNode(kind, unary());
      }

      return atom();
   }

   /// <summary>Reads a number, a name, a call or a part in parentheses.</summary>
   protected virtual FormulaNode atom()
   {
      FormulaToken token = take();

      if (token.kind == FormulaTokenKind.Number)
      {
         return new NumberNode(token.number);
      }

      if (token.is_operator("("))
      {
         FormulaNode node = binary(0);
         take(")");
         return node;
      }

      if (token.kind != FormulaTokenKind.Name)
      {
         throw new ManifestError($"{where}: unexpected {token.shown}");
      }

      return at_operator("(") ? call(token.text) : named(token.text);
   }

   private CallNode call(string name)
   {
      if (functions?.TryGetValue(name, out int count) != true && !FUNCTIONS.TryGetValue(name, out count))
      {
         throw new ManifestError($"{where}: unknown function {JsonText.repr(name)}");
      }

      position++;
      List<FormulaNode> arguments = [binary(0)];

      while (at_operator(","))
      {
         position++;
         arguments.Add(binary(0));
      }

      take(")");
      return arguments.Count == count
         ? new CallNode(name, arguments)
         : throw new ManifestError($"{where}: {name}() takes {count} argument(s)");
   }

   private FormulaNode named(string name)
   {
      return names.Contains(name) ? new VariableNode(name)
         : is_constant(name) ? new ConstantNode(name)
         : throw new ManifestError($"{where}: unknown name {JsonText.repr(name)} (inputs: " +
                                   $"{string.Join(", ", names.Order(PythonText.order))})");
   }
}
