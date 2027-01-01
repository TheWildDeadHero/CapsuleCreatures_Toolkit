using System.Numerics;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Scripts;

/// <summary>This file holds the statements imported event scripts are written with, and menus.</summary>
internal sealed partial class ScriptCompiler
{
   private bool emit_port(ScriptEmitter to, ScriptNode node, ScriptCode script)
   {
      string kind = node.text("kind") ?? "";

      switch (node.kind)
      {
         case "lock" or "release":
            to.op(node.kind == "lock" ? "Lock" : "Release");
            to.u8(vm.constant(node.on("all") ? "kLockAll" : "kLockSelf"));
            return true;

         case "wait_msg" or "wait_state":
            to.op(node.kind == "wait_msg" ? "WaitMessage" : "WaitState");
            script.waits = true;
            return true;

         case "remove" or "visible" or "set_template":
            emit_template(to, node, kind);
            return true;

         case "door":
            to.op("Door");
            to.u8(vm.word("DoorOp", kind));
            emit_parts(to, node, "x", "y");
            script.waits |= kind == "wait";
            return true;

         case "weather":
            to.op("Weather");
            to.u8(vm.word("WeatherOp", kind));
            emit_parts(to, node, "value");
            return true;

         case "fade":
            if (node.number("speed") > byte.MaxValue || node.number("speed") < 0)
            {
               error("fade speed is 0-255 (frames per step; 0: the default)", node);
            }

            to.op("Fade");
            to.u8(vm.word("FadeOp", kind));
            to.u8(node.number("speed"));
            to.u8(node.on("swap") ? vm.constant("kFadeSwap") : 0);
            script.waits = true;
            return true;

         case "set_metatile":
            to.op("SetMetatile");
            emit_parts(to, node, "x", "y", "id", "solid");
            return true;

         case "set_metatiles" or "flicker_metatile":
            to.op(node.kind == "set_metatiles" ? "SetMetatiles" : "FlickerMetatile");
            emit_operands(to, node.nodes("args"));
            return true;

         case "respawn":
            to.op("Respawn");
            emit_parts(to, node, "value");
            return true;

         case "prop":
            emit_prop(to, node, kind);
            return true;

         case "order":
            to.op("ObjectOrder");
            emit_parts(to, node, "obj");
            to.u8(node.has("order") ? 1 : 0);
            to.u8(node.has("order") ? node.number("order") : 0);
            return true;

         case "override":
            emit_override(to, node, kind);
            return true;

         case "set_warp":
            check_map("set_warp", node);
            to.op("SetWarp");
            to.u8(vm.word("WarpSlot", kind));
            to.u32(map_key(node.text("map")!));
            emit_parts(to, node, "x", "y");
            return true;

         case "sound":
            emit_sound(to, node, kind);
            return true;

         case "wait_sound":
            to.op("WaitSound");
            to.u8(vm.word("SoundWait", kind));
            script.waits = true;
            return true;

         default:
            return false;
      }
   }

   private void emit_template(ScriptEmitter to, ScriptNode node, string kind)
   {
      ScriptNode target = node.node("obj")!;
      bool is_visible = node.kind == "visible";
      check_object(target, node);

      if (target.text("obj") is "camera" || (target.text("obj") is "player" && !is_visible))
      {
         error($"{node.kind} takes a map object{(is_visible ? " or the player" : "")}", node);
      }

      to.op(node.kind switch
      {
         "remove" => "ObjectRemove", "visible" => "ObjectVisible", _ => "ObjectTemplate",
      });
      emit_operand(to, target);

      if (is_visible)
      {
         to.u8(node.on("on") ? 1 : 0);
      }
      else if (node.kind == "set_template")
      {
         to.u8(vm.word("TemplateOp", kind));
         emit_parts(to, node, "a", "b");
      }
   }

   /// <summary>The number of an asset; a message when the game knows it as another kind.</summary>
   private uint asset_of(string reference, string what, string kind, ScriptNode node, Func<string, string> message)
   {
      uint key = key_of(reference, what, node);

      // An asset the manifest does not know may come from another one.
      if (inputs.assets?.kind_of(key) is string known && known != kind)
      {
         error(message(known), node);
      }

      return key;
   }

   private void emit_prop(ScriptEmitter to, ScriptNode node, string kind)
   {
      to.op("Prop");
      to.u8(vm.word("PropOp", kind));
      to.u8(node.number("id"));

      if (kind == "place")
      {
         string sprite = node.text("sprite")!;
         to.u32(asset_of(sprite, "prop sprite", "sprite", node,
                         known => $"prop place: {sprite} is a {known}, not a sprite"));
         emit_parts(to, node, "x", "y");
         to.u8(node.number("elevation"));
      }

      if (node.text("facing") is string facing)
      {
         to.u8(direction(facing));
      }
   }

   private void emit_override(ScriptEmitter to, ScriptNode node, string kind)
   {
      string set = node.text("set")!;
      IReadOnlyList<string> sets = field_names.override_sets;

      if (!sets.Contains(set))
      {
         error($"override: {JsonText.repr(set)} is not an override set of the manifest's world " +
               $"({listed(sets, "none")})", node);
         return;
      }

      to.op("Override");
      to.u8(ScriptVmTable.index_of(ScriptLanguage.OVERRIDE_KINDS, kind));
      to.u16(ScriptVmTable.index_of(sets, set));
   }

   private void emit_sound(ScriptEmitter to, ScriptNode node, string kind)
   {
      IReadOnlyList<ScriptNode> given = node.nodes("args");
      int count = (int)(long)vm.with_values("SoundOp", "operands").First(entry => entry.word == kind).value!;
      to.op("Sound");
      to.u8(vm.word("SoundOp", kind));
      to.u8(count);
      emit_operands(to, given.Concat(Enumerable.Repeat(ScriptNode.number_at(node, 0), count - given.Count)));
   }

   // -- menus, names and marts ------------------------------------------------------------------------------------

   private bool emit_menu(ScriptEmitter to, ScriptNode node, ScriptCode script)
   {
      switch (node.kind)
      {
         case "menu":
            emit_list_menu(to, node);
            script.waits = true;
            return true;

         case "mart_open":
            emit_mart(to, node);
            script.waits = true;
            return true;

         case "counter":
            emit_counter(to, node);
            return true;

         case "stat":
            emit_stat(to, node);
            return true;

         case "stat_get":
            emit_stat_get(to, node);
            return true;

         case "name_set":
            emit_name(to, node);
            return true;

         default:
            return false;
      }
   }

   private void emit_counter(ScriptEmitter to, ScriptNode node)
   {
      string box = node.text("box")!;

      if (!game.counters.TryGetValue(box, out ScriptCounter? counter))
      {
         error($"counter: {JsonText.repr(box)} is no counter of the manifest's counters", node);
         return;
      }

      string kind = node.text("kind")!;
      to.op("Counter");
      to.u8(vm.word("CounterOp", kind));
      to.u8(game.counters.IndexOf(box));
      to.u16(variable_id(counter.variable, node));

      if (kind == "show")
      {
         to.u8(node.number("x"));
         to.u8(node.number("y"));
         ScriptNode label = ScriptNode.at(node, "inline");
         label["text"] = counter.label;
         emit_text(to, label);
      }
   }

   private bool finds_stat(ScriptNode node, out string stat, out string? variable)
   {
      stat = node.text("stat")!;
      bool is_known = game.stats.TryGetValue(stat, out variable);

      if (!is_known)
      {
         error($"stat: {JsonText.repr(stat)} is no statistic of the manifest's stats", node);
      }

      return is_known;
   }

   private void emit_stat_get(ScriptEmitter to, ScriptNode node)
   {
      if (!finds_stat(node, out string stat, out string? variable))
      {
         return;
      }

      // A statistic with a variable is a copy of it; the engine counts the others.
      if (variable is null)
      {
         to.op("StatGet");
         to.u8(game.stats.IndexOf(stat));
         emit_result(to, node);
         return;
      }

      to.op("SetVar");
      emit_result(to, node);
      ScriptNode source = ScriptNode.at(node, "varop");
      source["name"] = variable;
      emit_operand(to, source);
   }

   private void emit_stat(ScriptEmitter to, ScriptNode node)
   {
      if (!finds_stat(node, out string stat, out string? variable))
      {
         return;
      }

      // A statistic with a variable is an addition to it; the engine counts the others.
      to.op(variable is null ? "Stat" : "AddVar");

      if (variable is null)
      {
         to.u8(game.stats.IndexOf(stat));
      }
      else
      {
         to.u16(variable_id(variable, node));
      }

      emit_operand(to, node.node("amount") ?? ScriptNode.number_at(node, 1));
   }

   private void emit_name(ScriptEmitter to, ScriptNode node)
   {
      string slot = node.text("slot")!;
      string source = node.text("source")!;

      if (!game.texts.bindings.TryGetValue(slot, out PlaceholderBinding? binding) || binding.kind != 0)
      {
         error($"name: {slot} is no name placeholder of the manifest", node);
         return;
      }

      to.op("Name");
      to.u8(game.texts.bindings.IndexOf(slot));
      to.u8(vm.word("NameSource", source));

      switch (source)
      {
         case "text":
            emit_text(to, node.node("text")!);
            break;

         case "list":
            string list = node.text("list")!;
            to.u32(asset_of(list, "name list", "list", node, known => $"name: {list} is a {known}, not a list"));
            emit_parts(to, node, "index");
            break;

         case "number":
            emit_parts(to, node, "value");
            break;

         default:
            List<string> kinds = [.. vm.words("NameKind"), .. game.name_kinds];
            int kind = kinds.IndexOf(node.text("kind")!);

            if (kind < 0)
            {
               error($"name: unknown name kind {JsonText.repr(node.text("kind"))} (the engine's " +
                     $"{string.Join(", ", vm.words("NameKind"))}, or the manifest's name_kinds)", node);
               return;
            }

            to.u8(kind);
            emit_parts(to, node, "id");
            to.u8(node.has("count") ? 1 : 0);
            emit_parts(to, node, "count");
            break;
      }
   }

   private void emit_list_menu(ScriptEmitter to, ScriptNode node)
   {
      uint[] keys = [asset("list", "list"), asset("style", "text_box")];
      int flags = node.integer("flags");
      flags |= node.has("cancel") && node.on("back") ? vm.constant("kMenuBack") : 0;
      flags |= node.has("x") ? vm.constant("kMenuAt") : 0;
      flags |= node.has("show") ? vm.constant("kMenuShow") : 0;
      to.op("Menu");
      emit_result(to, node, "name");
      to.u8(flags);

      foreach (string part in new[] { "x", "y", "default", "columns", "rows", "delay" })
      {
         to.u8(node.has(part) ? node.number(part) : 0);
      }

      to.u8(node.has("cancel") ? node.number("cancel") : vm.constant("kNoCancel"));
      to.u32(keys[0]);
      to.u32(keys[1]);
      emit_parts(to, node, "show");

      uint asset(string part, string kind)
      {
         return node.text(part) is not string reference ? 0 : asset_of(
            reference, $"menu {kind}", kind, node, known => $"menu: {reference} is a {known}, not a {kind}");
      }
   }

   private void emit_mart(ScriptEmitter to, ScriptNode node)
   {
      BigInteger kind = node.number("kind");
      List<BigInteger> items = [];

      if (!marts.TryGetValue(node.name, out ScriptNode? mart))
      {
         error($"unknown mart {JsonText.repr(node.name)}", node);
      }

      foreach (ScriptNode item in mart?.nodes("items") ?? [])
      {
         BigInteger number = value(item) ?? -1;

         if (number < 0 || number > ushort.MaxValue)
         {
            error("a mart's items are constants 0-65535", item);
            number = 0;
         }

         items.Add(number);
      }

      if (kind < 0 || kind > byte.MaxValue)
      {
         error("a mart kind is 0-255", node);
      }

      to.op("Mart");
      to.u8(kind);
      to.u16(items.Count);
      items.ForEach(item => to.u16(item));
   }
}
