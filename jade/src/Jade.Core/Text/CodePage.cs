using System.Collections.Frozen;
using System.Globalization;
using System.Numerics;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using Jade.Core.Compilers;
using Jade.Core.Json;

namespace Jade.Core.Text;

/// <summary>What a text may hold besides characters.</summary>
public sealed record TextRules
{
   /// <summary>Plain text: terms only.</summary>
   public static readonly TextRules PLAIN = new();

   /// <summary>The placeholders allowed here.</summary>
   public IReadOnlyCollection<string> placeholders { get; init; } = [];

   /// <summary>Every placeholder there is, with its argument byte.</summary>
   public IReadOnlyDictionary<string, int> known { get; init; } = TextCodes.BATTLE_PLACEHOLDERS;

   /// <summary>The game's terms: a text, or an object with "one" and "many"; null: none.</summary>
   public JsonObject? terms { get; init; }

   /// <summary>Whether braces have a meaning (else they are characters).</summary>
   public bool markup { get; init; } = true;

   /// <summary>Whether controls such as {prompt} and {pause:15} are allowed.</summary>
   public bool controls { get; init; }

   /// <summary>The rules of a field text: a game's own placeholders, and controls.</summary>
   public static TextRules field(IReadOnlyDictionary<string, int> placeholders, JsonObject? terms = null)
   {
      return new TextRules
      {
         placeholders = placeholders.Keys.ToList(), known = placeholders, terms = terms, controls = true,
      };
   }
}

/// <summary>
/// One language's characters and their 8-bit codes (capsule.codepage/1), the same as the engine's text encoder.
/// </summary>
public sealed partial class CodePage
{
   /// <summary>Schema of a code page.</summary>
   public const string SCHEMA = "capsule.codepage/1";

   private const string DIGITS = "0123456789";
   private const char OPEN = '{';
   private const char CLOSE = '}';
   private const char GLYPH_MARK = '#';
   private const char FORM_SEPARATOR = ':';
   private const char ARGUMENT_SEPARATOR = ',';
   private const string TERM_START = "{@";
   private const string ONE_FORM = "one";
   private const string MANY_FORM = "many";
   private const string UNMAPPED = "\uFFFD";
   private const int BYTE_BITS = 8;
   private const int BYTE_MASK = 0xFF;

   private static readonly FrozenSet<string> keys =
      ["schema", "id", "name", "ranges", "map", "aliases", "names", "editor"];

   private static readonly FrozenSet<string> range_keys = ["first", "chars"];

   /// <summary>The engine's own page: printable ASCII.</summary>
   public static readonly CodePage DEFAULT = ascii();

   private readonly Dictionary<int, string> characters_by_code = [];
   private readonly Dictionary<string, int[]> codes_by_text = [];
   private readonly OrderedDictionary<string, int[]> glyph_names = [];
   private int longest;

   /// <summary>Checks and indexes a code page.</summary>
   /// <param name="value">The manifest.</param>
   /// <param name="where">Its name in messages.</param>
   /// <exception cref="ManifestError">The page breaks a rule.</exception>
   public CodePage(object? value, string where = "code page")
   {
      this.where = where;

      if (value is not JsonObject data)
      {
         throw new ManifestError($"{where}: a code page is a JSON object");
      }

      List<string> unknown = data.Keys.Where(key => !keys.Contains(key)).Order(PythonText.order).ToList();

      if (unknown.Count > 0)
      {
         throw new ManifestError($"{where}: unknown keys {JsonText.repr(new JsonArray(unknown))}");
      }

      if (data.text("schema") != SCHEMA)
      {
         throw new ManifestError($"{where}: schema must be {JsonText.repr(SCHEMA)}");
      }

      if (data.text("id") is not { Length: > 0 } page_id)
      {
         throw new ManifestError($"{where}: needs an id (the language)");
      }

      id = page_id;
      name = data.ContainsKey("name") ? data.text("name") ?? JsonText.repr(data.get("name")) : id;
      read_ranges(data);
      read_map(data);
      check_fixed_codes();
      longest = codes_by_text.Keys.Max(text => text.Length);
      read_aliases(data);
      read_names(data);
   }

   /// <summary>The language.</summary>
   public string id { get; }

   /// <summary>The page's name for people.</summary>
   public string name { get; }

   /// <summary>Where it came from, for messages.</summary>
   public string where { get; }

   /// <summary>The file it was read from, or null.</summary>
   public string? path { get; private init; }

   /// <summary>The character of each code.</summary>
   public IReadOnlyDictionary<int, string> characters => characters_by_code;

   /// <summary>The codes of each mapped character and alias.</summary>
   public IReadOnlyDictionary<string, int[]> table => codes_by_text;

   /// <summary>The named glyphs and their codes.</summary>
   public IReadOnlyDictionary<string, int[]> names => glyph_names;

   /// <summary>Reads a code page file.</summary>
   /// <exception cref="ManifestError">It can't be read, or breaks a rule.</exception>
   public static CodePage load(string file)
   {
      try
      {
         return new CodePage(JsonText.parse(File.ReadAllText(file)), Path.GetFileName(file))
         {
            path = Path.GetFullPath(file),
         };
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         throw new ManifestError($"{file}: cannot read the code page ({e.Message})");
      }
      catch (JsonException e)
      {
         throw new ManifestError($"{file}: invalid JSON ({e.Message})");
      }
   }

   /// <summary>The codes with a character, in order: the glyphs the page's font needs.</summary>
   public List<int> glyph_codes() => characters_by_code.Keys.Order().ToList();

   /// <summary>The codes only named glyphs use, in order.</summary>
   public List<int> named_codes()
   {
      return glyph_names.Values.SelectMany(codes => codes).Distinct().Except(characters_by_code.Keys).Order().ToList();
   }

   /// <summary>The codes a font for this page covers: the lowest one, and how many.</summary>
   public (int first, int count) font_span()
   {
      List<int> codes = glyph_codes().Concat(named_codes()).Order().ToList();
      return (codes[0], codes[^1] - codes[0] + 1);
   }

   /// <summary>The characters of a text the page has no code for, each once.</summary>
   public List<string> missing(string text)
   {
      string normal = text.Normalize(NormalizationForm.FormC);
      List<string> found = [];

      for (int i = 0; i < normal.Length;)
      {
         if (normal[i] is '\n' or OPEN or CLOSE)
         {
            i++;
         }
         else if (match(normal, i) is (_, int length))
         {
            i += length;
         }
         else
         {
            string character = character_at(normal, i);
            i += character.Length;

            if (!found.Contains(character))
            {
               found.Add(character);
            }
         }
      }

      return found;
   }

   /// <summary>Encodes a text: terms, placeholders, controls, characters, line breaks and the end.</summary>
   /// <exception cref="ManifestError">Something in the text has no code.</exception>
   public List<int> encode(object? value, string at, TextRules? given = null)
   {
      TextRules rules = given ?? TextRules.PLAIN;

      if (value is not string source)
      {
         throw new ManifestError($"{at}: text must be a string");
      }

      string text = source.Normalize(NormalizationForm.FormC);
      text = rules.markup ? expand_terms(text, at, rules.terms) : text;
      List<int> codes = [];

      for (int i = 0; i < text.Length;)
      {
         if (text[i] == OPEN && rules.markup)
         {
            int end = text.IndexOf(CLOSE, i);
            encode_markup(codes, end > 0 ? text[(i + 1)..end] : "", at, rules);
            i = end + 1;
         }
         else if (text[i] == '\n')
         {
            codes.Add(TextCodes.NEWLINE);
            i++;
         }
         else if (match(text, i) is (int[] found, int length))
         {
            codes.AddRange(found);
            i += length;
         }
         else
         {
            throw no_code(text, i, at);
         }
      }

      codes.Add(TextCodes.END);
      return codes;
   }

   /// <summary>The text of some codes, for previews: placeholders by name, controls left out.</summary>
   /// <param name="codes">The codes, read up to the end code.</param>
   /// <param name="field">The game's own placeholders, or null.</param>
   public string decode(IEnumerable<int> codes, IReadOnlyDictionary<string, int>? field = null)
   {
      Dictionary<int, string> placeholder_names = [];

      foreach ((string placeholder, int code) in TextCodes.BATTLE_PLACEHOLDERS.Concat(field ?? BLANK))
      {
         placeholder_names[code] = placeholder;
      }

      StringBuilder text = new();
      using IEnumerator<int> next = codes.GetEnumerator();
      int take() => next.MoveNext() ? next.Current : TextCodes.END;

      for (int code = take(); code != TextCodes.END; code = take())
      {
         switch (code)
         {
            case TextCodes.NEWLINE:
               text.Append('\n');
               break;

            case TextCodes.PLACEHOLDER:
               int argument = take();
               text.Append(OPEN).Append(placeholder_names.GetValueOrDefault(argument, $"{argument:X2}")).Append(CLOSE);
               break;

            case TextCodes.CONTROL:
               int skipped = TextCodes.control(take())?.widths.Sum() ?? 0;

               for (int i = 0; i < skipped; i++)
               {
                  take();
               }

               break;

            case TextCodes.PROMPT or TextCodes.PAGE_BREAK:
               string control = TextCodes.SIMPLE_CONTROLS.First(entry => entry.Value == code).Key;
               text.Append(OPEN).Append(control).Append(CLOSE);
               break;

            default:
               text.Append(characters_by_code.GetValueOrDefault(code, UNMAPPED));
               break;
         }
      }

      return text.ToString();
   }

   /// <summary>The argument bytes of a game's own placeholders, in the order they are declared.</summary>
   /// <exception cref="ManifestError">A name breaks a rule.</exception>
   public static OrderedDictionary<string, int> field_placeholders(IEnumerable<object?> declared,
                                                                   string where = "placeholders")
   {
      OrderedDictionary<string, int> found = [];

      foreach (object? value in declared)
      {
         if (value is not string name || !placeholder_name().IsMatch(name))
         {
            throw new ManifestError($"{where}: placeholder name {JsonText.repr(value)} must be a lower-case identifier");
         }

         if (TextCodes.SIMPLE_CONTROLS.ContainsKey(name) || TextCodes.CONTROLS.ContainsKey(name))
         {
            IEnumerable<string> reserved = TextCodes.SIMPLE_CONTROLS.Keys.Order(PythonText.order)
                                                    .Concat(TextCodes.CONTROLS.Keys.Order(PythonText.order));
            throw new ManifestError($"{where}: {{{name}}} is a control ({string.Join(", ", reserved)} are reserved)");
         }

         if (found.ContainsKey(name))
         {
            throw new ManifestError($"{where}: placeholder {{{name}}} is declared twice");
         }

         if (found.Count == TextCodes.MAX_FIELD_PLACEHOLDERS)
         {
            throw new ManifestError($"{where}: at most {TextCodes.MAX_FIELD_PLACEHOLDERS} field placeholders");
         }

         found[name] = TextCodes.FIRST_FIELD + found.Count;
      }

      return found;
   }

   /// <summary>Replaces {@concept} and {@concept:many} by the game's words.</summary>
   /// <exception cref="ManifestError">A term is unknown.</exception>
   public static string expand_terms(string text, string where, JsonObject? terms)
   {
      StringBuilder expanded = new();
      int position = 0;

      while (text.IndexOf(TERM_START, position, StringComparison.Ordinal) is int start and >= 0)
      {
         int end = text.IndexOf(CLOSE, start);

         if (end < 0)
         {
            throw new ManifestError($"{where}: term {JsonText.repr(text[start..])} has no closing brace");
         }

         string[] parts = text[(start + TERM_START.Length)..end].Split(FORM_SEPARATOR, 2);
         string word = term_form(parts[0], parts.Length > 1 ? parts[1] : "", where, terms);
         expanded.Append(text, position, start - position).Append(word.Normalize(NormalizationForm.FormC));
         position = end + 1;
      }

      return expanded.Append(text, position, text.Length - position).ToString();
   }

   // -- reading the manifest --------------------------------------------------------------------------------------

   private static IReadOnlyDictionary<string, int> BLANK => FrozenDictionary<string, int>.Empty;

   private static CodePage ascii()
   {
      const char FIRST = ' ';
      const char LAST = '~';
      string printable = string.Concat(Enumerable.Range(FIRST, LAST - FIRST + 1).Select(code => (char)code));
      return new CodePage(new JsonObject
      {
         ["schema"] = SCHEMA, ["id"] = "en", ["name"] = "English (ASCII)",
         ["ranges"] = new JsonArray([new JsonObject { ["first"] = "0x20", ["chars"] = printable }]),
      }, "ascii.codepage.json");
   }

   private void read_ranges(JsonObject data)
   {
      if (data.get("ranges", new JsonArray()) is not JsonArray ranges)
      {
         throw new ManifestError($"{where}: ranges is a list");
      }

      for (int i = 0; i < ranges.Count; i++)
      {
         string at = $"{where}: ranges[{i}]";

         if (ranges[i] is not JsonObject range || range.Keys.Any(key => !range_keys.Contains(key)) ||
             range.text("chars") is not string characters)
         {
            throw new ManifestError($"{at}: {{\"first\": \"0x..\", \"chars\": \"...\"}}");
         }

         long first = code_of(range.get("first"), at);
         int offset = 0;

         foreach (Rune character in characters.EnumerateRunes())
         {
            add(code_of(first + offset, $"{at} character {offset}"), check_character(character.ToString(), at), at);
            offset++;
         }
      }
   }

   private void read_map(JsonObject data)
   {
      if (data.get("map", new JsonObject()) is not JsonObject map)
      {
         throw new ManifestError($"{where}: map is an object of code -> character");
      }

      foreach ((string code, object? character) in map)
      {
         string at = $"{where}: map {code}";
         add(code_of(code, $"{where}: map"), check_character(character, at), at);
      }
   }

   /// <summary>The engine prints blanks and numbers itself, so the space and the digits have fixed codes.</summary>
   private void check_fixed_codes()
   {
      if (!has_code(" ", TextCodes.SPACE))
      {
         throw new ManifestError($"{where}: the space must be code 0x{TextCodes.SPACE:X2}");
      }

      for (int i = 0; i < DIGITS.Length; i++)
      {
         int wanted = TextCodes.DIGIT_ZERO + i;

         if (!has_code(DIGITS[i].ToString(), wanted))
         {
            throw new ManifestError($"{where}: the digit '{DIGITS[i]}' must be code 0x{wanted:X2}");
         }
      }
   }

   private bool has_code(string text, int code)
   {
      return codes_by_text.TryGetValue(text, out int[]? codes) && codes is [int only] && only == code;
   }

   private void read_aliases(JsonObject data)
   {
      if (data.get("aliases", new JsonObject()) is not JsonObject aliases)
      {
         throw new ManifestError($"{where}: aliases is an object of text -> mapped text");
      }

      // An alias stands for mapped characters, never for another alias: they are added together at the end.
      Dictionary<string, int[]> folded = [];

      foreach ((string source, object? target) in aliases)
      {
         string at = $"{where}: alias {JsonText.repr(source)}";
         string text = check_character(source, at);

         if (codes_by_text.ContainsKey(text))
         {
            throw new ManifestError($"{at}: the character is mapped itself");
         }

         folded[text] = match_all(check_character(target, at), at);
      }

      foreach ((string text, int[] codes) in folded)
      {
         codes_by_text[text] = codes;
         longest = Math.Max(longest, text.Length);
      }
   }

   private void read_names(JsonObject data)
   {
      if (data.get("names", new JsonObject()) is not JsonObject named)
      {
         throw new ManifestError($"{where}: names is an object of name -> [codes]");
      }

      foreach ((string glyph, object? value) in named)
      {
         string at = $"{where}: name {JsonText.repr(glyph)}";

         if (!glyph_name().IsMatch(glyph))
         {
            throw new ManifestError($"{at}: a glyph name is a lower-case identifier");
         }

         glyph_names[glyph] = value is JsonArray { Count: > 0 } codes
            ? codes.Select(code => code_of(code, at)).ToArray()
            : throw new ManifestError($"{at}: a list of codes");
      }
   }

   private static int code_of(object? value, string at)
   {
      BigInteger? code = value switch
      {
         long number => number,
         string text when text.StartsWith("0x", StringComparison.OrdinalIgnoreCase) => PythonText.parse_integer(text),
         _ => null,
      };
      return code is BigInteger found && found >= 0 && found <= TextCodes.MAX_GLYPH
         ? (int)found
         : throw new ManifestError($"{at}: code {JsonText.repr(value)} must be 0x00-0x{TextCodes.MAX_GLYPH:X2} " +
                                   "(\"0x..\" or a number)");
   }

   private static string check_character(object? value, string at)
   {
      if (value is not string { Length: > 0 } text)
      {
         throw new ManifestError($"{at}: a character must be a non-empty string");
      }

      if (!text.IsNormalized(NormalizationForm.FormC))
      {
         throw new ManifestError($"{at}: character {JsonText.repr(text)} is not NFC-normalised");
      }

      return !text.Contains('\n') ? text : throw new ManifestError(
         $"{at}: the newline is not a character (it is always 0x{TextCodes.NEWLINE:X2})");
   }

   private void add(int code, string text, string at)
   {
      if (characters_by_code.TryGetValue(code, out string? taken))
      {
         throw new ManifestError(
            $"{at}: code 0x{code:X2} is given twice ({JsonText.repr(taken)} and {JsonText.repr(text)})");
      }

      if (codes_by_text.TryGetValue(text, out int[]? codes))
      {
         throw new ManifestError(
            $"{at}: character {JsonText.repr(text)} is given twice (0x{codes[0]:X2} and 0x{code:X2})");
      }

      characters_by_code[code] = text;
      codes_by_text[text] = [code];
   }

   // -- encoding --------------------------------------------------------------------------------------------------

   /// <summary>The longest mapped text at a position, or null.</summary>
   private (int[] codes, int length)? match(string text, int position)
   {
      for (int length = Math.Min(longest, text.Length - position); length > 0; length--)
      {
         if (codes_by_text.TryGetValue(text.Substring(position, length), out int[]? codes))
         {
            return (codes, length);
         }
      }

      return null;
   }

   private int[] match_all(string text, string at)
   {
      List<int> codes = [];

      for (int i = 0; i < text.Length;)
      {
         (int[] found, int length) = match(text, i) ?? throw no_code(text, i, at);
         codes.AddRange(found);
         i += length;
      }

      return codes.ToArray();
   }

   private ManifestError no_code(string text, int position, string at)
   {
      return new ManifestError($"{at}: character {JsonText.repr(character_at(text, position))} is not in the code " +
                               $"page {JsonText.repr(id)}");
   }

   /// <summary>The character at a position with the marks that combine with it.</summary>
   private static string character_at(string text, int position)
   {
      int end = position + (char.IsSurrogatePair(text, position) ? 2 : 1);

      while (end < text.Length && PythonText.is_combining(text, end))
      {
         end += char.IsSurrogatePair(text, end) ? 2 : 1;
      }

      return text[position..end];
   }

   private void encode_markup(List<int> codes, string item, string at, TextRules rules)
   {
      if (rules.controls && TextCodes.SIMPLE_CONTROLS.TryGetValue(item, out int simple))
      {
         codes.Add(simple);
         return;
      }

      if (item.StartsWith(GLYPH_MARK))
      {
         codes.AddRange(glyph_names.TryGetValue(item[1..], out int[]? glyph) ? glyph : throw new ManifestError(
            $"{at}: unknown glyph {{{item}}} (the code page {JsonText.repr(id)} names " +
            $"{(glyph_names.Count > 0 ? string.Join(", ", glyph_names.Keys.Order(PythonText.order)) : "none")})"));
         return;
      }

      string[] parts = item.Split(FORM_SEPARATOR, 2);

      if (rules.controls && !rules.known.ContainsKey(item) &&
          TextCodes.CONTROLS.TryGetValue(parts[0], out TextControl? control))
      {
         encode_control(codes, parts[0], control, parts.Length > 1 ? parts[1] : "", at);
         return;
      }

      if (!rules.placeholders.Contains(item) || !rules.known.TryGetValue(item, out int argument))
      {
         string offered = string.Join(", ", rules.placeholders.Order(PythonText.order).Select(p => $"{{{p}}}"));
         string what = rules.known.ContainsKey(item) ? "placeholder" : "unknown placeholder";
         throw new ManifestError($"{at}: {what} {{{item}}} is not available here" +
                                 (offered.Length > 0 ? $" (available: {offered})" : " (no placeholders here)"));
      }

      codes.Add(TextCodes.PLACEHOLDER);
      codes.Add(argument);
   }

   /// <summary>A control: its escape, its code, then each argument in its bytes, the lowest first.</summary>
   private static void encode_control(List<int> codes, string name, TextControl control, string arguments, string at)
   {
      string[] values = arguments.Length > 0 ? arguments.Split(ARGUMENT_SEPARATOR) : [];

      if (values.Length != control.widths.Length)
      {
         throw new ManifestError($"{at}: {{{name}}} takes {control.widths.Length} argument(s)");
      }

      codes.Add(TextCodes.CONTROL);
      codes.Add(control.code);

      foreach ((string value, int width) in values.Zip(control.widths))
      {
         BigInteger number = PythonText.parse_integer(value) ?? throw new ManifestError(
            $"{at}: {{{name}}}: {JsonText.repr(value.Trim())} is not a number");

         if (number < 0 || number >= 1 << (BYTE_BITS * width))
         {
            throw new ManifestError($"{at}: {{{name}}}: {number} does not fit {width} byte(s)");
         }

         for (int i = 0; i < width; i++)
         {
            int part = (int)number >> (BYTE_BITS * i) & BYTE_MASK;
            codes.Add(part != TextCodes.END ? part : throw new ManifestError(
               $"{at}: {{{name}}}: an argument byte of 0xFF would read as the end of the text"));
         }
      }
   }

   private static string term_form(string concept, string given, string where, JsonObject? terms)
   {
      string form = given.Length > 0 ? given : ONE_FORM;
      object? term = terms?.get(concept);

      if (term is null)
      {
         throw new ManifestError($"{where}: unknown term {{@{concept}}}{(terms?.Count > 0 ? "" : " (no terms here)")}");
      }

      if (form is not (ONE_FORM or MANY_FORM))
      {
         throw new ManifestError(
            $"{where}: term {{@{concept}:{form}}}: the form is one of {ONE_FORM}, {MANY_FORM}");
      }

      // A term that is one text has only the first form.
      string? word = term is JsonObject forms ? forms.text(form) : form == ONE_FORM ? term as string : null;
      return word ?? throw new ManifestError($"{where}: term {{@{concept}}} has no {JsonText.repr(form)} form");
   }

   [GeneratedRegex(@"\A[a-z_][a-z0-9_]*(:[a-z0-9_]+)?\z")]
   private static partial Regex placeholder_name();

   [GeneratedRegex(@"\A[a-z_][a-z0-9_]*\z")]
   private static partial Regex glyph_name();
}
