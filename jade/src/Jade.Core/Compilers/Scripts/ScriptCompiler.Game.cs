using System.Numerics;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Scripts;

/// <summary>This file holds the bag, the party and the other statements about the game's own data.</summary>
internal sealed partial class ScriptCompiler
{
   private const int MAX_MEMBERS = 8;
   private const int COMBINE_ITEMS = 0x80;
   private const int COMBINE_AT = 0x40;
   private const int COMBINE_BOXES = 0x20;

   /// <summary>Bits of the widest role, and the most one statement reads.</summary>
   private const int MAX_ROLE_WIDTH = 32;
   private const int MAX_ROLE_BITS = 31;
   private const int NAMED_NURSERY = 0x80;
   private const int UNOWNED_OPERANDS = 3;

   private static readonly Dictionary<string, string?[]> dex_spaces = new()
   {
      ["param"] = ["entries", "params"], ["area"] = ["entries", "areas"], ["number"] = ["dexes", "entries"],
      ["tier"] = ["entries", "areas", null], ["shown"] = ["entries", "subjects"], ["held item"] = ["entries", null],
      ["held chance"] = ["entries", null], ["raise"] = ["entries", "save_params", null],
      ["research points"] = ["entries"], ["research level"] = ["entries"], ["in subregion"] = ["entries", null],
      ["in region"] = ["entries", null], ["in world"] = ["entries", null],
   };

   private static readonly Dictionary<string, string> space_words = new()
   {
      ["entries"] = "entry", ["params"] = "parameter", ["areas"] = "area", ["dexes"] = "dex",
      ["subjects"] = "parameter or function", ["save_params"] = "save parameter",
   };

   private ScriptField field_names => inputs.world?.field ?? new ScriptField { darkest = ScriptLanguage.MAX_DARKNESS };

   // -- the party, the bag and the boxes --------------------------------------------------------------------------

   private bool emit_creatures(ScriptEmitter to, ScriptNode node, ScriptCode script)
   {
      switch (node.kind)
      {
         case "party":
            emit_party(to, node);
            return true;

         case "member":
            to.op("Member");
            to.u8(vm.word("MemberField", node.text("field")!));
            emit_result(to, node);
            emit_parts(to, node, "slot", "data");
            return true;

         case "item_op":
            emit_item_statement(to, node);
            return true;

         case "box_op":
            to.op(ScriptLanguage.BOX_STATEMENTS[node.text("kind")!]);
            emit_result(to, node);
            emit_parts(to, node, "at");
            return true;

         case "box_query":
            to.op(ScriptLanguage.BOX_QUERIES[node.text("kind")!]);
            emit_result(to, node, "name");
            script.waits |= node.text("kind") == "open_boxes";
            return true;

         case "transform":
            to.op("Transform");
            emit_result(to, node, "name");
            emit_parts(to, node, "member");
            script.waits = true;
            return true;

         case "open_bag" or "time_of_day":
            to.op(node.kind == "open_bag" ? "BagOpen" : "TimeOfDay");
            emit_result(to, node, "name");
            script.waits |= node.kind == "open_bag";
            return true;

         case "shop":
            int shop = game_name(node, node.text("shop")!, game.battle?.shops, known =>
               known is null ? "shop: shop names need the manifest's battle"
                  : $"shop: {JsonText.repr(node.text("shop"))} is not a shop of the battle manifest " +
                    $"({listed(known, "none")})");
            to.op("Shop");
            to.u8(shop);
            emit_result(to, node, "name");
            script.waits = true;
            return true;

         case "role_get" or "role_set":
            emit_role(to, node);
            return true;

         default:
            return false;
      }
   }

   /// <summary>The number of a name of the game's data; 0 with a message when there is none.</summary>
   private int game_name(ScriptNode node, string name, IReadOnlyList<string>? known,
                         Func<IReadOnlyList<string>?, string> message)
   {
      int index = ScriptVmTable.index_of(known ?? [], name);

      if (index < 0)
      {
         error(message(known), node);
      }

      return Math.Max(index, 0);
   }

   private void emit_party(ScriptEmitter to, ScriptNode node)
   {
      string kind = node.text("kind")!;
      to.op("Party");
      to.u8(vm.word("PartyOp", kind));

      if (kind == "count")
      {
         to.u8(node.on("hatched") ? 1 : 0);
      }

      if (node.has("result"))
      {
         emit_result(to, node);
      }

      switch (kind)
      {
         case "find":
            emit_result(to, node, "species");
            emit_parts(to, node, "move");
            break;

         case "forget":
            emit_parts(to, node, "given", "move");
            break;

         case "give":
            emit_parts(to, node, "given", "level");
            emit_operand(to, node.node("item") ?? ScriptNode.number_at(node, 0));
            break;

         case "count alive":
            emit_operand(to, node.node("given") ?? ScriptNode.number_at(node, vm.constant("kNoMember")));
            break;

         default:
            emit_parts(to, node, "given");
            break;
      }
   }

   private void emit_item_statement(ScriptEmitter to, ScriptNode node)
   {
      string kind = node.text("kind")!;
      ItemStatement entry = ScriptLanguage.ITEM_STATEMENTS[kind];
      ScriptNode count = node.node("count")!;
      to.op(entry.op);

      if (entry.query is string query)
      {
         to.u8(vm.word("ItemQueryOp", query));
      }

      emit_result(to, node);
      emit_item(to, node.node("item")!, node);

      if (!entry.is_counted)
      {
         return;
      }

      int least = entry.query is null ? 1 : 0;

      if (value(count) is BigInteger number && (number < least || number > ushort.MaxValue))
      {
         error($"{kind}: {number} items ({least}-{ushort.MaxValue})", node);
      }

      emit_operand(to, count);
   }

   private void emit_item(ScriptEmitter to, ScriptNode item, ScriptNode node)
   {
      if (item.kind != "item_name")
      {
         emit_operand(to, item);
         return;
      }

      string kind = node.text("kind")!;
      IReadOnlyList<string>? items = game.battle?.items;
      int index = game_name(node, item.name, items, known =>
         known is null ? $"{kind}: item names need the manifest's battle (or give an id)"
            : $"{kind}: {JsonText.repr(item.name)} is not an item of the battle manifest");

      // Items count from 1; 0 is no item.
      bool is_known = items?.Contains(item.name) == true;
      emit_operand(to, ScriptNode.number_at(node, is_known ? index + 1 : 0));
   }

   private void emit_role(ScriptEmitter to, ScriptNode node)
   {
      bool is_get = node.kind == "role_get";
      (int id, RecordRole? role) = role_of(node);
      ScriptNode slot = node.node("slot")!;
      ScriptNode element = node.node("element")!;
      int party = game.layout.party_size;
      int count = role?.count ?? byte.MaxValue + 1;
      BigInteger highest = role is null ? ScriptLanguage.MAX_VAR_VALUE
         : BigInteger.Min((BigInteger.One << role.width) - 1, ScriptLanguage.MAX_VAR_VALUE);

      if (value(slot) is BigInteger place && (place < 0 || place >= party))
      {
         error($"{node.kind}: party slot {place} does not exist (0-{party - 1})", node);
      }

      if (value(element) is BigInteger index && (index < 0 || index >= count))
      {
         error($"{node.kind}: element {index} does not exist (0-{count - 1})", node);
      }

      if (node.has("bit_count"))
      {
         emit_role_bits(to, node, id, role?.width ?? MAX_ROLE_WIDTH);
         return;
      }

      if (is_get)
      {
         int variable = variable_id(node.name, node);
         check_span(node.name, node, 0, highest,
                    role is null ? "role_get" : $"role_get of a {role.width}-bit role");
         to.op("RoleGet");
         to.u16(variable);
      }
      else
      {
         if (value(node.node("value")!) is BigInteger number && (number < 0 || number > highest))
         {
            error($"role_set: {number} does not fit the role (0-{highest})", node);
         }

         to.op("RoleSet");
      }

      emit_operand(to, slot);
      to.u8(id);
      emit_parts(to, node, "element", "value");
   }

   /// <summary>Reads some of a role's bits: a variable is signed, so the widest role takes two reads.</summary>
   private void emit_role_bits(ScriptEmitter to, ScriptNode node, int id, int width)
   {
      BigInteger first = node.number("first_bit");
      BigInteger count = node.number("bit_count");

      if (count < 1 || count > MAX_ROLE_BITS || first < 0 || first > width - count)
      {
         error($"role_get: bits {first} {count} do not fit the role ({width} bits, at most {MAX_ROLE_BITS} at once)",
               node);
         return;
      }

      int variable = variable_id(node.name, node);
      check_span(node.name, node, 0, (BigInteger.One << (int)count) - 1, $"role_get of {count} bits");
      to.op("RoleBits");
      to.u16(variable);
      emit_parts(to, node, "slot");
      to.u8(id);
      emit_parts(to, node, "element");
      to.u8(first);
      to.u8(count);
   }

   private (int id, RecordRole? role) role_of(ScriptNode node)
   {
      IReadOnlyDictionary<string, RecordRole> roles = game.layout.roles;
      BigInteger id;

      if (node.text("role_name") is string name)
      {
         if (roles.TryGetValue(name, out RecordRole? named))
         {
            return (named.id, named);
         }

         if (!constants.TryGetValue(name, out ScriptNode? constant))
         {
            error($"{node.kind}: {JsonText.repr(name)} is not a record role ({string.Join(", ", roles.Keys)})", node);
            return (0, null);
         }

         id = constant.number("value");
      }
      else
      {
         id = node.number("role");
      }

      if (roles.Values.FirstOrDefault(role => role.id == id) is RecordRole numbered)
      {
         return (numbered.id, numbered);
      }

      // Without the game's battle, the roles of its own cannot be known.
      if (game.battle is null && id >= RecordLayout.FIRST_CUSTOM &&
          id < RecordLayout.FIRST_CUSTOM + RecordLayout.MAX_CUSTOM)
      {
         return ((int)id, null);
      }

      error($"{node.kind}: role {id} is not a record role of the layout", node);
      return (0, null);
   }

   // -- the game's own data ---------------------------------------------------------------------------------------

   private bool emit_game(ScriptEmitter to, ScriptNode node, ScriptCode script)
   {
      string kind = node.text("kind") ?? "";

      switch (node.kind)
      {
         case "field_effect":
            emit_field_effect(to, node, kind);
            return true;

         case "darkness":
            if (value(node.node("level")!) is BigInteger level && (level < 0 || level > field_names.darkest))
            {
               error($"darkness: level {level} (0 lit to {field_names.darkest}, the world's darkest)", node);
            }

            to.op(node.on("fade") ? "DarknessFade" : "Darkness");
            emit_parts(to, node, "level");
            return true;

         case "map_view":
            to.op("MapView");
            to.u8(vm.word("MapViewOp", kind));
            emit_parts(to, node, "n");
            return true;

         case "animation":
            to.op("Animation");
            to.u8(vm.word("AnimationOp", kind));
            emit_parts(to, node, "first", "value");
            return true;

         case "camera":
            to.op("Camera");
            to.u8(vm.word("CameraOp", kind));
            emit_operands(to, node.nodes("shake"));
            return true;

         case "clock":
            to.op("Clock");
            to.u8(vm.word("ClockOp", kind));

            if (kind == "events")
            {
               to.u8(node.has("result") ? 1 : 0);
            }

            emit_present_result(to, node);
            emit_parts(to, node, "hours");
            return true;

         case "save":
            to.op("Save");
            emit_result(to, node);
            return true;

         case "dex":
            emit_dex(to, node, kind);
            return true;

         case "boxes":
            to.op("Boxes");
            to.u8(vm.word("BoxesOp", kind));
            emit_result(to, node);
            emit_parts(to, node, "move");
            return true;

         case "plot":
            to.op("Plot");
            to.u8(vm.word("PlotOp", kind));
            emit_present_result(to, node);
            ScriptNode plot = node.node("plot")!;
            emit_operand(to, kind == "at" ? plot : plot_operand(plot, field_names.places, 0));

            if (node.node("crop") is ScriptNode crop)
            {
               emit_operand(to, plot_operand(crop, field_names.crops, 1));
            }

            return true;

         case "picture":
            to.op("Picture");
            to.u8(vm.word("PictureOp", kind));
            emit_operands(to, node.nodes("show"));
            return true;

         case "screen":
            to.op("Screen");
            emit_parts(to, node, "screen");
            return true;

         case "flight":
            emit_flight(to, node, kind);
            script.waits |= kind is "menu" or "visit";
            return true;

         case "escape":
            if (!field_names.has_escape)
            {
               error("escape: no map of the manifest's world has escape_point (nothing records an escape point)", node);
            }

            to.op("Escape");
            to.u8(transition(node));
            emit_result(to, node);
            script.waits = true;
            return true;

         case "field_action":
            int action = game_name(
               node, node.name, (game.battle?.field_actions ?? []).Select(entry => entry.name).ToList(),
               known => $"field_action: {JsonText.repr(node.name)} is not a field action of the battle manifest's " +
                        $"structure ({listed(known!, "none: the manifest needs its battle")})");
            to.op("FieldAction");
            to.u8(vm.word("FieldActionOp", kind));
            to.u8(action);
            emit_result(to, node);
            return true;

         case "battle_setup" or "battle":
            emit_battle(to, node, kind);
            script.waits |= node.kind == "battle";
            return true;

         case "nursery":
            emit_nursery(to, node, kind);
            script.waits |= kind is "pick" or "name";
            return true;

         case "contact":
            emit_contact(to, node, kind);
            script.waits |= kind == "pick";
            return true;

         case "combine":
            emit_combine(to, node, kind);
            script.waits |= kind is "open" or "run";
            return true;

         default:
            return false;
      }
   }

   private void emit_present_result(ScriptEmitter to, ScriptNode node)
   {
      if (node.has("result"))
      {
         emit_result(to, node);
      }
   }

   private void emit_field_effect(ScriptEmitter to, ScriptNode node, string kind)
   {
      int index = game_name(
         node, node.name, (game.battle?.field_effects ?? []).Select(effect => effect.name).ToList(),
         known => $"field_effect: {JsonText.repr(node.name)} is not a field effect of the battle manifest's " +
                  $"structure ({listed(known!, "none: the manifest needs its battle")})");
      to.op("FieldEffect");
      to.u8(vm.word("FieldEffectOp", kind));
      to.u8(index);

      if (node.node("amount") is ScriptNode amount)
      {
         if (value(amount) is BigInteger number && (number < 1 || number > ushort.MaxValue))
         {
            error($"field_effect start: the amount is {number}; it is 1 to {ushort.MaxValue}", node);
         }

         emit_operand(to, amount);
      }

      emit_result(to, node);
   }

   private void emit_flight(ScriptEmitter to, ScriptNode node, string kind)
   {
      List<string> points = field_names.flight_points.Select(point => point.name).ToList();
      int index = 0;

      if (node.text("point") is string name)
      {
         index = game_name(node, name, points, known =>
            $"flight {kind}: {JsonText.repr(name)} is not a flight point of the manifest's world " +
            $"({listed(known!, "none: the world needs flight_points")})");
      }
      else if (points.Count == 0)
      {
         error("flight menu: the manifest's world has no flight_points", node);
      }

      to.op("Flight");
      to.u8(vm.word("FlightOp", kind));

      if (kind == "menu")
      {
         emit_result(to, node);
         return;
      }

      to.u8(index);

      if (kind == "visit")
      {
         to.u8(transition(node));
      }
   }

   /// <summary>The operand of a plot or crop: a name of the world stands for its number.</summary>
   private ScriptNode plot_operand(ScriptNode operand, IReadOnlyList<string> names, int first)
   {
      return operand.kind == "constname" && !constants.ContainsKey(operand.name) && names.Contains(operand.name)
         ? ScriptNode.number_at(operand, ScriptVmTable.index_of(names, operand.name) + first)
         : operand;
   }

   private void emit_dex(ScriptEmitter to, ScriptNode node, string kind)
   {
      to.op("Dex");
      to.u8(vm.word("DexOp", kind));
      to.u8(node.on("regional") ? 1 : 0);

      if (node.has("result"))
      {
         emit_result(to, node);
      }

      emit_parts(to, node, "species");

      if (kind == "raise" && !node.has("result"))
      {
         emit_result(to, node);
      }

      string?[] spaces = dex_spaces.GetValueOrDefault(kind, []);

      foreach ((int i, ScriptNode operand) in node.nodes("operands").Index())
      {
         emit_operand(to, dex_operand(operand, spaces.ElementAtOrDefault(i), kind, node));
      }
   }

   private ScriptNode dex_operand(ScriptNode operand, string? space, string kind, ScriptNode node)
   {
      bool is_text = operand.kind == "bestiary_name";
      bool is_name = is_text || (operand.kind == "constname" && !constants.ContainsKey(operand.name) &&
                                 game.bestiary?.constants.ContainsKey(operand.name) != true);

      if (!is_name)
      {
         return operand;
      }

      string shown = JsonText.repr(operand.name);
      int number = 0;

      if (game.bestiary is null)
      {
         if (!is_text)
         {
            return operand;
         }

         error($"dex {kind}: {shown} names a bestiary id, but the compile knows no bestiary (the manifest's " +
               "\"bestiary\" or --bestiary)", node);
      }
      else if (game.bestiary.operands(space) is not IReadOnlyDictionary<string, int> names)
      {
         error($"dex {kind}: this operand takes a number, not the name {shown}", node);
      }
      else if (!names.TryGetValue(operand.name, out number))
      {
         error($"dex {kind}: unknown {space_words[space!]} {shown} " +
               $"({listed(names.Keys, "the bestiary declares none")})", node);
      }

      return ScriptNode.number_at(operand, number);
   }

   private void emit_battle(ScriptEmitter to, ScriptNode node, string kind)
   {
      bool is_battle = node.kind == "battle";
      List<ScriptNode> arguments = node.nodes("args").ToList();
      to.op(is_battle ? "Battle" : "BattleSetup");
      to.u8(vm.word(is_battle ? "BattleKind" : "BattleSetupOp", kind));

      if (kind is "unowned" or "prepare" && arguments.Count < UNOWNED_OPERANDS)
      {
         arguments.Add(ScriptNode.number_at(node, 0));
      }

      emit_operands(to, arguments);

      if (kind == "prepare")
      {
         to.u8(node.integer("flags"));
      }
      else
      {
         emit_result(to, node);
      }
   }

   private void emit_nursery(ScriptEmitter to, ScriptNode node, string kind)
   {
      IReadOnlyList<string> nurseries = game.battle?.nurseries ?? [];
      string? where = node.text("where");

      // The question for a nickname needs no nursery.
      if (kind != "name" && nurseries.Count == 0)
      {
         error($"nursery {kind}: the battle manifest's structure has no nursery", node);
      }

      int index = where is null ? 0 : game_name(
         node, where, nurseries,
         known => $"nursery {kind} in {where}: not a nursery of the battle manifest's structure " +
                  $"({listed(known!, "none")})");
      to.op("Nursery");
      to.u8(vm.word("NurseryOp", kind) | (where is null ? 0 : NAMED_NURSERY));

      if (where is not null)
      {
         to.u8(index);
      }

      emit_parts(to, node, "arg");

      if (kind == "withdraw")
      {
         emit_result(to, node, "money");
      }

      emit_result(to, node);
   }

   private void emit_contact(ScriptEmitter to, ScriptNode node, string kind)
   {
      bool is_method = ScriptLanguage.CONTACT_METHOD_KINDS.Contains(kind);
      IReadOnlyList<CallMethod> methods = game.battle?.call_methods ?? [];
      IReadOnlyList<string> names = is_method ? methods.Select(method => method.name).ToList()
         : game.battle?.contact_lists ?? [];
      int index = game_name(node, node.name, names, known =>
         $"contact {kind}: {JsonText.repr(node.name)} is not a {(is_method ? "call method" : "contact list")} of the " +
         $"battle manifest's structure ({listed(known!, "none: the manifest needs its battle with calls")})");

      if (is_method && names.Contains(node.name))
      {
         if (methods[index].is_incoming && kind == "call")
         {
            error($"contact {kind} {node.name}: its contacts call the player (direction incoming)", node);
         }

         if (!methods[index].is_incoming && kind is "ringing" or "answer" or "ignore")
         {
            error($"contact {kind} {node.name}: the player calls with it (direction outgoing)", node);
         }
      }

      to.op("Contact");
      to.u8(vm.word("ContactOp", kind));
      to.u8(index);
      emit_operands(to, node.nodes("args"));

      if (kind == "role")
      {
         to.u8(role_of(node).id);
      }

      if (kind == "call")
      {
         emit_result(to, node, "money");
      }

      emit_result(to, node);
   }

   private void emit_combine(ScriptEmitter to, ScriptNode node, string kind)
   {
      IReadOnlyList<CombineMethod> methods = game.battle?.combine_methods ?? [];
      IReadOnlyList<ScriptNode> members = node.nodes("members");
      ScriptNode? chosen = node.node("chosen");
      int index = game_name(node, node.name, methods.Select(entry => entry.name).ToList(), known =>
         $"combine: {JsonText.repr(node.name)} is not a combination method of the battle manifest's structure " +
         $"({listed(known!, "none: the manifest needs its battle with combine_methods")})");
      CombineMethod? method = methods.FirstOrDefault(entry => entry.name == node.name);

      if (method is not null)
      {
         if (kind != "open" && (members.Count < method.least || members.Count > method.most))
         {
            error($"combine {kind} {node.name}: {members.Count} members (the method takes {method.least} to " +
                  $"{method.most})", node);
         }

         if (kind == "run" && chosen is not null && !method.offers)
         {
            error($"combine run {node.name} at: the method does not let the player pick its result (result_chooser)",
                  node);
         }
      }

      if (members.Count > MAX_MEMBERS)
      {
         error($"combine: at most {MAX_MEMBERS} members", node);
      }

      to.op("Combine");
      to.u8(vm.word("CombineOp", kind));
      to.u8(index);

      if (kind != "open")
      {
         emit_members(to, node, kind, method);
         emit_parts(to, node, "chosen");
      }

      emit_result(to, node);
   }

   private void emit_members(ScriptEmitter to, ScriptNode node, string kind, CombineMethod? method)
   {
      IReadOnlyList<ScriptNode> members = node.nodes("members");
      int boxes = members.Index().Where(member => member.Item.kind == "box_slot")
                         .Aggregate(0, (mask, member) => mask | (1 << member.Index));
      to.u8(members.Count | (method?.items.Contains(true) == true ? COMBINE_ITEMS : 0) |
            (node.has("chosen") ? COMBINE_AT : 0) | (boxes != 0 ? COMBINE_BOXES : 0));

      if (boxes != 0)
      {
         to.u8(boxes);

         if (method is { from_boxes: false })
         {
            error($"combine {kind} {node.name}: box: the method takes nothing out of the storage boxes (from_boxes)",
                  node);
         }
      }

      foreach ((int i, ScriptNode member) in members.Index())
      {
         bool? is_item = method is null ? null : i < method.items.Count && method.items[i];

         if (member.kind == "box_slot")
         {
            if (is_item == true)
            {
               error($"combine {kind} {node.name}: input {i} is an item, not a storage slot", node);
            }

            emit_parts(to, member, "slot");
            continue;
         }

         if (member.kind == "item_name" && is_item == false)
         {
            error($"combine {kind} {node.name}: input {i} is a party member, not an item", node);
         }

         emit_item(to, member, node);
      }
   }

   private void emit_encounter(ScriptEmitter to, ScriptNode node, ScriptCode script)
   {
      string kind = node.text("kind")!;
      to.op("Encounter");
      to.u8(vm.word("EncounterOp", kind));

      switch (kind)
      {
         case "set":
            emit_encounter_set(to, node, script);
            break;

         case "select":
            emit_parts(to, node, "side");
            break;

         case "get":
            to.u8(vm.word("EncounterField", node.text("field")!));
            emit_result(to, node);
            break;

         case "text":
            to.u8(vm.constant(ScriptLanguage.ENCOUNTER_TEXTS[node.text("which")!]));
            to.u8(node.integer("flags"));
            script.waits |= (node.integer("flags") & vm.constant("kMessageNoWait")) == 0;
            break;

         case "approach":
            script.waits = true;
            break;

         case "next":
            emit_result(to, node);
            break;
      }
   }

   private void emit_encounter_set(ScriptEmitter to, ScriptNode node, ScriptCode script)
   {
      var texts = (IReadOnlyDictionary<string, ScriptNode>)node["texts"]!;
      var words = (HashSet<string>)node["bits"]!;
      to.u8(vm.constant(ScriptLanguage.ENCOUNTER_SIDES[node.text("side")!]));
      emit_parts(to, node, "party");
      check_object(node.node("obj")!, node);
      emit_parts(to, node, "obj");
      to.u16(node.text("beaten") is string beaten ? flag_id(beaten, node) : vm.constant("kEncounterNoFlag"));
      int parts = ScriptLanguage.ENCOUNTER_TEXTS.Where(text => texts.ContainsKey(text.Key))
                                .Aggregate(0, (bits, text) => bits | vm.constant(text.Value));
      parts |= node.has("after") ? vm.constant("kEncounterHasAfter") : 0;
      parts |= node.has("then") ? vm.constant("kEncounterHasThen") : 0;
      to.u8(parts);

      foreach (string word in ScriptLanguage.ENCOUNTER_TEXTS.Keys.Where(texts.ContainsKey))
      {
         emit_text(to, texts[word]);
      }

      foreach (string part in new[] { "after", "then" })
      {
         if (node.text(part) is string target)
         {
            to.u16(script_id(target, node, script.jumps));
         }
      }

      to.u8(words.Aggregate(0, (bits, word) => bits | vm.constant(ScriptLanguage.ENCOUNTER_BITS[word])));
      BigInteger mode = node.number("mode");

      if (mode < 0 || mode > byte.MaxValue)
      {
         error($"encounter set: mode {mode} is outside 0-{byte.MaxValue}", node);
      }

      to.u8(mode);
   }
}
