using Jade.Core.Json;

namespace Jade.Core.Compilers.Effects;

/// <summary>Reads the statements of effect source.</summary>
internal sealed partial class EffectParser
{
   private JsonObject statement()
   {
      EffectToken start = peek();

      if (start.kind == EffectTokenKind.Comment)
      {
         return comment();
      }

      if (start.kind != EffectTokenKind.Name)
      {
         throw error($"expected a statement, got {JsonText.repr(start.text)}");
      }

      switch (start.text)
      {
         case "let":
            return at(let(), start);

         case "if":
            return if_statement();

         case "chance":
            return chance();

         case "repeat":
            return at(repeat(), start);

         case "for":
            return at(loop(), start);

         case "ask":
            return at(ask(), start);

         case "call":
            position++;
            JsonObject call = new() { ["stmt"] = "call", ["sub"] = name("a sub name") };
            expect(";");
            return at(call, start);

         case "yield" or "stop" or "fail" or "return":
            position++;
            expect(";");
            return at(new JsonObject { ["stmt"] = start.text }, start);
      }

      bool assigns = peek(1) is { kind: EffectTokenKind.Symbol, text: "=" or "+=" or "-=" or "." };
      return EffectActions.ALL.ContainsKey(start.text) && !assigns ? action() : assignment();
   }

   private JsonObject let()
   {
      position++;
      JsonObject node = new() { ["stmt"] = "let", ["name"] = name("a local name") };
      expect("=");
      node["value"] = expression();
      expect(";");
      return node;
   }

   private JsonObject repeat()
   {
      position++;
      JsonObject node = new() { ["stmt"] = "repeat", ["count"] = expression() };

      if (!is_word("max"))
      {
         throw error("repeat needs `max N` (its bound)");
      }

      position++;

      if (peek().kind != EffectTokenKind.Number)
      {
         throw error("repeat max takes a number");
      }

      node["max"] = EffectLexer.number_of(tokens[position++].text);
      node["body"] = block();
      return node;
   }

   private JsonObject loop()
   {
      position++;
      JsonObject node = new() { ["stmt"] = "for", ["var"] = name("a loop variable") };

      if (!is_word("in"))
      {
         throw error("expected `in`");
      }

      position++;
      node["set"] = name($"a battler set ({string.Join(", ", EffectRefs.BATTLER_SETS)})");
      expect("(");
      node["of"] = name("a subject");
      expect(")");
      node["body"] = block();
      return node;
   }

   private JsonObject ask()
   {
      position++;
      JsonObject node = new()
      {
         ["stmt"] = "ask", ["kind"] = name($"a request kind ({string.Join(", ", EffectActions.ASK_KINDS)})"),
         ["who"] = name("a subject"),
      };

      if (!is_word("into"))
      {
         throw error("expected `into NAME`");
      }

      position++;
      node["into"] = name("a local name");
      expect(";");
      return node;
   }

   private JsonObject if_statement()
   {
      EffectToken start = tokens[position++];
      JsonObject node = new() { ["stmt"] = "if", ["cond"] = expression(), ["then"] = block() };

      if (is_word("else"))
      {
         position++;
         node["else"] = is_word("if") ? new JsonArray([if_statement()]) : block();
      }

      return at(node, start);
   }

   private JsonObject chance()
   {
      EffectToken start = tokens[position++];

      if (expression() is not JsonObject odds || odds.text("op") != "/")
      {
         throw error("chance takes odds n/m", start);
      }

      JsonArray sides = odds.array("args")!;
      JsonObject node = new() { ["stmt"] = "chance", ["n"] = sides[0], ["m"] = sides[1], ["body"] = block() };

      if (is_word("else"))
      {
         position++;
         node["else"] = block();
      }

      return at(node, start);
   }

   private JsonObject assignment()
   {
      EffectToken start = peek();

      if (atom() is not JsonObject target || !(target.ContainsKey("ref") || target.ContainsKey("name")))
      {
         throw error("expected a statement", start);
      }

      EffectToken sign = peek();

      if (sign is not { kind: EffectTokenKind.Symbol, text: "=" or "+=" or "-=" })
      {
         throw error($"expected a statement (unknown word {JsonText.repr(start.text)})", start);
      }

      position++;
      JsonObject node = new()
      {
         ["stmt"] = "assign", ["target"] = target, ["op"] = sign.text, ["value"] = expression(),
      };
      expect(";");
      return at(node, start);
   }

   private JsonObject action()
   {
      EffectToken start = tokens[position++];
      JsonObject node = new() { ["stmt"] = start.text };
      IReadOnlyList<ActionPart> parts = EffectActions.ALL[start.text].parts;

      foreach (ActionPart part in parts)
      {
         read_part(node, part, start.text, parts[^1].choices ?? []);
      }

      expect(";");
      return at(node, start);
   }

   private void read_part(JsonObject node, ActionPart part, string word, IReadOnlyList<string> flags)
   {
      switch (part.kind)
      {
         case PartKind.Subject:
            node[part.field] = name("a subject");
            break;

         case PartKind.Side:
            node[part.field] = side(word);
            break;

         case PartKind.Id:
         case PartKind.OptionalId when !is_symbol(";"):
            node[part.field] = name_or_text($"a name from {part.list}");
            break;

         case PartKind.Expression:
         case PartKind.OptionalExpression when !is_symbol(";") && !flags.Any(is_word):
            node[part.field] = expression();
            break;

         case PartKind.Expressions:
            node[part.field] = expressions();
            break;

         case PartKind.Flags:
            read_flags(node, part, word);
            break;

         case PartKind.Mode:
            read_mode(node, part, word);
            break;

         case PartKind.ValueAfterWord when is_word(part.word):
            position++;
            node[part.field] = expression();
            break;

         case PartKind.SubjectAfterWord when is_word(part.word):
            position++;
            node[part.field] = name("a subject");
            break;

         case PartKind.IdAfterWord when is_word(part.word):
            position++;
            node[part.field] = name_or_text($"a name from {part.list}");
            break;
      }
   }

   private string side(string word)
   {
      if (!is_word("side"))
      {
         throw error($"{word} takes side(subject)");
      }

      position++;
      expect("(");
      string subject = name("a subject");
      expect(")");
      return subject;
   }

   private JsonArray expressions()
   {
      JsonArray values = new([expression()]);

      while (is_symbol(","))
      {
         position++;
         values.Add(expression());
      }

      return values;
   }

   private void read_flags(JsonObject node, ActionPart part, string word)
   {
      while (peek().kind == EffectTokenKind.Name && part.choices!.Contains(peek().text))
      {
         string flag = peek().text;

         if (!node.TryAdd(flag, true))
         {
            throw error($"{flag} is given twice");
         }

         position++;
      }

      if (word == "lock" && is_word("no_pp"))
      {
         throw error("lock's no_pp is `free` now (the locked action pays no cost)");
      }
   }

   private void read_mode(JsonObject node, ActionPart part, string word)
   {
      if (peek().kind == EffectTokenKind.Name && part.choices!.Contains(peek().text))
      {
         node[part.field] = tokens[position++].text;
         return;
      }

      node[part.field] = part.usual ?? throw error($"{word} takes one of {string.Join(", ", part.choices!)}");
   }
}
