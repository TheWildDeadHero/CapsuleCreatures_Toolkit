using System.Numerics;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Scripts;

/// <summary>The statements every game has.</summary>
internal sealed partial class ScriptParser
{
   private const int DEFAULT_SCROLL_SPEED = 2;
   private const int CHANNELS = 3;

   private static readonly string[] assignments = ["=", "+=", "-=", "*=", "/=", "%=", "|=", "&="];
   private static readonly string[] route_flags = ["repeat", "skip", "nowait"];

   private List<ScriptNode> block()
   {
      List<ScriptNode> found = [];
      expect("{");

      while (!accept("}"))
      {
         found.Add(peek().kind != TokenKind.End ? statement() : throw error("missing '}'"));
      }

      return found;
   }

   private ScriptNode statement()
   {
      ScriptToken token = peek();

      if (token.kind == TokenKind.Name && peek(1).text == ":" && !vm.keywords.Contains(token.text))
      {
         take();
         take();
         return new ScriptNode("label", token) { ["name"] = token.text };
      }

      return (token.kind == TokenKind.Name ? keyword_statement(token) : null) ?? world_statement(token) ??
             item_statement(token) ?? game_statement(token) ?? named_statement(token) ?? port_statement(token) ??
             throw error($"expected a statement, found {token.shown}");
   }

   private ScriptNode bare(string kind, ScriptToken token)
   {
      take();
      end_statement();
      return new ScriptNode(kind, token);
   }

   /// <summary>A statement of one operand.</summary>
   private ScriptNode single(string kind, string part, ScriptToken token)
   {
      take();
      ScriptNode value = operand();
      end_statement();
      return new ScriptNode(kind, token) { [part] = value };
   }

   /// <summary>A statement that only stores a result.</summary>
   private ScriptNode stored(string kind, ScriptToken token)
   {
      take();
      string variable = result();
      end_statement();
      return new ScriptNode(kind, token) { ["name"] = variable };
   }

   private ScriptNode? keyword_statement(ScriptToken token)
   {
      switch (token.text)
      {
         case "goto":
            take();
            string label = name("a label");
            end_statement();
            return new ScriptNode("goto", token) { ["label"] = label };

         case "call":
            take();
            return call_statement(token);

         case "return" or "end" or "wait_button" or "close_msg":
            return bare(token.text, token);

         case "if":
            take();
            ScriptNode choice = new("if", token) { ["cond"] = condition(), ["then"] = block() };
            choice["other"] = accept("else") ? at("if") ? [statement()] : block() : null;
            return choice;

         case "while":
            take();
            return new ScriptNode("while", token) { ["cond"] = condition(), ["body"] = block() };

         case "switch":
            take();
            return switch_statement(token);

         case "set" or "clear":
            take();
            return set_statement(token);

         case "var" when peek(1).text == "(":
            return assignment(token);

         case "msg" or "msgbox":
            take();
            return message(token);

         case "yesno" or "wait_key":
            return stored(token.text, token);

         case "choice":
            take();
            return choice_statement(token);

         case "delay":
            return single("delay", "frames", token);

         case "native":
            take();
            ScriptNode native = new("native", token) { ["name"] = name("a native name") };
            expect("(");
            native["args"] = at(")") ? [] : separated(operand);
            expect(")");
            native["result"] = optional_result();
            end_statement();
            return native;

         case "when":
            ScriptNode variant = when_head();
            variant["body"] = block();
            variant["other"] = accept("else") ? block() : null;
            return variant;

         default:
            return null;
      }
   }

   private ScriptNode call_statement(ScriptToken token)
   {
      if (at("var") && peek(1).text == "(")
      {
         ScriptNode selector = new("varop", peek()) { ["name"] = var_ref() };
         expect("of");
         expect("[");
         List<string> targets = separated(() => name("a script name"));
         expect("]");
         end_statement();
         return new ScriptNode("calltable", token) { ["sel"] = selector, ["targets"] = targets };
      }

      ScriptNode found = new("call", token) { ["script"] = name("a script name") };
      found["loose"] = peek().kind == TokenKind.Name && accept("loose");
      end_statement();
      return found;
   }

   private ScriptNode switch_statement(ScriptToken token)
   {
      ScriptNode value = operand();
      List<ScriptNode> cases = [];
      List<ScriptNode>? other = null;
      expect("{");

      while (!accept("}"))
      {
         ScriptToken first = peek();

         if (accept("case"))
         {
            cases.Add(new ScriptNode("case", first) { ["values"] = separated(operand), ["body"] = block() });
         }
         else if (accept("default"))
         {
            other = other is null ? block() : throw error("a switch has one default");
         }
         else
         {
            throw error("expected 'case' or 'default'");
         }
      }

      return new ScriptNode("switch", token) { ["value"] = value, ["cases"] = cases, ["default"] = other };
   }

   private ScriptNode set_statement(ScriptToken token)
   {
      bool is_self = at("self");
      ScriptNode found = new(is_self ? "setself" : "setflag", token) { ["on"] = token.text == "set" };
      found[is_self ? "letter" : "name"] = is_self ? self_ref() : flag_ref();
      end_statement();
      return found;
   }

   private ScriptNode assignment(ScriptToken token)
   {
      string variable = var_ref();
      string symbol = peek().text;

      if (!assignments.Contains(symbol))
      {
         throw error("expected =, +=, -=, *=, /=, %=, |= or &=");
      }

      take();

      if (symbol == "=" && accept("random"))
      {
         expect("(");
         ScriptNode bound = operand();
         expect(")");
         end_statement();
         return new ScriptNode("random", token) { ["name"] = variable, ["bound"] = bound };
      }

      ScriptNode value = operand();
      end_statement();
      return new ScriptNode("assign", token) { ["name"] = variable, ["op"] = symbol, ["value"] = value };
   }

   private ScriptNode message(ScriptToken token)
   {
      bool is_box = token.text == "msgbox";
      string? kind = is_box && ScriptLanguage.MSGBOX_KINDS.Contains(peek().text) && at_text(1) ? take().text : null;
      ScriptNode found = new("msg", token) { ["text"] = text_ref(), ["box"] = is_box, ["kind"] = kind };
      found["flags"] = is_box ? 0 : message_flags();
      found["result"] = kind == "yesno" ? needed_result("msgbox yesno needs -> var(v)", token) : null;
      end_statement();
      return found;
   }

   private int message_flags()
   {
      int flags = 0;

      while (at_name(ScriptLanguage.MSG_FLAGS.Keys))
      {
         flags |= vm.constant(ScriptLanguage.MSG_FLAGS[take().text]);
      }

      return flags;
   }

   private ScriptNode choice_statement(ScriptToken token)
   {
      expect("[");
      ScriptNode found = new("choice", token) { ["options"] = separated(text_ref) };
      expect("]");
      found["cancel"] = accept("cancel") ? number() : null;
      found["name"] = result();
      end_statement();
      return found;
   }

   // -- the field -------------------------------------------------------------------------------------------------

   private ScriptNode? world_statement(ScriptToken token)
   {
      if (token.kind != TokenKind.Name)
      {
         return null;
      }

      switch (token.text)
      {
         case "move" or "face" or "hide" or "show":
            take();
            return object_statement(token);

         case "route":
            take();
            return route_statement(token);

         case "wait_moves":
            take();
            ScriptNode wait = new("wait_moves", token) { ["obj"] = at(";") ? null : object_ref() };
            end_statement();
            return wait;

         case "input_number":
            take();
            ScriptNode input = new("input_number", token) { ["digits"] = number(), ["name"] = result() };
            end_statement();
            return input;

         case "msg_pos":
            take();
            ScriptNode place = new("msg_pos", token) { ["pos"] = one_of(ScriptLanguage.MSG_POSITIONS) };
            end_statement();
            return place;

         case "warp":
            take();
            return warp_statement(token);

         case "place":
            take();
            ScriptNode placed = new("place", token)
            {
               ["obj"] = object_ref(), ["x"] = operand(), ["y"] = operand(), ["facing"] = optional_direction(),
            };
            end_statement();
            return placed;

         case "scroll":
            take();
            return scroll_statement(token);

         case "tint" or "flash" or "shake":
            take();
            return effect_statement(token);

         case "timer":
            take();
            bool starts = one_of(["start", "stop"]) == "start";
            ScriptNode timer = new("timer", token) { ["start"] = starts, ["seconds"] = starts ? operand() : null };
            end_statement();
            return timer;

         case "encounters":
            take();
            ScriptNode found = new("encounters", token);

            if (accept("roll"))
            {
               found["method"] = operand();
               found["result"] = result();
            }
            else
            {
               found["on"] = one_of(["on", "off"]) == "on";
            }

            end_statement();
            return found;

         default:
            return null;
      }
   }

   private string? optional_direction() => ScriptLanguage.DIRECTIONS.Contains(peek().text) ? take().text : null;

   private ScriptNode object_statement(ScriptToken token)
   {
      ScriptNode target = object_ref();
      ScriptNode found;

      switch (token.text)
      {
         case "move":
            found = new ScriptNode("move", token) { ["obj"] = target, ["dir"] = one_of(ScriptLanguage.DIRECTIONS) };
            found["steps"] = at(";") || at("checked") ? new ScriptNode("num", peek()) { ["value"] = 1 } : operand();
            bool is_checked = accept("checked");
            found["checked"] = is_checked;
            found["result"] = is_checked ? optional_result() : null;
            break;

         case "face":
            found = new ScriptNode("face", token)
            {
               ["obj"] = target, ["dir"] = one_of([.. ScriptLanguage.DIRECTIONS, .. ScriptLanguage.FACE_WORDS.Keys]),
            };
            break;

         default:
            found = new ScriptNode("showobj", token) { ["obj"] = target, ["on"] = token.text == "show" };
            break;
      }

      end_statement();
      return found;
   }

   private ScriptNode route_statement(ScriptToken token)
   {
      ScriptNode found = new("route", token) { ["obj"] = object_ref() };
      HashSet<string> flags = [];
      take_flags();

      if (peek().kind == TokenKind.Name)
      {
         found["movement"] = name("a movement name");
         found["steps"] = new List<IReadOnlyList<string>>();
         take_flags();
         end_statement();
      }
      else
      {
         found["steps"] = route_body();
         accept(";");
      }

      found["repeat"] = flags.Contains("repeat");
      found["skip"] = flags.Contains("skip");
      found["nowait"] = flags.Contains("nowait") || flags.Contains("repeat");
      return found;

      void take_flags()
      {
         while (route_flags.Contains(peek().text))
         {
            flags.Add(take().text);
         }
      }
   }

   private ScriptNode warp_statement(ScriptToken token)
   {
      IReadOnlyList<string> slots = vm.words("WarpSlot");

      if (at("to") && slots.Contains(peek(1).text))
      {
         take();
         ScriptNode slot = new("warp_to", token) { ["kind"] = take().text, ["transition"] = transition() };
         end_statement();
         return slot;
      }

      ScriptNode found = new("warp", token)
      {
         ["map"] = name("a map name"), ["x"] = operand(), ["y"] = operand(), ["facing"] = optional_direction(),
         ["transition"] = transition(),
      };
      found["nowait"] = peek().kind == TokenKind.Name && accept("nowait");
      end_statement();
      return found;
   }

   /// <summary>The transition named, or null for the default one.</summary>
   private string? transition() => vm.words("Transition").Contains(peek().text) ? take().text : null;

   private ScriptNode scroll_statement(ScriptToken token)
   {
      string direction = one_of([.. ScriptLanguage.DIRECTIONS, "back"]);
      ScriptNode found = new("scroll", token)
      {
         ["dir"] = direction,
         ["cells"] = direction == "back" ? new ScriptNode("num", token) { ["value"] = 0 } : operand(),
         ["speed"] = (BigInteger)DEFAULT_SCROLL_SPEED,
      };

      if (peek().text == "speed")
      {
         take();
         found["speed"] = number();
      }

      end_statement();
      return found;
   }

   private ScriptNode effect_statement(ScriptToken token)
   {
      ScriptNode found = new(token.text, token);

      switch (token.text)
      {
         case "shake":
            found["power"] = number();
            found["frames"] = number();
            break;

         case "flash":
            found["rgb"] = several(CHANNELS, number);
            found["frames"] = number();
            break;

         default:
            bool is_off = peek().text == "off";

            if (is_off)
            {
               take();
            }

            found["rgb"] = is_off ? new List<BigInteger> { 0, 0, 0 } : several(CHANNELS, number);
            found["strength"] = is_off ? BigInteger.Zero : number();
            found["frames"] = peek().kind == TokenKind.Number ? number() : BigInteger.Zero;
            break;
      }

      end_statement();
      return found;
   }

   // -- bag, boxes and records ------------------------------------------------------------------------------------

   private ScriptNode? item_statement(ScriptToken token)
   {
      if (token.kind != TokenKind.Name || peek(1).text != "(")
      {
         return null;
      }

      if (ScriptLanguage.ITEM_STATEMENTS.TryGetValue(token.text, out ItemStatement? entry))
      {
         take();
         expect("(");
         ScriptNode found = new("item_op", token)
         {
            ["kind"] = token.text, ["item"] = item(), ["count"] = new ScriptNode("num", token) { ["value"] = 1 },
         };

         if (entry.is_counted && accept(","))
         {
            found["count"] = operand();
         }

         expect(")");
         found["result"] = entry.needs_result ? needed_result($"{token.text} needs -> var(v)", token)
            : optional_result();
         end_statement();
         return found;
      }

      if (!ScriptLanguage.BOX_STATEMENTS.ContainsKey(token.text))
      {
         return null;
      }

      take();
      expect("(");
      ScriptNode box = new("box_op", token) { ["kind"] = token.text, ["at"] = operand() };
      expect(")");
      box["result"] = optional_result();
      end_statement();
      return box;
   }

   private ScriptNode item()
   {
      return peek().kind == TokenKind.Text
         ? new ScriptNode("item_name", peek()) { ["name"] = take().text }
         : operand();
   }

   private ScriptNode? named_statement(ScriptToken token)
   {
      if (token.kind != TokenKind.Name)
      {
         return null;
      }

      string after = peek(1).text;

      switch (token.text)
      {
         case "transform" when after == "(":
            take();
            expect("(");
            ScriptNode found = new("transform", token) { ["member"] = operand() };
            expect(")");
            found["name"] = needed_result("transform needs -> var(v)", token);
            end_statement();
            return found;

         case "count_boxed" or "open_boxes" when after == "->":
            ScriptNode query = stored("box_query", token);
            query["kind"] = token.text;
            return query;

         case "open_bag" or "time_of_day" when after == "->":
            return stored(token.text, token);

         case "shop" when peek(1).kind == TokenKind.Text:
            take();
            ScriptNode shop = new("shop", token) { ["shop"] = take().text };

            if (!accept("money"))
            {
               throw error("shop \"Name\" money var(v); names the variable it is paid from", token);
            }

            shop["name"] = var_ref();
            end_statement();
            return shop;

         case "role_get" or "role_set":
            take();
            return role_statement(token);

         case "vehicle":
            take();
            ScriptNode vehicle = new("vehicle", token);
            bool is_number = peek().kind == TokenKind.Number;
            vehicle[is_number ? "index" : "name"] = is_number ? number() : name("a vehicle class name or number");
            end_statement();
            return vehicle;

         default:
            return null;
      }
   }

   private void read_role(ScriptNode node)
   {
      bool is_number = peek().kind == TokenKind.Number;
      node[is_number ? "role" : "role_name"] = is_number ? number() : name("a role name or ID");
   }

   private ScriptNode role_statement(ScriptToken token)
   {
      bool is_get = token.text == "role_get";
      ScriptNode found = new(token.text, token);
      expect("(");
      found["slot"] = operand();
      expect(",");
      read_role(found);
      List<ScriptNode> rest = [];

      while (accept(","))
      {
         rest.Add(operand());
      }

      expect(")");
      int most = is_get ? 1 : 2;

      if (rest.Count > most || (!is_get && rest.Count == 0))
      {
         throw error(is_get ? "role_get takes (slot, role, element)"
                        : "role_set takes (slot, role, [element,] value)", token);
      }

      found["element"] = rest.Count == most ? rest[0] : new ScriptNode("num", token) { ["value"] = 0 };

      if (is_get)
      {
         if (vm.has_op("RoleBits") && accept("bits"))
         {
            found["first_bit"] = number();
            found["bit_count"] = number();
         }

         found["name"] = result();
      }
      else
      {
         found["value"] = rest[^1];
      }

      end_statement();
      return found;
   }
}
