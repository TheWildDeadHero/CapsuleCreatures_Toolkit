using System.Numerics;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Scripts;

/// <summary>Reads a source into declarations. This file holds the declarations, values and conditions.</summary>
internal sealed partial class ScriptParser
{
   private readonly ScriptVmTable vm;
   private readonly string file;
   private readonly List<ScriptToken> tokens;
   private int position;

   /// <summary>Splits the source.</summary>
   /// <exception cref="ScriptError">A character fits nowhere.</exception>
   public ScriptParser(ScriptVmTable vm, string text, string file)
   {
      this.vm = vm;
      this.file = file;
      tokens = new ScriptLexer(text, file, vm.keywords).tokens();
   }

   /// <summary>The declarations of the file.</summary>
   /// <exception cref="ScriptError">The source breaks the grammar.</exception>
   public List<ScriptNode> declarations()
   {
      List<ScriptNode> found = [];

      while (peek().kind != TokenKind.End)
      {
         found.Add(declaration());
      }

      foreach (ScriptNode node in found)
      {
         node.stamp(file);
      }

      return found;
   }

   // -- tokens ----------------------------------------------------------------------------------------------------

   private ScriptToken peek(int ahead = 0) => tokens[Math.Min(position + ahead, tokens.Count - 1)];

   private ScriptToken take()
   {
      ScriptToken token = peek();
      position++;
      return token;
   }

   private ScriptError error(string message, ScriptToken? token = null)
   {
      ScriptToken place = token ?? peek();
      return new ScriptError(message, file, place.line, place.column);
   }

   private static bool is_word(ScriptToken token, string text)
   {
      return token.kind is TokenKind.Name or TokenKind.Symbol && token.text == text;
   }

   private bool at(string text) => is_word(peek(), text);

   private bool at_name(IEnumerable<string> names) => peek().kind == TokenKind.Name && names.Contains(peek().text);

   private bool accept(string text)
   {
      if (!at(text))
      {
         return false;
      }

      position++;
      return true;
   }

   private void expect(string text)
   {
      if (!accept(text))
      {
         throw error($"expected '{text}', found {peek().shown}");
      }
   }

   private void end_statement() => expect(";");

   private string name(string what)
   {
      ScriptToken token = peek();
      return token.kind == TokenKind.Name && !vm.keywords.Contains(token.text)
         ? take().text
         : throw error($"expected {what}, found {token.shown}");
   }

   private BigInteger number()
   {
      ScriptToken token = peek();
      return token.kind == TokenKind.Number
         ? ScriptLexer.number(take().text)
         : throw error($"expected a number, found {token.shown}");
   }

   private string one_of(IEnumerable<string> allowed)
   {
      List<string> words = allowed.ToList();
      return words.Contains(peek().text)
         ? take().text
         : throw error($"expected {string.Join(", ", words)}, found {peek().shown}");
   }

   private List<T> several<T>(int count, Func<T> read) => Enumerable.Range(0, count).Select(_ => read()).ToList();

   private List<T> separated<T>(Func<T> read)
   {
      List<T> found = [read()];

      while (accept(","))
      {
         found.Add(read());
      }

      return found;
   }

   // -- declarations ----------------------------------------------------------------------------------------------

   private ScriptNode declaration()
   {
      const int BODY_AHEAD = 2;
      ScriptToken token = peek();

      if (token.kind is TokenKind.Name)
      {
         switch (token.text)
         {
            case "flag":
               return flag_declaration(take());

            case "var":
               return var_declaration(take());

            case "const":
               take();
               string constant = name("a constant name");
               expect("=");
               BigInteger value = number();
               end_statement();
               return new ScriptNode("const", token) { ["name"] = constant, ["value"] = value };

            case "native":
               return native_declaration(take());

            case "script":
               take();
               string script = name("a script name");
               return new ScriptNode("script", token) { ["name"] = script, ["body"] = block() };

            case "map_scripts":
               return map_declaration(take());

            case "when":
               ScriptNode choice = when_head();
               choice["body"] = declaration_block();
               choice["other"] = accept("else") ? declaration_block() : null;
               return choice;
         }
      }

      if (peek(1).kind == TokenKind.Name)
      {
         string after = peek(BODY_AHEAD).text;

         if (at("movement") && after == "{")
         {
            take();
            string movement = name("a movement name");
            return new ScriptNode("movement", token) { ["name"] = movement, ["steps"] = route_body() };
         }

         if (at("mart") && after == "{")
         {
            return mart_declaration(take());
         }

         if (at("step") && after == ";")
         {
            take();
            string step = name("a route step name");
            end_statement();
            return new ScriptNode("step", token) { ["name"] = step };
         }
      }

      throw error("expected a declaration (flag, var, const, native, script, map_scripts, when, movement, mart, " +
                  $"step), found {token.shown}");
   }

   private ScriptNode flag_declaration(ScriptToken token)
   {
      string flag = name("a flag name");
      string life = accept(":") ? lifetime() : vm.lifetimes[0];
      end_statement();
      return new ScriptNode("flag", token) { ["name"] = flag, ["lifetime"] = life };
   }

   private ScriptNode var_declaration(ScriptToken token)
   {
      string variable = name("a variable name");
      expect(":");

      if (!ScriptLanguage.TYPES.ContainsKey(peek().text))
      {
         throw error("expected a type: u8, u16 or u32");
      }

      ScriptNode found = new("var", token) { ["name"] = variable, ["type"] = take().text };
      found["lifetime"] = vm.lifetimes.Contains(peek().text) ? lifetime() : vm.lifetimes[0];

      if (peek().kind == TokenKind.Number)
      {
         found["from"] = number();
         expect("..");
         found["to"] = number();
      }

      end_statement();
      return found;
   }

   private ScriptNode native_declaration(ScriptToken token)
   {
      ScriptNode found = new("native", token) { ["name"] = name("a native name") };
      expect("(");
      found["params"] = at(")") ? [] : separated(() => name("a parameter name"));
      expect(")");

      if (accept("->"))
      {
         expect("value");
         found["returns"] = true;
      }

      found["waits"] = accept("waits");
      end_statement();
      return found;
   }

   private ScriptNode map_declaration(ScriptToken token)
   {
      string map = name("a map name");
      IReadOnlyList<string> kinds = vm.words("TriggerKind");
      List<ScriptNode> entries = [];
      expect("{");

      while (!accept("}"))
      {
         ScriptToken first = peek();

         if (!kinds.Contains(first.text))
         {
            throw error($"expected {string.Join(", ", kinds)}");
         }

         take();
         ScriptNode? condition = ScriptLanguage.CONDITION_KINDS.Contains(first.text) ? this.condition() : null;
         expect("->");
         string target = name("a script name");
         end_statement();
         entries.Add(new ScriptNode("trigger", first)
         {
            ["kind"] = first.text, ["cond"] = condition, ["script"] = target,
         });
      }

      return new ScriptNode("map_scripts", token) { ["name"] = map, ["entries"] = entries };
   }

   private ScriptNode mart_declaration(ScriptToken token)
   {
      string mart = name("a mart name");
      expect("{");
      List<ScriptNode> items = at("}") ? [] : separated(operand);
      expect("}");
      return new ScriptNode("mart", token) { ["name"] = mart, ["items"] = items };
   }

   private List<ScriptNode> declaration_block()
   {
      List<ScriptNode> body = [];
      expect("{");

      while (!accept("}"))
      {
         body.Add(declaration());
      }

      return body;
   }

   private List<IReadOnlyList<string>> route_body()
   {
      List<IReadOnlyList<string>> steps = [];
      expect("{");

      while (!accept("}"))
      {
         List<string> words = [];

         while (!at(";") && !at("}"))
         {
            ScriptToken token = take();
            words.Add(token.kind != TokenKind.End ? token.text : throw error(
               "expected ';' before the end of the file", token));
         }

         accept(";");

         if (words.Count > 0)
         {
            steps.Add(words);
         }
      }

      return steps;
   }

   private string lifetime()
   {
      return vm.lifetimes.Contains(peek().text)
         ? take().text
         : throw error("expected a lifetime: permanent, daily, area or map");
   }

   private ScriptNode when_head()
   {
      ScriptNode found = new("when", take()) { ["negate"] = accept("not") };

      if (at("glitch") && peek(1).text == "(")
      {
         take();
         expect("(");
         found["glitch"] = peek() is { kind: TokenKind.Text, text.Length: > 0 }
            ? take().text
            : throw error("glitch(...) names a glitch id as a string");
         expect(")");
         return found;
      }

      expect("game");
      expect("(");
      found["games"] = separated(() => name("a game name"));
      expect(")");
      return found;
   }

   // -- values and conditions -------------------------------------------------------------------------------------

   private string var_ref() => named_ref("var", "a variable name");

   private string flag_ref() => named_ref("flag", "a flag name");

   private string named_ref(string word, string what)
   {
      expect(word);
      expect("(");
      string found = name(what);
      expect(")");
      return found;
   }

   private string? optional_result() => accept("->") ? var_ref() : null;

   private string result()
   {
      expect("->");
      return var_ref();
   }

   private string needed_result(string message, ScriptToken token)
   {
      return accept("->") ? var_ref() : throw error(message, token);
   }

   private ScriptNode operand()
   {
      ScriptToken token = peek();
      bool is_call = peek(1).text == "(";

      if (token.kind == TokenKind.Number)
      {
         return new ScriptNode("num", token) { ["value"] = number() };
      }

      if (token.kind == TokenKind.Reference)
      {
         return new ScriptNode("ref", token) { ["ref"] = take().text };
      }

      if (at("var") && is_call)
      {
         return new ScriptNode("varop", token) { ["name"] = var_ref() };
      }

      if (at("map") && is_call)
      {
         return new ScriptNode("mapref", token) { ["name"] = named_ref("map", "a map name") };
      }

      if (ScriptLanguage.LEVEL_WORDS.Contains(token.text) && is_call)
      {
         take();
         expect("(");
         string level = name($"a {token.text} name");
         expect(")");
         return new ScriptNode("levelref", token) { ["level"] = token.text, ["name"] = level };
      }

      if (at("script") && is_call)
      {
         return new ScriptNode("scriptref", token) { ["name"] = named_ref("script", "a script name") };
      }

      if (vm.queries.TryGetValue(token.text, out bool takes_object))
      {
         take();
         ScriptNode? target = null;

         if (takes_object)
         {
            expect("(");
            target = object_ref();
            expect(")");
         }

         return new ScriptNode("query", token) { ["query"] = token.text, ["obj"] = target };
      }

      if (token.text is "yes" or "true" or "no" or "false")
      {
         take();
         return new ScriptNode("num", token) { ["value"] = token.text is "yes" or "true" ? 1 : 0 };
      }

      return token.kind == TokenKind.Name && !vm.keywords.Contains(token.text)
         ? new ScriptNode("constname", token) { ["name"] = take().text }
         : throw error($"expected a value (number, constant, var(...), yes / no), found {JsonText.repr(token.text)}");
   }

   private ScriptNode object_ref()
   {
      ScriptToken token = peek();
      string? constant = token.text switch
      {
         "self" when at("self") => "kObjectSelf",
         "player" when at("player") => "kObjectPlayer",
         _ when token.kind == TokenKind.Name && peek(1).text != "(" =>
            ScriptLanguage.OBJECT_WORDS.GetValueOrDefault(token.text),
         _ => null,
      };

      if (constant is null)
      {
         return operand();
      }

      take();
      return new ScriptNode("num", token) { ["value"] = vm.constant(constant), ["obj"] = token.text };
   }

   private string self_ref()
   {
      expect("self");
      expect("(");
      ScriptToken token = peek();
      string letter = name("a self switch letter (A-D)");

      if (letter is not ("A" or "B" or "C" or "D"))
      {
         throw error($"self switches are A, B, C and D, not {JsonText.repr(letter)}", token);
      }

      expect(")");
      return letter;
   }

   private bool at_text(int ahead = 0)
   {
      ScriptToken token = peek(ahead);
      return token.kind == TokenKind.Text || is_reference(token, "text") ||
             (token.text == "buffer" && peek(ahead + 1).text == "(");
   }

   private static bool is_reference(ScriptToken token, string space)
   {
      return token.kind == TokenKind.Reference && token.text.StartsWith(space + ":", StringComparison.Ordinal);
   }

   private ScriptNode text_ref()
   {
      ScriptToken token = peek();

      if (token.kind == TokenKind.Text)
      {
         return new ScriptNode("inline", token) { ["text"] = take().text };
      }

      if (is_reference(token, "text"))
      {
         return new ScriptNode("textkey", token) { ["ref"] = take().text };
      }

      if (!at_text())
      {
         throw error("expected a text: \"...\", text:key or buffer(N)");
      }

      take();
      expect("(");
      BigInteger index = number();
      expect(")");
      return new ScriptNode("textbuffer", token) { ["index"] = index };
   }

   private ScriptNode condition() => joined("||", "or", () => joined("&&", "and", single_condition));

   private ScriptNode joined(string symbol, string kind, Func<ScriptNode> part)
   {
      ScriptNode left = part();

      while (at(symbol))
      {
         ScriptToken token = take();
         left = new ScriptNode(kind, token) { ["a"] = left, ["b"] = part() };
      }

      return left;
   }

   private ScriptNode single_condition()
   {
      ScriptToken token = peek();

      if (accept("!"))
      {
         return new ScriptNode("not", token) { ["a"] = single_condition() };
      }

      if (accept("("))
      {
         ScriptNode inner = condition();
         expect(")");
         return inner;
      }

      if (at("flag"))
      {
         return new ScriptNode("flagc", token) { ["name"] = flag_ref() };
      }

      if (at("self") && peek(1).text == "(")
      {
         return new ScriptNode("selfc", token) { ["letter"] = self_ref() };
      }

      ScriptNode left = operand();
      ScriptToken compare = peek();

      if (!vm.words("Compare").Contains(compare.text))
      {
         throw error("expected a comparison (== != < <= > >=)");
      }

      take();
      return new ScriptNode("cmp", compare) { ["op"] = compare.text, ["a"] = left, ["b"] = operand() };
   }
}
