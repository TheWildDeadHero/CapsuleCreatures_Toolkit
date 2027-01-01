using Jade.Core.Json;

namespace Jade.Core.Compilers.Scripts;

/// <summary>The statements about creatures, battles and the game's own systems.</summary>
internal sealed partial class ScriptParser
{
   private const int NAME_END_AHEAD = 2;
   private const int VAR_OPERAND_TOKENS = 4;
   private const int SHAKE_OPERANDS = 4;
   private const int PICTURE_OPERANDS = 3;

   /// <summary>The operands of the dex kinds that read the bestiary.</summary>
   private static readonly Dictionary<string, int> bestiary_kinds =
      new() { ["param"] = 2, ["area"] = 2, ["number"] = 2, ["tier"] = 3, ["shown"] = 2 };

   private static readonly string[] operand_nursery = ["deposit", "withdraw", "levels", "fee", "name"];
   private static readonly string[] waiting_nursery = ["pick", "name"];
   private static readonly string[] result_plots =
      ["pick", "stage", "crop", "yield", "item", "at", "watered", "changing"];

   /// <summary>Whether a value and then the statement's end (or a word of a list) follow the first word. These words
   /// are no keywords, so a script may use them as names.</summary>
   private bool value_follows(Func<string, bool> ends)
   {
      ScriptToken next = peek(1);
      return next.kind == TokenKind.Number || next.text == "var" ||
             (next.kind == TokenKind.Name && ends(peek(NAME_END_AHEAD).text));
   }

   private ScriptNode? game_statement(ScriptToken token)
   {
      if (token.kind != TokenKind.Name)
      {
         return null;
      }

      string next = peek(1).text;

      switch (token.text)
      {
         case "field_effect" when vm.words("FieldEffectOp").Contains(next):
            return field_effect(token);

         case "darkness" when value_follows(end => end == ";"):
            take();
            ScriptNode darkness = new("darkness", token) { ["level"] = operand(), ["fade"] = accept("fade") };
            end_statement();
            return darkness;

         case "map" when vm.words("MapViewOp").Contains(next):
            take();
            take();
            ScriptNode view = new("map_view", token) { ["kind"] = next, ["n"] = next == "layout" ? operand() : null };
            end_statement();
            return view;

         case "animation" when vm.words("AnimationOp").Contains(next):
            take();
            take();
            ScriptNode animation = new("animation", token)
            {
               ["kind"] = next, ["first"] = operand(), ["value"] = next == "arg" ? operand() : null,
            };
            end_statement();
            return animation;

         case "camera" when vm.words("CameraOp").Contains(next):
            take();
            take();
            List<ScriptNode> shake = next == "shake" ? several(SHAKE_OPERANDS, operand) : [];
            bool is_silent = shake.Count > 0 && accept("silent");
            end_statement();
            return new ScriptNode("camera", token) { ["kind"] = is_silent ? "shake silent" : next, ["shake"] = shake };

         case "clock" when vm.words("ClockOp").Contains(next):
            take();
            take();
            ScriptNode clock = new("clock", token) { ["kind"] = next, ["hours"] = next == "wait" ? operand() : null };
            clock["result"] = next != "reset" && (next != "events" || at("->")) ? result() : null;
            end_statement();
            return clock;

         case "dex" when vm.words("DexOp").Any(kind => kind.Split(' ')[0] == next):
            take();
            return dex_statement(token);

         case "save" when next == "->":
            ScriptNode save = stored("save", token);
            save["result"] = save.name;
            return save;

         case "boxes" when vm.words("BoxesOp").Any(words => words.Split(' ')[0] == next):
            take();
            take();
            ScriptNode boxes = new("boxes", token) { ["kind"] = next };

            if (next == "find")
            {
               expect("move");
               boxes["kind"] = "find move";
               boxes["move"] = operand();
            }

            boxes["result"] = result();
            end_statement();
            return boxes;

         case "plot":
            return plot_statement(token, next);

         case "picture" when vm.words("PictureOp").Contains(next):
            take();
            take();
            ScriptNode picture = new("picture", token)
            {
               ["kind"] = next, ["show"] = next == "show" ? several(PICTURE_OPERANDS, operand) : [],
            };
            end_statement();
            return picture;

         case "screen" when value_follows(end => end == ";"):
            return single("screen", "screen", token);

         case "flight" when vm.words("FlightOp").Contains(next):
            take();
            take();
            return flight_statement(token, next);

         case "escape" when next is ";" or "->" || vm.words("Transition").Contains(next):
            take();
            ScriptNode escape = new("escape", token)
            {
               ["transition"] = transition(), ["result"] = optional_result(),
            };
            end_statement();
            return escape;

         case "field_action" when vm.words("FieldActionOp").Contains(next):
            take();
            take();
            ScriptNode action = new("field_action", token)
            {
               ["kind"] = next, ["name"] = name("a field action name"),
               ["result"] = needed_result($"field_action {next} needs -> var(v)", token),
            };
            end_statement();
            return action;

         case "encounter" when vm.words("EncounterOp").Contains(next):
            take();
            take();
            return encounter_statement(token, next);

         case "party" when vm.words("PartyOp").Any(kind => kind.Split(' ')[0] == next):
            take();
            take();
            return party_statement(token, next);

         case "member" when value_follows(vm.words("MemberField").Contains):
            take();
            return member_statement(token);

         case "battle":
            return battle_statement(token, next);

         case "nursery" when vm.words("NurseryOp").Contains(next):
            take();
            take();
            return nursery_statement(token, next);

         case "contact" when vm.words("ContactOp").Contains(next):
            take();
            take();
            return contact_statement(token, next);

         case "combine" when vm.words("CombineOp").Contains(next):
            take();
            take();
            return combine_statement(token, next);

         default:
            return null;
      }
   }

   private ScriptNode field_effect(ScriptToken token)
   {
      take();
      string kind = take().text;
      ScriptNode found = new("field_effect", token)
      {
         ["kind"] = kind, ["name"] = name("a field effect name"), ["amount"] = kind == "start" ? operand() : null,
      };
      found["result"] = kind == "start" ? optional_result()
         : needed_result($"field_effect {kind} needs -> var(v)", token);
      end_statement();
      return found;
   }

   private ScriptNode member_statement(ScriptToken token)
   {
      IReadOnlyList<string> fields = vm.words("MemberField");
      ScriptNode slot = operand();
      ScriptToken field = take();

      if (!fields.Contains(field.text))
      {
         throw error($"member reads {string.Join(", ", fields)}, found {JsonText.repr(field.text)}", field);
      }

      ScriptNode found = new("member", token)
      {
         ["slot"] = slot, ["field"] = field.text, ["data"] = field.text == "data" ? operand() : null,
         ["result"] = result(),
      };
      end_statement();
      return found;
   }

   private ScriptNode? plot_statement(ScriptToken token, string next)
   {
      if (next == "at")
      {
         take();
         take();
         ScriptNode at_object = new("plot", token)
         {
            ["kind"] = next, ["plot"] = object_ref(), ["result"] = result(),
         };
         end_statement();
         return at_object;
      }

      string kind = peek(1 + (next == "var" ? VAR_OPERAND_TOKENS : 1)).text;

      if (kind == "at" || !vm.words("PlotOp").Contains(kind))
      {
         return null;
      }

      take();
      ScriptNode found = new("plot", token) { ["plot"] = operand(), ["kind"] = take().text };
      kind = found.text("kind")!;
      found["crop"] = kind == "plant" ? operand() : null;
      found["result"] = result_plots.Contains(kind) ? result() : null;
      end_statement();
      return found;
   }

   private ScriptNode flight_statement(ScriptToken token, string kind)
   {
      ScriptNode found = new("flight", token) { ["kind"] = kind };

      if (kind == "menu")
      {
         found["result"] = needed_result("flight menu needs -> var(v)", token);
      }
      else
      {
         found["point"] = name("a flight point name");
         found["transition"] = kind == "visit" ? transition() : null;
      }

      end_statement();
      return found;
   }

   private ScriptNode dex_statement(ScriptToken token)
   {
      string first = take().text;
      ScriptNode found = new("dex", token) { ["kind"] = first };

      if (bestiary_kinds.TryGetValue(first, out int count))
      {
         found["operands"] = several(count, dex_operand);
      }
      else
      {
         switch (first)
         {
            case "held":
               found["kind"] = $"held {dex_part("dex held: item or chance", ["item", "chance"])}";
               found["operands"] = new List<ScriptNode> { dex_operand(), operand() };
               break;

            case "raise":
               List<ScriptNode> operands = [dex_operand(), dex_operand()];
               operands.Add(at("->") || at(";") ? new ScriptNode("num", token) { ["value"] = 1 } : operand());
               found["operands"] = operands;
               found["result"] = optional_result();
               end_statement();
               return found;

            case "in":
               found["kind"] = $"in {dex_part("dex in: world, region, subregion", ScriptLanguage.LEVEL_WORDS)}";
               found["operands"] = new List<ScriptNode> { dex_operand(), operand() };
               break;

            case "research":
               found["kind"] = $"research {dex_part("dex research: points or level", ["points", "level"])}";
               found["operands"] = new List<ScriptNode> { dex_operand() };
               break;

            case "seen" or "caught" when accept("species"):
               found["kind"] = $"{first} species";
               found["species"] = operand();
               break;

            case "enable":
               expect("national");
               end_statement();
               found["kind"] = "enable national";
               return found;

            case "seen" or "caught" or "complete":
               found["regional"] = accept("regional");
               break;
         }
      }

      string kind = found.text("kind")!;

      if (!vm.words("DexOp").Contains(kind))
      {
         throw error($"dex: unknown kind {JsonText.repr(kind)}");
      }

      found["result"] = result();
      end_statement();
      return found;
   }

   private string dex_part(string message, IReadOnlyList<string> parts)
   {
      string part = take().text;
      return parts.Contains(part) ? part : throw error($"{message}, got {JsonText.repr(part)}");
   }

   private ScriptNode dex_operand()
   {
      return peek().kind == TokenKind.Text
         ? new ScriptNode("bestiary_name", peek()) { ["name"] = take().text }
         : operand();
   }

   private ScriptNode party_statement(ScriptToken token, string first)
   {
      string kind = first;
      IReadOnlyList<string> kinds = vm.words("PartyOp");

      if (kind == "count" && accept("alive"))
      {
         kind = "count alive";
      }
      else if (kind == "has")
      {
         expect("type");
         kind = "has type";
      }
      else if (!kinds.Contains(kind))
      {
         throw error($"party takes {string.Join(", ", kinds)}, found {JsonText.repr(kind)}", token);
      }

      ScriptNode found = new("party", token) { ["hatched"] = kind == "count" && accept("hatched") };

      switch (kind)
      {
         case "count alive":
            found["given"] = accept("except") ? operand() : null;
            break;

         case "has type":
            found["given"] = operand();
            break;

         case "find" when accept("species"):
            kind = "find species";
            found["given"] = operand();
            break;

         case "find":
            expect("move");
            found["move"] = operand();
            break;

         case "give" when accept("egg"):
            kind = "give egg";
            found["given"] = operand();
            break;

         case "give":
            found["given"] = operand();
            found["level"] = operand();
            found["item"] = accept("item") ? operand() : null;
            break;

         case "forget":
            found["given"] = operand();
            found["move"] = operand();
            break;
      }

      found["kind"] = kind;

      if (kind is not ("heal" or "stash" or "restore" or "forget"))
      {
         found["result"] = result();
         found["species"] = kind == "find" && accept("species") ? var_ref() : null;
      }

      end_statement();
      return found;
   }

   private ScriptNode? battle_statement(ScriptToken token, string next)
   {
      bool is_query = next == "rematch" && peek(NAME_END_AHEAD).text is "due" or "ready";

      if (next is "prepare" or "outcome" || is_query)
      {
         take();
         string setup = take().text;
         ScriptNode found = new("battle_setup", token) { ["flags"] = 0 };

         if (setup == "prepare")
         {
            List<ScriptNode> given = [operand(), operand()];

            if (accept("item"))
            {
               given.Add(operand());
            }

            found["flags"] = accept("event") ? vm.constant("kPrepareEvent") : 0;
            found["args"] = given;
         }
         else
         {
            setup = is_query ? $"rematch {take().text}" : setup;
            found["result"] = result();
         }

         found["kind"] = setup;
         end_statement();
         return found;
      }

      if (!vm.words("BattleKind").Contains(next))
      {
         return null;
      }

      take();
      take();
      List<ScriptNode> arguments = next switch
      {
         "unowned" => [operand(), operand()],
         "scripted" => [operand()],
         _ => [],
      };

      if (next == "unowned" && !at("->") && !at(";"))
      {
         arguments.Add(operand());
      }

      ScriptNode battle = new("battle", token)
      {
         ["kind"] = next, ["args"] = arguments, ["result"] = optional_result(),
      };
      end_statement();
      return battle;
   }

   private ScriptNode nursery_statement(ScriptToken token, string kind)
   {
      ScriptNode found = new("nursery", token)
      {
         ["kind"] = kind, ["arg"] = operand_nursery.Contains(kind) ? operand() : null,
      };
      found["where"] = !waiting_nursery.Contains(kind) && accept("in") ? name("a nursery name") : null;
      found["money"] = kind == "withdraw" && accept("pay") ? var_ref() : null;
      found["result"] = needed_result($"nursery {kind} needs -> var(v)", token);
      end_statement();
      return found;
   }

   private ScriptNode contact_statement(ScriptToken token, string kind)
   {
      bool is_method = ScriptLanguage.CONTACT_METHOD_KINDS.Contains(kind);
      ScriptNode found = new("contact", token)
      {
         ["kind"] = kind, ["name"] = name(is_method ? "a call method name" : "a contact list name"),
         ["args"] = several(ScriptLanguage.CONTACT_OPERANDS.GetValueOrDefault(kind), operand),
      };

      if (kind == "role")
      {
         read_role(found);
      }

      found["money"] = kind == "call" && accept("pay") ? var_ref() : null;
      found["result"] = needed_result($"contact {kind} needs -> var(v)", token);
      end_statement();
      return found;
   }

   private ScriptNode combine_statement(ScriptToken token, string kind)
   {
      ScriptNode found = new("combine", token) { ["kind"] = kind, ["name"] = name("a combination method name") };

      if (kind != "open")
      {
         expect("(");
         found["members"] = separated(combine_input);
         expect(")");

         if (kind is "run" or "fee" or "option" && accept("at"))
         {
            found["chosen"] = operand();
         }
         else if (kind == "option")
         {
            throw error("combine option needs at <n> (which of its results, from 1)", token);
         }
      }

      found["result"] = needed_result($"combine {kind} needs -> var(v)", token);
      end_statement();
      return found;
   }

   private ScriptNode combine_input()
   {
      // Else "box" is a constant of that name.
      if (at("box") && peek(1).text is not ("," or ")"))
      {
         return new ScriptNode("box_slot", take()) { ["slot"] = operand() };
      }

      return item();
   }

   private ScriptNode encounter_statement(ScriptToken token, string kind)
   {
      ScriptNode found = new("encounter", token) { ["kind"] = kind };

      switch (kind)
      {
         case "set":
            read_encounter(found);
            break;

         case "select":
            ScriptToken side = peek();
            bool is_letter = side.text is "a" or "b" or "c";
            found["side"] = is_letter
               ? new ScriptNode("num", take()) { ["value"] = vm.constant(ScriptLanguage.ENCOUNTER_SIDES[side.text]) }
               : operand();
            break;

         case "get":
            string field = one_of(vm.words("EncounterField"));
            found["field"] = field;
            found["result"] = needed_result($"encounter get {field} needs -> var(v)", token);
            break;

         case "text":
            found["which"] = one_of(ScriptLanguage.ENCOUNTER_TEXTS.Keys);
            found["flags"] = message_flags();
            break;

         case "next":
            found["result"] = optional_result();
            break;
      }

      end_statement();
      return found;
   }

   private void read_encounter(ScriptNode found)
   {
      OrderedDictionary<string, ScriptNode> texts = [];
      HashSet<string> bits = [];
      found["side"] = one_of(ScriptLanguage.ENCOUNTER_SIDES.Keys);
      found["party"] = operand();
      found["obj"] = object_ref();
      found["texts"] = texts;
      found["bits"] = bits;
      found["mode"] = 0;

      while (!at(";"))
      {
         ScriptToken word = peek();

         if (accept("beaten"))
         {
            found["beaten"] = flag_ref();
         }
         else if (ScriptLanguage.ENCOUNTER_TEXTS.ContainsKey(word.text))
         {
            take();
            texts[word.text] = text_ref();
         }
         else if (accept("after") || accept("then"))
         {
            found[word.text] = name("a script name");
         }
         else if (accept("mode"))
         {
            found["mode"] = number();
         }
         else if (ScriptLanguage.ENCOUNTER_BITS.ContainsKey(word.text))
         {
            bits.Add(take().text);
         }
         else
         {
            IEnumerable<string> words = ["beaten", .. ScriptLanguage.ENCOUNTER_TEXTS.Keys, "after", "then", "mode",
                                         .. ScriptLanguage.ENCOUNTER_BITS.Keys];
            throw error($"encounter set: expected {string.Join(", ", words)}, found {JsonText.repr(word.text)}", word);
         }
      }
   }
}
