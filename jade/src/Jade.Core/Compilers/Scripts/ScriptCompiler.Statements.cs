using System.Numerics;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Scripts;

/// <summary>This file holds the control flow, the messages and the statements of the field.</summary>
internal sealed partial class ScriptCompiler
{
   private const int MAX_CALL_TARGETS = 255;
   private const int MAX_RANDOM = 65536;
   private const int MAX_DIGITS = 9;
   private const int DECIMAL = 10;
   private const int LAST_KEY = 10;
   private const int MAX_SCROLL_SPEED = 4;
   private const int SCROLL_BACK = 4;
   private const int MAX_CHANNEL = 31;
   private const int MAX_TINT = 16;
   private const int MAX_SHAKE = 8;
   private const int MAX_TIMER = 5999;

   private static readonly string[] operator_kinds = ["*=", "/=", "%=", "|=", "&="];

   /// <summary>Compiles statements.</summary>
   /// <returns>Whether the script goes on after them.</returns>
   private bool emit(ScriptEmitter to, IEnumerable<ScriptNode> statements, ScriptCode script)
   {
      bool goes_on = true;

      foreach (ScriptNode statement in statements)
      {
         if (!goes_on && statement.kind != "label")
         {
            warn("unreachable statement", statement);
         }

         ScriptNode? outer = at_statement;
         at_statement = statement;
         goes_on = emit(to, statement, script);
         at_statement = outer;
      }

      return goes_on;
   }

   private bool emit(ScriptEmitter to, ScriptNode node, ScriptCode script)
   {
      switch (node.kind)
      {
         case "label":
            if (to.labels.ContainsKey(node.name))
            {
               error($"label {JsonText.repr(node.name)} appears twice", node);
            }

            to.place(node.name);
            return true;

         case "goto":
            to.op("Goto");
            to.jumps.Add(to.length);
            to.target(node.text("label")!, node);
            return false;

         case "return":
            to.op("Return");
            return false;

         case "end":
            to.op("End");
            return false;

         case "if":
            return emit_if(to, node, script);

         case "switch":
            emit_switch(to, node, script);
            return true;

         case "when":
            return emit(to, selected_body(node), script);

         case "encounter":
            emit_encounter(to, node, script);
            return node.text("kind") != "continue";
      }

      if (!emit_flow(to, node, script) && !emit_message(to, node, script) && !emit_object(to, node, script) &&
          !emit_field(to, node, script) && !emit_creatures(to, node, script) && !emit_game(to, node, script) &&
          !emit_port(to, node, script) && !emit_menu(to, node, script))
      {
         throw new InvalidOperationException($"unknown statement {node.kind}");
      }

      return true;
   }

   // -- control flow ----------------------------------------------------------------------------------------------

   private bool emit_if(ScriptEmitter to, ScriptNode node, ScriptCode script)
   {
      string other = to.new_label();
      string done = to.new_label();
      jump(to, node.node("cond")!, other, false);
      bool goes_on = emit(to, node.nodes("then"), script);

      if (!node.has("other"))
      {
         to.place(other);
         return true;
      }

      if (goes_on)
      {
         to.op("Goto");
         to.target(done, node);
      }

      to.place(other);
      goes_on |= emit(to, node.nodes("other"), script);
      to.place(done);
      return goes_on;
   }

   private void emit_switch(ScriptEmitter to, ScriptNode node, ScriptCode script)
   {
      string done = to.new_label();
      HashSet<BigInteger> seen = [];
      List<(ScriptNode node, string label)> cases = [];

      foreach (ScriptNode choice in node.nodes("cases"))
      {
         string label = to.new_label();
         cases.Add((choice, label));

         foreach (ScriptNode wanted in choice.nodes("values"))
         {
            if (value(wanted) is not BigInteger number)
            {
               error("case values are constants", wanted);
               continue;
            }

            if (!seen.Add(number))
            {
               error($"case {number} appears twice", wanted);
            }

            ScriptNode test = ScriptNode.at(wanted, "cmp");
            (test["op"], test["a"], test["b"]) = ("==", node.node("value"), ScriptNode.number_at(wanted, number));
            jump(to, test, label, true);
         }
      }

      if (node.has("default"))
      {
         emit(to, node.nodes("default"), script);
      }

      to.op("Goto");
      to.target(done, node);

      foreach ((ScriptNode choice, string label) in cases)
      {
         to.place(label);

         if (emit(to, choice.nodes("body"), script))
         {
            to.op("Goto");
            to.target(done, choice);
         }
      }

      to.place(done);
   }

   private bool emit_flow(ScriptEmitter to, ScriptNode node, ScriptCode script)
   {
      switch (node.kind)
      {
         case "call":
            bool is_loose = node.on("loose");
            int target = script_id(node.text("script")!, node, is_loose ? script.jumps : script.calls);
            to.op(is_loose ? "CallLoose" : "Call");
            to.u16(target);
            return true;

         case "calltable":
            List<string> targets = (List<string>)node["targets"]!;
            to.op("CallTable");
            emit_operand(to, node.node("sel")!);

            if (targets.Count > MAX_CALL_TARGETS)
            {
               error("a call table names at most 255 scripts", node);
            }

            to.u8(targets.Count);
            targets.ForEach(name => to.u16(script_id(name, node, script.calls)));
            return true;

         case "while":
            string top = to.new_label();
            string done = to.new_label();
            to.place(top);
            jump(to, node.node("cond")!, done, false);
            emit(to, node.nodes("body"), script);
            to.op("Goto");
            to.target(top, node);
            to.place(done);
            return true;

         case "setflag":
            to.op(node.on("on") ? "SetFlag" : "ClearFlag");
            to.u16(flag_id(node.name, node));
            return true;

         case "setself":
            to.op("SelfSwitch");
            to.u8(node.text("letter")![0] - 'A');
            to.u8(node.on("on") ? 1 : 0);
            uses_self = true;
            return true;

         case "assign":
            emit_assignment(to, node);
            return true;

         case "random":
            emit_random(to, node);
            return true;

         case "delay":
            to.op("Delay");

            if (value(node.node("frames")!) < 0)
            {
               error("delay frames cannot be negative", node);
            }

            emit_operand(to, node.node("frames")!);
            script.waits = true;
            return true;

         case "native":
            emit_native(to, node, script);
            return true;

         default:
            return false;
      }
   }

   /// <summary>The number of a script another one goes to.</summary>
   private int script_id(string name, ScriptNode node, HashSet<string> reached)
   {
      if (!scripts.ContainsKey(name))
      {
         error($"unknown script {JsonText.repr(name)}", node);
         return 0;
      }

      used.Add(("script", name));
      reached.Add(name);
      return scripts.IndexOf(name);
   }

   private void emit_assignment(ScriptEmitter to, ScriptNode node)
   {
      string symbol = node.text("op")!;
      ScriptNode given = node.node("value")!;
      int variable = variable_id(node.name, node);

      if (operator_kinds.Contains(symbol))
      {
         if (symbol is "/=" or "%=" && value(given) == 0)
         {
            error($"{symbol} 0 divides by zero", node);
         }

         to.op("VarOp");
         to.u8(vm.word("VarOpKind", symbol));
         to.u16(variable);
      }
      else
      {
         to.op(symbol switch { "=" => "SetVar", "+=" => "AddVar", _ => "SubVar" });
         to.u16(variable);

         if (symbol == "=" && value(given) is BigInteger number &&
             ranges.TryGetValue(node.name, out VariableRange? range) &&
             (number < range.lowest || number > range.highest))
         {
            error($"{number} is outside {node.name}'s range {range.lowest}..{range.highest}", node);
         }
      }

      emit_operand(to, given);
   }

   private void emit_random(ScriptEmitter to, ScriptNode node)
   {
      int variable = variable_id(node.name, node);

      if (value(node.node("bound")!) is BigInteger bound)
      {
         if (bound < 1 || bound > MAX_RANDOM)
         {
            error("random(n) takes n from 1 to 65536", node);
         }
         else
         {
            check_span(node.name, node, 0, bound - 1, $"random({bound})");
         }
      }

      to.op("Random");
      to.u16(variable);
      emit_operand(to, node.node("bound")!);
   }

   /// <summary>Checks that a variable holds every value a statement may store.</summary>
   private void check_span(string name, ScriptNode node, BigInteger lowest, BigInteger highest, string what)
   {
      if (ranges.TryGetValue(name, out VariableRange? range) && (range.lowest > lowest || range.highest < highest))
      {
         error($"{what} stores {lowest}..{highest}, outside {name}'s range {range.lowest}..{range.highest}", node);
      }
   }

   private void emit_native(ScriptEmitter to, ScriptNode node, ScriptCode script)
   {
      IReadOnlyList<ScriptNode> arguments = node.nodes("args");

      if (natives.TryGetValue(node.name, out ScriptNode? native))
      {
         used.Add(("native", node.name));
         int wanted = ((List<string>)native["params"]!).Count;

         if (arguments.Count != wanted)
         {
            error($"{node.name} takes {wanted} argument(s), not {arguments.Count}", node);
         }

         if (node.has("result") && !native.on("returns"))
         {
            error($"{node.name} returns no value", node);
         }

         script.waits |= native.on("waits");
      }
      else
      {
         error($"unknown native {JsonText.repr(node.name)} (declare it with 'native {node.name}(...);')", node);
      }

      to.op("Native");
      to.u16(Math.Max(natives.IndexOf(node.name), 0));
      to.u8(arguments.Count);
      emit_operands(to, arguments);
      emit_result(to, node);
   }

   private void emit_operands(ScriptEmitter to, IEnumerable<ScriptNode> operands)
   {
      foreach (ScriptNode operand in operands)
      {
         emit_operand(to, operand);
      }
   }

   private void emit_parts(ScriptEmitter to, ScriptNode node, params ReadOnlySpan<string> parts)
   {
      foreach (string part in parts)
      {
         if (node.node(part) is ScriptNode operand)
         {
            emit_operand(to, operand);
         }
      }
   }

   // -- messages --------------------------------------------------------------------------------------------------

   private bool emit_message(ScriptEmitter to, ScriptNode node, ScriptCode script)
   {
      switch (node.kind)
      {
         case "msg":
            emit_msg(to, node, script);
            return true;

         case "close_msg":
            to.op("CloseMessage");
            return true;

         case "msg_pos":
            to.op("MessagePos");
            to.u8(ScriptVmTable.index_of(ScriptLanguage.MSG_POSITIONS, node.text("pos")));
            return true;

         case "wait_button":
            to.op("WaitButton");
            break;

         case "yesno":
            to.op("YesNo");
            to.u16(variable_id(node.name, node));
            check_span(node.name, node, 0, 1, "yesno");
            break;

         case "choice":
            emit_choice(to, node);
            break;

         case "input_number":
            BigInteger wanted = node.number("digits");

            if (wanted < 1 || wanted > MAX_DIGITS)
            {
               error("input_number takes 1-9 digits", node);
            }

            int variable = variable_id(node.name, node);
            int digits = (int)BigInteger.Clamp(wanted, 1, MAX_DIGITS);
            check_span(node.name, node, 0, BigInteger.Pow(DECIMAL, digits) - 1, $"{wanted} digits");
            to.op("InputNumber");
            to.u16(variable);
            to.u8(digits);
            break;

         case "wait_key":
            int key = variable_id(node.name, node);
            check_span(node.name, node, 1, LAST_KEY, "a key code");
            to.op("WaitKey");
            to.u16(key);
            break;

         default:
            return false;
      }

      script.waits = true;
      return true;
   }

   private void emit_msg(ScriptEmitter to, ScriptNode node, ScriptCode script)
   {
      string? kind = node.text("kind");
      bool is_box = node.on("box");
      int flags = node.integer("flags");
      int whom = vm.constant(kind == "sign" ? "kLockAll" : "kLockSelf");

      if (kind is "npc" or "sign")
      {
         to.op("Lock");
         to.u8(whom);
      }

      if (kind == "npc")
      {
         to.op("ObjectFace");
         emit_operand(to, ScriptNode.number_at(node, vm.constant("kObjectSelf")));
         to.u8(vm.constant("kFacePlayer"));
      }

      to.op(flags != 0 ? "MessageEx" : "Message");

      if (flags != 0)
      {
         to.u8(flags);
      }

      emit_text(to, node.node("text")!);

      if (kind == "yesno")
      {
         to.op("YesNo");
         emit_result(to, node);
         check_span(node.text("result")!, node, 0, 1, "msgbox yesno");
      }
      else if (is_box)
      {
         to.op("WaitButton");
      }

      if (kind is "npc" or "sign" or "autoclose")
      {
         to.op("Release");
         to.u8(whom);
      }

      script.waits |= (flags & vm.constant("kMessageNoWait")) == 0 || is_box;
   }

   private void emit_choice(ScriptEmitter to, ScriptNode node)
   {
      IReadOnlyList<ScriptNode> options = node.nodes("options");
      int most = vm.constant("kMaxChoices");
      BigInteger cancel = node.has("cancel") ? node.number("cancel") : vm.constant("kNoCancel");

      if (options.Count > most)
      {
         error($"a choice has at most {most} options", node);
      }

      if (node.has("cancel") && (cancel < 0 || cancel >= options.Count))
      {
         error($"cancel must be an option index 0-{options.Count - 1}", node);
      }

      to.op("Choice");
      to.u16(variable_id(node.name, node));
      check_span(node.name, node, 0, options.Count - 1, $"a choice of {options.Count}");
      to.u8(cancel);
      to.u8(options.Count);

      foreach (ScriptNode option in options)
      {
         emit_text(to, option);
      }
   }

   // -- objects ---------------------------------------------------------------------------------------------------

   private bool emit_object(ScriptEmitter to, ScriptNode node, ScriptCode script)
   {
      ScriptNode? target = node.node("obj");
      string? word = target?.text("obj");
      string? facing = node.text("dir");

      switch (node.kind)
      {
         case "move":
            check_object(target!, node);
            to.op(node.on("checked") ? "ObjectMoveChecked" : "ObjectMove");
            emit_operand(to, target!);
            to.u8(direction(facing!));
            ScriptNode cells = node.node("steps")!;

            if (value(cells) is BigInteger count && (count < 0 || count > ushort.MaxValue))
            {
               error("move takes 0-65535 steps", node);
            }

            emit_operand(to, cells);

            if (node.on("checked"))
            {
               emit_result(to, node);
            }

            script.waits = true;
            return true;

         case "face":
            check_object(target!, node);

            if (facing == word)
            {
               error($"{facing} cannot face itself", node);
            }

            to.op("ObjectFace");
            emit_operand(to, target!);
            to.u8(ScriptLanguage.FACE_WORDS.TryGetValue(facing!, out string? constant) ? vm.constant(constant)
                     : direction(facing!));
            return true;

         case "showobj":
            check_object(target!, node);

            if (word == "player")
            {
               error("the player cannot be hidden or shown (only map objects)", node);
            }

            to.op(node.on("on") ? "ObjectShow" : "ObjectHide");
            emit_operand(to, target!);
            return true;

         case "route":
            emit_route(to, node, target!);
            script.waits |= !node.on("nowait");
            return true;

         case "wait_moves":
            if (target is not null)
            {
               check_object(target, node, true);
            }

            to.op(target is null ? "WaitMoves" : "WaitObject");
            emit_parts(to, node, "obj");
            script.waits = true;
            return true;

         case "place":
            check_object(target!, node);

            if (word == "camera")
            {
               error("place takes a map object or the player", node);
            }

            to.op("Place");
            emit_parts(to, node, "obj", "x", "y");
            to.u8(facing_or_kept(node));
            return true;

         default:
            return false;
      }
   }

   private static int direction(string name) => ScriptVmTable.index_of(ScriptLanguage.DIRECTIONS, name);

   private int facing_or_kept(ScriptNode node)
   {
      return node.text("facing") is string facing ? direction(facing) : vm.constant("kKeepFacing");
   }

   private void emit_route(ScriptEmitter to, ScriptNode node, ScriptNode target)
   {
      check_object(target, node);
      bool repeat = node.on("repeat");

      if (repeat && target.text("obj") == "player")
      {
         error("the player cannot take a repeating route", node);
      }

      ScriptNode where = node;

      if (node.text("movement") is string movement)
      {
         if (movements.TryGetValue(movement, out ScriptNode? named))
         {
            where = named;
         }
         else
         {
            error($"unknown movement {JsonText.repr(movement)}", node);
         }
      }

      byte[] code = [0, 0];

      try
      {
         RouteNames names = new(name => flag_id(name, node), name => key_of(name, "route sprite", node),
                                route_step_id);
         code = RouteCompiler.compile((IReadOnlyList<IReadOnlyList<string>>)where["steps"]!, repeat, node.on("skip"),
                                      names);
      }
      catch (RouteError e)
      {
         error($"route: {e.Message}", where);
      }

      to.op("Route");
      emit_operand(to, target);
      to.u8(node.on("nowait") ? vm.constant("kRouteNoWait") : 0);
      to.u16(code.Length);
      to.add(code);
   }

   private int route_step_id(string name)
   {
      int index = steps.IndexOf(name);
      return index >= 0 ? index : throw new RouteError(
         $"unknown game route step {JsonText.repr(name)} (declare it with 'step {name};')");
   }

   // -- the field -------------------------------------------------------------------------------------------------

   private int transition(ScriptNode node)
   {
      return node.text("transition") is string name and not "default" ? vm.word("Transition", name)
         : vm.constant("kTransitionDefault");
   }

   private void check_map(string statement, ScriptNode node)
   {
      if (inputs.world?.map_names.Contains(node.text("map")!) == false)
      {
         error($"{statement}: {JsonText.repr(node.text("map"))} is not a map of the world", node);
      }
   }

   private bool emit_field(ScriptEmitter to, ScriptNode node, ScriptCode script)
   {
      switch (node.kind)
      {
         case "warp_to":
            to.op("WarpTo");
            to.u8(vm.word("WarpSlot", node.text("kind")!));
            to.u8(transition(node));
            script.waits = true;
            return true;

         case "warp":
            check_map("warp", node);
            to.op("Warp");
            to.u32(map_key(node.text("map")!));
            emit_parts(to, node, "x", "y");
            to.u8(facing_or_kept(node) | (node.on("nowait") ? vm.constant("kWarpNoWait") : 0));
            to.u8(transition(node));
            script.waits |= !node.on("nowait");
            return true;

         case "scroll":
            BigInteger speed = node.number("speed");

            if (speed < 1 || speed > MAX_SCROLL_SPEED)
            {
               error("scroll speed is 1-4", node);
            }

            to.op("Scroll");
            to.u8(node.text("dir") == "back" ? SCROLL_BACK : direction(node.text("dir")!));
            emit_parts(to, node, "cells");
            to.u8(BigInteger.Clamp(speed, 1, MAX_SCROLL_SPEED));
            script.waits = true;
            return true;

         case "tint" or "flash":
            emit_color(to, node);
            return true;

         case "shake":
            BigInteger power = node.number("power");
            BigInteger frames = node.number("frames");

            if (power < 1 || power > MAX_SHAKE || frames < 1 || frames > ushort.MaxValue)
            {
               error("shake takes a power of 1-8 pixels and 1-65535 frames", node);
            }

            to.op("Shake");
            to.u8(power);
            to.u16(frames);
            return true;

         case "timer":
            ScriptNode? seconds = node.node("seconds");

            if (seconds is not null && value(seconds) is BigInteger time && (time < 1 || time > MAX_TIMER))
            {
               error("timer start takes 1-5999 seconds", node);
            }

            to.op(seconds is null ? "TimerStop" : "TimerStart");
            emit_parts(to, node, "seconds");
            return true;

         case "encounters":
            to.op("Encounters");

            if (node.has("method"))
            {
               to.u8(vm.constant("kEncountersRoll"));
               emit_parts(to, node, "method");
               emit_result(to, node);
            }
            else
            {
               to.u8(node.on("on") ? 1 : 0);
            }

            return true;

         case "vehicle":
            emit_vehicle(to, node);
            return true;

         default:
            return false;
      }
   }

   private void emit_color(ScriptEmitter to, ScriptNode node)
   {
      bool is_tint = node.kind == "tint";
      List<BigInteger> channels = (List<BigInteger>)node["rgb"]!;
      BigInteger frames = node.number("frames");
      int least = is_tint ? 0 : 1;

      if (channels.Any(channel => channel < 0 || channel > MAX_CHANNEL))
      {
         error($"{node.kind} colors are 0-31 (red, green, blue)", node);
      }

      if (is_tint && (node.number("strength") < 0 || node.number("strength") > MAX_TINT))
      {
         error("tint strength is 0-16", node);
      }

      if (frames < least || frames > ushort.MaxValue)
      {
         error($"{node.kind} frames are {least}-65535", node);
      }

      to.op(is_tint ? "Tint" : "Flash");
      channels.ForEach(channel => to.u8(channel & MAX_CHANNEL));

      if (is_tint)
      {
         to.u8(BigInteger.Clamp(node.number("strength"), 0, MAX_TINT));
      }

      to.u16(frames);
   }

   private void emit_vehicle(ScriptEmitter to, ScriptNode node)
   {
      const int MAX_CLASSES = 8;
      IReadOnlyList<string>? known = inputs.world?.vehicles;
      int count = known?.Count ?? MAX_CLASSES;
      BigInteger index = node.has("index") ? node.number("index") : 0;

      if (node.text("name") is string name)
      {
         index = Math.Max(ScriptVmTable.index_of(known ?? [], name), 0);

         if (known is null)
         {
            error($"vehicle {name}: class names need the manifest's world (or give a class number)", node);
         }
         else if (!known.Contains(name))
         {
            error($"vehicle: {JsonText.repr(name)} is not a vehicle class of the world ({string.Join(", ", known)})",
                  node);
         }
      }

      if (index < 0 || index >= count)
      {
         error($"vehicle: class {index} does not exist (0-{count - 1})", node);
         index = 0;
      }

      to.op("Vehicle");
      to.u8(index);
   }
}
