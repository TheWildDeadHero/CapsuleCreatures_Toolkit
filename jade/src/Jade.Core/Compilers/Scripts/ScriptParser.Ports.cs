using System.Numerics;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Scripts;

/// <summary>The statements whose words are no keywords: doors, weather, props, menus, sounds, ...</summary>
internal sealed partial class ScriptParser
{
   private const int SET_METATILES_OPERANDS = 3;
   private const int FLICKER_OPERANDS = 7;

   private static readonly string[] menu_numbers = ["default", "columns", "rows", "delay", "cancel"];

   private ScriptNode? port_statement(ScriptToken token)
   {
      if (token.kind != TokenKind.Name || !ScriptLanguage.PORT_WORDS.Contains(token.text) ||
          peek(1).text is ":" or "(")
      {
         return null;
      }

      ScriptNode found = new(token.text, token);
      take();

      switch (token.text)
      {
         case "lock" or "release":
            found["all"] = peek().kind == TokenKind.Name && accept("all");
            break;

         case "wait_msg" or "wait_state":
            break;

         case "remove":
            found["obj"] = object_ref();
            break;

         case "visible":
            found["obj"] = object_ref();
            found["on"] = one_of(["on", "off"]) == "on";
            break;

         case "set_template":
            found["obj"] = object_ref();
            string template = one_of(vm.words("TemplateOp"));
            found["kind"] = template;
            found["a"] = template is "pos" or "movement" ? operand() : null;
            found["b"] = template == "pos" ? operand() : null;
            break;

         case "door":
            string door = one_of(vm.words("DoorOp"));
            found["kind"] = door;
            found["x"] = door != "wait" ? operand() : null;
            found["y"] = door != "wait" ? operand() : null;
            break;

         case "weather":
            string weather = one_of(vm.words("WeatherOp"));
            found["kind"] = weather;
            found["value"] = weather == "set" ? operand() : null;
            break;

         case "fade":
            read_fade(found);
            break;

         case "set_metatile":
            foreach (string part in new[] { "x", "y", "id", "solid" })
            {
               found[part] = operand();
            }

            break;

         case "set_metatiles":
            found["args"] = several(SET_METATILES_OPERANDS, operand);
            break;

         case "flicker_metatile":
            found["args"] = several(FLICKER_OPERANDS, operand);
            break;

         case "respawn":
            found["value"] = operand();
            break;

         case "prop":
            read_prop(found);
            break;

         case "counter":
            read_counter(found);
            break;

         case "stat" when vm.has_op("StatGet") && accept("get"):
            ScriptToken read = take();
            ScriptNode query = new("stat_get", token)
            {
               ["stat"] = read.kind == TokenKind.Name ? read.text : throw error(
                  $"stat get: expected a game statistic's name, found {read.shown}"),
               ["result"] = result(),
            };
            end_statement();
            return query;

         case "stat":
            expect("add");
            ScriptToken stat = take();
            found["stat"] = stat.kind == TokenKind.Name ? stat.text : throw error(
               $"stat add: expected a game statistic's name, found {stat.shown}");
            found["amount"] = at(";") ? null : operand();
            break;

         case "name":
            return name_statement(token);

         case "menu":
            return menu_statement(token);

         case "order":
            found["obj"] = object_ref();
            found["order"] = accept("reset") ? null : byte_number(
               byte.MaxValue, shown => $"order: the order must be 0-255 or reset, not {shown}");
            break;

         case "override":
            found["kind"] = one_of(ScriptLanguage.OVERRIDE_KINDS);
            found["set"] = name("an override set's name");
            break;

         case "set_warp":
            found["kind"] = one_of(vm.words("WarpSlot"));
            found["map"] = name("a map name");
            found["x"] = operand();
            found["y"] = operand();
            break;

         case "sound":
            read_sound(found);
            break;

         case "wait_sound":
            found["kind"] = one_of(vm.words("SoundWait"));
            break;

         default:
            found = new ScriptNode("mart_open", token) { ["name"] = name("a mart name") };
            found["kind"] = peek().kind == TokenKind.Number ? number() : BigInteger.Zero;
            break;
      }

      end_statement();
      return found;
   }

   /// <summary>A number from 0 to a highest one.</summary>
   private int byte_number(int highest, Func<string, string> message)
   {
      ScriptToken token = peek();
      BigInteger value = number();
      return value >= 0 && value <= highest ? (int)value : throw error(message(token.text));
   }

   private void read_fade(ScriptNode found)
   {
      found["kind"] = one_of(vm.words("FadeOp"));
      found["speed"] = BigInteger.Zero;
      found["swap"] = false;

      while (peek().text is "speed" or "swap")
      {
         if (take().text == "speed")
         {
            found["speed"] = number();
         }
         else
         {
            found["swap"] = true;
         }
      }
   }

   private void read_prop(ScriptNode found)
   {
      string kind = one_of(vm.words("PropOp"));
      found["kind"] = kind;
      found["id"] = byte_number(byte.MaxValue, shown => $"prop: its number must be 0-255, not {shown}");

      if (kind == "place")
      {
         ScriptToken sprite = take();
         found["sprite"] = is_reference(sprite, "sprite") ? sprite.text : throw error(
            $"prop place: expected a sprite:NAME, found {sprite.shown}");
         found["x"] = operand();
         found["y"] = operand();
         found["elevation"] = byte_number(byte.MaxValue,
                                          shown => $"prop place: its level must be 0-255, not {shown}");
      }

      found["facing"] = kind != "remove" ? one_of(ScriptLanguage.DIRECTIONS) : null;
   }

   private void read_counter(ScriptNode found)
   {
      string kind = one_of(vm.words("CounterOp"));
      found["kind"] = kind;
      found["box"] = name("a counter box's name");

      if (kind == "show")
      {
         expect("at");
         (found["x"], found["y"]) = cell(byte.MaxValue, shown => $"counter show: cells 0-255, not {shown}");
      }
   }

   private (int x, int y) cell(int highest, Func<string, string> message)
   {
      ScriptToken first = peek();
      BigInteger x = number();
      ScriptToken second = peek();
      BigInteger y = number();
      return x >= 0 && x <= highest && y >= 0 && y <= highest
         ? ((int)x, (int)y)
         : throw error(message($"{first.text} {second.text}"));
   }

   private void read_sound(ScriptNode found)
   {
      IReadOnlyList<(string word, object? value)> kinds = vm.with_values("SoundOp", "operands");
      string kind = one_of(kinds.Select(k => k.word));
      List<ScriptNode> arguments = [];

      for (long i = 0; i < (long)kinds.First(k => k.word == kind).value!; i++)
      {
         if (!at(";"))
         {
            arguments.Add(operand());
         }
      }

      found["kind"] = kind;
      found["args"] = arguments;
   }

   private ScriptNode name_statement(ScriptToken token)
   {
      ScriptToken slot = take();

      if (slot.kind is not (TokenKind.Reference or TokenKind.Name))
      {
         throw error($"name: expected a name placeholder, found {slot.shown}");
      }

      expect("=");
      ScriptNode found = new("name_set", token) { ["slot"] = slot.text };

      if (at_text())
      {
         found["source"] = "text";
         found["text"] = text_ref();
      }
      else if (is_reference(peek(), "list"))
      {
         found["source"] = "list";
         found["list"] = take().text;
         found["index"] = operand();
      }
      else if (accept("number"))
      {
         found["source"] = "number";
         found["value"] = operand();
      }
      else
      {
         ScriptToken kind = take();
         found["source"] = "kind";
         found["kind"] = kind.kind == TokenKind.Name ? kind.text : throw error(
            $"name: expected a name kind, number, text:KEY or list:NAME, found {kind.shown}");
         found["id"] = operand();
         found["count"] = accept("count") ? operand() : null;
      }

      end_statement();
      return found;
   }

   private ScriptNode menu_statement(ScriptToken token)
   {
      const int LAST_CELL = byte.MaxValue - 1;
      ScriptToken list = take();

      if (!is_reference(list, "list"))
      {
         throw error($"menu: expected a list:NAME, found {list.shown}");
      }

      int no_delay = vm.constant("kMenuStyleDelay");
      int flags = 0;
      ScriptNode found = new("menu", token)
      {
         ["list"] = list.text, ["default"] = 0, ["columns"] = 1, ["rows"] = 0, ["delay"] = no_delay, ["back"] = true,
      };

      while (!at("->"))
      {
         string word = at_name([.. menu_numbers, "at", "fadewait", "wide", "noback", "show", "anchor", "style"])
            ? take().text
            : throw error($"menu: unknown field {peek().shown}");

         switch (word)
         {
            case "at":
               (found["x"], found["y"]) = cell(LAST_CELL, shown => $"menu: at needs cells 0-254, not {shown}");
               break;

            case "fadewait":
               flags |= vm.constant("kMenuFadeWait");
               break;

            case "wide":
               flags |= vm.constant("kMenuWidthAll");
               break;

            case "noback":
               found["back"] = false;
               break;

            case "show":
               found["show"] = operand();
               break;

            case "anchor":
               expect("end");
               flags |= vm.constant("kMenuAnchorEnd");
               break;

            case "style":
               ScriptToken style = take();
               found["style"] = is_reference(style, "text_box") ? style.text : throw error(
                  $"menu: style needs a text_box:NAME, found {style.shown}");
               break;

            default:
               int highest = word == "delay" ? no_delay - 1 : byte.MaxValue;
               found[word] = byte_number(highest, shown => $"menu: {word} must be 0-{highest}, not {shown}");
               break;
         }
      }

      found["flags"] = flags;
      found["name"] = result();
      end_statement();

      if (found.integer("columns") < 1)
      {
         throw error("menu: columns must be 1 or more");
      }

      return (flags & vm.constant("kMenuAnchorEnd")) == 0 || found.has("x")
         ? found
         : throw error("menu: anchor end needs at x y (the bottom-right cell)");
   }
}
