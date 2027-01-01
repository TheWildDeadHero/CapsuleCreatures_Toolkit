using System.Runtime.CompilerServices;
using Jade.Core.Json;
using static Jade.Core.Compilers.Effects.EffectHooks;

namespace Jade.Core.Compilers.Effects;

/// <summary>Reads effect source into its syntax tree, whose nodes are JSON objects.</summary>
internal sealed partial class EffectParser
{
   /// <summary>The schema of a syntax tree.</summary>
   public const string SCHEMA = "capsule.effect-ast/1";

   private const int INPUT_TOKENS = 2;
   private const string COMMENT = "comment";
   private readonly string file;
   private readonly List<EffectToken> tokens;
   private int position;

   private EffectParser(string text, string file)
   {
      this.file = file;
      tokens = EffectLexer.tokens_of(text, file);
   }

   /// <summary>Where each node of the tree stands.</summary>
   private Dictionary<object, (int line, int column)> positions { get; } = new(ReferenceEqualityComparer.Instance);

   /// <summary>Reads a source.</summary>
   /// <exception cref="EffectError">It has a mistake.</exception>
   public static JsonObject parse(string text, string file = "") => parse_with_positions(text, file).tree;

   /// <summary>Reads a source and says where each node stands.</summary>
   /// <exception cref="EffectError">It has a mistake.</exception>
   public static (JsonObject tree, Dictionary<object, (int line, int column)> positions) parse_with_positions(
      string text, string file = "")
   {
      EffectParser parser = new(text, file);
      return (parser.whole_file(), parser.positions);
   }

   private JsonObject at(JsonObject node, EffectToken token)
   {
      positions[node] = (token.line, token.column);
      return node;
   }

   private EffectToken peek(int ahead = 0) => tokens[Math.Min(position + ahead, tokens.Count - 1)];

   private bool is_symbol(string text) => peek() is { kind: EffectTokenKind.Symbol } token && token.text == text;

   private bool is_word(string text) => peek() is { kind: EffectTokenKind.Name } token && token.text == text;

   private EffectError error(string message, EffectToken? token = null)
   {
      token ??= peek();
      return new EffectError(message, file, token.line, token.column);
   }

   private static string got(EffectToken token) => JsonText.repr(token.text.Length > 0 ? token.text : "the end");

   private void expect(string symbol)
   {
      if (!is_symbol(symbol))
      {
         throw error($"expected {JsonText.repr(symbol)}, got {got(peek())}");
      }

      position++;
   }

   /// <summary>Takes a name; one of a combination's creatures may have several parts.</summary>
   private string name(string what)
   {
      EffectToken token = peek();

      if (token.kind != EffectTokenKind.Name)
      {
         throw error($"expected {what}, got {got(token)}");
      }

      position++;

      if (token.text != EffectRefs.INPUT || !is_symbol(".") ||
          peek(1).kind is not (EffectTokenKind.Name or EffectTokenKind.Number))
      {
         return token.text;
      }

      EffectToken which = peek(1);
      position += INPUT_TOKENS;

      if (which.kind != EffectTokenKind.Name || !is_symbol(".") || peek(1).kind != EffectTokenKind.Name)
      {
         return $"{EffectRefs.INPUT}.{which.text}";
      }

      string role = peek(1).text;
      position += INPUT_TOKENS;
      return $"{EffectRefs.INPUT}.{which.text}.{role}";
   }

   private string name_or_text(string what)
   {
      EffectToken token = peek();

      if (token.kind is not (EffectTokenKind.Name or EffectTokenKind.Text))
      {
         throw error($"expected {what}, got {got(token)}");
      }

      position++;
      return token.text;
   }

   private JsonObject comment()
   {
      EffectToken token = tokens[position++];
      JsonObject node = new() { ["stmt"] = COMMENT, ["text"] = token.text };

      if (token.trailing)
      {
         node["trailing"] = true;
      }

      return at(node, token);
   }

   private JsonObject whole_file()
   {
      JsonArray items = [];

      while (peek().kind != EffectTokenKind.End)
      {
         if (peek().kind != EffectTokenKind.Comment)
         {
            items.Add(owner());
            continue;
         }

         int line = peek().line;
         JsonObject node = comment();

         if (!node.ContainsKey("trailing") && peek().kind != EffectTokenKind.End && peek().line > line + 1)
         {
            node["gap"] = true;
         }

         items.Add(node);
      }

      return new JsonObject { ["schema"] = SCHEMA, ["owners"] = items };
   }

   private JsonObject owner()
   {
      EffectToken start = peek();
      string kinds = string.Join(", ", OWNER_KINDS.Keys);
      string kind = name($"an owner kind ({kinds})");

      if (!OWNER_KINDS.ContainsKey(kind))
      {
         throw error($"unknown owner kind {JsonText.repr(kind)} ({kinds})", start);
      }

      EffectToken own_name = peek();

      if (own_name.kind != EffectTokenKind.Text)
      {
         throw error("expected the owner's name as a string");
      }

      position++;
      JsonObject node = new() { ["owner"] = new JsonObject { ["kind"] = kind, ["name"] = own_name.text } };
      JsonArray handlers = [];
      expect("{");

      while (!is_symbol("}"))
      {
         if (peek().kind == EffectTokenKind.End)
         {
            throw error("missing '}' at the end of the owner");
         }

         if (peek().kind == EffectTokenKind.Comment)
         {
            handlers.Add(comment());
         }
         else
         {
            member(node, handlers);
         }
      }

      expect("}");
      node["handlers"] = handlers;
      return at(node, start);
   }

   private void member(JsonObject owner, JsonArray handlers)
   {
      EffectToken start = peek();
      string word = name("on, point, sub, a phase, tags or announce");

      switch (word)
      {
         case "tags":
            owner["tags"] = tags(owner, start);
            return;

         case "announce":
            expect(";");
            owner["announce"] = true;
            return;

         case "sub":
            handlers.Add(at(new JsonObject { ["sub"] = name("a sub name"), ["body"] = block() }, start));
            return;
      }

      JsonObject node = handler_head(word, start);

      if (is_word("when"))
      {
         position++;
         node["when"] = expression();
      }

      node["body"] = block();
      handlers.Add(at(node, start));
   }

   private JsonArray tags(JsonObject owner, EffectToken start)
   {
      if (owner.ContainsKey("tags"))
      {
         throw error("tags are given twice", start);
      }

      expect("[");
      JsonArray tags = new([name_or_text("a tag")]);

      while (is_symbol(","))
      {
         position++;
         tags.Add(name_or_text("a tag"));
      }

      expect("]");
      expect(";");
      return tags;
   }

   private JsonObject handler_head(string word, EffectToken start)
   {
      if (word is not ("on" or "point"))
      {
         return MOVE_PHASES.Contains(word)
            ? new JsonObject { ["phase"] = word }
            : throw error($"unknown member {JsonText.repr(word)} (on, point, sub, {string.Join(", ", MOVE_PHASES)}, " +
                          "tags, announce)", start);
      }

      JsonObject node = new() { [word] = name(word == "on" ? "a hook name" : "a point name") };

      if (word == "on" && is_word(PER_FOE))
      {
         position++;
         node[PER_FOE] = true;
      }

      return node;
   }

   private JsonArray block()
   {
      expect("{");
      JsonArray statements = [];
      RuntimeHelpers.EnsureSufficientExecutionStack();

      while (!is_symbol("}"))
      {
         if (peek().kind == EffectTokenKind.End)
         {
            throw error("missing '}' at the end of a block");
         }

         statements.Add(statement());
      }

      expect("}");
      return statements;
   }
}
