using System.Numerics;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Scripts;

/// <summary>This file holds the whole program: what a game's data adds, the call graph, the maps and the layout.
/// </summary>
internal sealed partial class ScriptCompiler
{
   private const int READS_VARIABLE = 0x8000;
   private const int NO_CONDITION = 0xFFFF;
   private const int NO_SCRIPT = 0xFFFF;
   private const int BYTE_BITS = 8;
   private const int EVEN = 2;

   private static readonly string[] escape_variables =
      ["escape_map_hi", "escape_map_lo", "escape_x", "escape_y", "escape_facing"];

   private readonly Dictionary<string, ScriptCode> codes = [];

   private string permanent => vm.lifetimes[0];

   /// <summary>Compiles everything.</summary>
   private void run()
   {
      List<string> sources;

      try
      {
         sources = ScriptGame.sources_of(manifest, manifest_keys);
         game = ScriptGame.read(manifest, inputs, vm, read);
      }
      catch (ScriptError e)
      {
         error(e.Message);
         return;
      }

      List<List<ScriptNode>> files = parse(sources);
      add_game_data(files);
      files.ForEach(declare);

      foreach (string life in vm.lifetimes)
      {
         foreach ((string name, ScriptNode node) in flags.Where(flag => flag.Value.text("lifetime") == life))
         {
            flag_order[name] = node;
         }
      }

      if (flags.Count > READS_VARIABLE || variables.Count > READS_VARIABLE)
      {
         error($"too many flags or variables ({READS_VARIABLE:N0} of each at most)");
      }

      (List<CompiledPlaceholder> placeholders, int name_bytes) = compile_placeholders();

      foreach ((string name, ScriptNode script) in scripts)
      {
         codes[name] = compile_script(name, script);
      }

      check_calls();
      spread_waits();
      MapBuilder built = compile_maps();
      warn_unused();
      result = lay_out(built, placeholders, name_bytes);
      check_game_scripts();
   }

   // -- what the game's data adds ---------------------------------------------------------------------------------

   private void add_game_data(List<List<ScriptNode>> files)
   {
      ScriptField field = inputs.world?.field ?? new ScriptField();
      ScriptBattle? battle = game.battle;
      string battle_file = manifest.text("battle") ?? "";
      bool is_dark = field.is_dark || files.Any(file => file.Any(node => node.holds("darkness")));

      if (battle?.field_effects.Count > 0)
      {
         add(field_effect_source(battle.field_effects), field_effect_file);
         battle.field_effects.ToList().ForEach(effect => used.Add(("var", $"field_effect_{effect.name}")));
      }

      if (battle?.field_actions.Count > 0 || field.flight_points.Count > 0 || field.has_escape || is_dark)
      {
         add(field_action_source(battle?.field_actions ?? [], field, is_dark), field_action_file);
         used.UnionWith(new[] { "field_action_member", "field_action_answer", "map_darkness" }
                           .Concat(escape_variables).Select(name => ("var", name)));
         used.UnionWith(field.flight_points.Select(point => ("flag", $"flight_{point.name}")));
      }

      used.UnionWith(game_references().Select(reference => (reference.kind, reference.name)));

      if (battle?.step_effects.Count > 0)
      {
         add(step_effect_source(battle.step_effects), step_effect_file);
         used.UnionWith(battle.step_effects.Select(effect => ("var", $"step_effect_{effect.name}")));
         used.UnionWith([("var", "step_effect_member"), ("var", "step_effect_outcome")]);
      }

      // The tools name the file before the first colon of its path.
      string first_part = $"{battle_file}: ".Split(':')[0];

      if (battle?.has_eggs == true)
      {
         add("var egg_member : u8 map;\n", $"{first_part}: eggs");
         used.Add(("var", "egg_member"));
      }

      if (battle?.contact_lists.Count > 0)
      {
         add("var call_method : u8 map;\nvar call_contact : u8 map;\n", $"{first_part}: calls");
         used.UnionWith([("var", "call_method"), ("var", "call_contact")]);
      }

      used.UnionWith(field.persistent);

      void add(string source, string file) => files.Add(new ScriptParser(vm, source, file).declarations());
   }

   /// <summary>Whether a name is one the compiler made for the battle's field effects, field actions and step
   /// effects, not one of the sources.</summary>
   public bool is_made(ScriptNode node)
   {
      return node.file == field_effect_file || node.file == field_action_file || node.file == step_effect_file;
   }

   private string field_effect_file => $"{manifest.text("battle") ?? ""}: field_effects";

   private string step_effect_file => $"{manifest.text("battle") ?? ""}: step_effects";

   private string field_action_file
   {
      get
      {
         string? file = manifest.text("battle") is { Length: > 0 } battle ? battle : manifest.text("world");
         return $"{file ?? "None"}: field_actions / flight_points";
      }
   }

   private static string quoted(string text)
   {
      return "\"" + text.Replace("\\", @"\\").Replace("\"", "\\\"").Replace("\n", "\\n") + "\"";
   }

   private string field_effect_source(IEnumerable<FieldEffect> effects)
   {
      return string.Concat(effects.Select(effect =>
      {
         string script = effect.expiry is null ? ""
            : $"script field_effect_end_{effect.name} {{ msgbox {quoted(effect.expiry)}; close_msg; }}\n";
         return $"var field_effect_{effect.name} : u16 {permanent};\n{script}";
      }));
   }

   private string field_action_source(IReadOnlyList<FieldAction> actions, ScriptField field, bool is_dark)
   {
      List<string> lines = [];

      if (actions.Count > 0)
      {
         lines.Add("var field_action_member : u8 map;");
      }

      if (actions.Any(action => action.asks))
      {
         lines.Add("var field_action_answer : u8 map 0..1;");
      }

      lines.AddRange(actions.Where(action => action.asks).Select(
         action => $"script field_action_ask_{action.name} {{ msg {quoted(action.prompt)}; " +
                   "yesno -> var(field_action_answer); close_msg; if var(field_action_answer) == 1 { call " +
                   $"{action.script}; }} }}"));
      lines.AddRange(field.flight_points.Select(point => $"flag flight_{point.name} : {permanent};"));

      if (field.has_escape)
      {
         lines.AddRange(escape_variables.Select(name => $"var {name} : u16 {permanent};"));
      }

      if (is_dark)
      {
         lines.Add($"var map_darkness : u8 map 0..{ScriptLanguage.MAX_DARKNESS + 1};");
      }

      return string.Join('\n', lines) + "\n";
   }

   private string step_effect_source(IReadOnlyList<StepEffect> effects)
   {
      string counters = string.Concat(effects.Select(
         effect => $"var step_effect_{effect.name} : u16 {permanent} 0..{effect.every - 1};\n"));
      return effects.All(effect => effect.script is null) ? counters
         : counters + "var step_effect_member : u8 map;\nvar step_effect_outcome : u8 map 0..3;\n";
   }

   /// <summary>The flags and variables the battle data's expressions read, and whether a field action does.</summary>
   private List<(string kind, string name, bool is_action)> game_references()
   {
      List<(string kind, string name, bool is_action)> references = [];
      IEnumerable<(string text, bool is_action)> texts =
         (game.battle?.field_actions ?? []).Select(action => (action.requires, true))
         .Concat((game.battle?.expressions() ?? []).Select(text => (text, false)));

      foreach ((string text, bool is_action) in texts)
      {
         foreach (System.Text.RegularExpressions.Match match in game_reference().Matches(text))
         {
            (string kind, string name) = (match.Groups[1].Value, match.Groups[2].Value);

            if (!references.Any(other => other.kind == kind && other.name == name))
            {
               references.Add((kind, name, is_action));
            }
         }
      }

      return references;
   }

   [System.Text.RegularExpressions.GeneratedRegex(
      @"(?<![A-Za-z0-9_.])(flag|var)\.([A-Za-z_][A-Za-z0-9_]*)")]
   private static partial System.Text.RegularExpressions.Regex game_reference();

   private (List<CompiledPlaceholder> placeholders, int name_bytes) compile_placeholders()
   {
      List<CompiledPlaceholder> found = [];
      int name_bytes = 0;

      foreach ((string name, PlaceholderBinding binding) in game.texts.bindings)
      {
         string where = $"placeholder {{{name}}}";

         switch (FieldTexts.KINDS[binding.kind])
         {
            case "name":
               found.Add(new CompiledPlaceholder(binding.kind, (long)binding.value, 0, name_bytes));
               name_bytes += 1 + (int)(long)binding.value;
               break;

            case "var":
               string variable = (string)binding.value;
               int id = variables.IndexOf(variable);

               if (id < 0)
               {
                  error($"{where}: unknown variable {JsonText.repr(variable)}");
               }

               used.Add(("var", variable));
               found.Add(new CompiledPlaceholder(binding.kind, 0, Math.Max(id, 0), 0));
               break;

            case "term":
               found.Add(new CompiledPlaceholder(
                            binding.kind, 0, 0, pool_text(game.texts.term_codes(where, binding.value, binding.form))));
               break;

            default:
               string role = (string)binding.value;
               found.Add(new CompiledPlaceholder(binding.kind, binding.slot, game.layout.roles[role].id,
                                                 game.texts.text_codes(role)));
               break;
         }
      }

      if (name_bytes > ushort.MaxValue)
      {
         error("the name slots take more than 64 KB");
      }

      return (found, name_bytes);
   }

   // -- scripts ---------------------------------------------------------------------------------------------------

   private ScriptCode compile_script(string name, ScriptNode script)
   {
      ScriptEmitter to = new(vm, note_op);
      ScriptCode code = new();
      uses_self = false;

      if (emit(to, script.nodes("body"), code))
      {
         to.op("End");
      }

      foreach ((int position, string label, ScriptNode? node) in to.branches)
      {
         if (to.labels.TryGetValue(label, out int target))
         {
            to.patch(position, target);
         }
         else if (to.jumps.Contains(position) && scripts.ContainsKey(label))
         {
            // The other script takes this one's place; nothing returns here.
            to.replace_op(position - 1, "Jump");
            to.patch(position, scripts.IndexOf(label));
            used.Add(("script", label));
            code.jumps.Add(label);
         }
         else
         {
            error($"unknown label {JsonText.repr(label)}", node ?? script);
         }
      }

      if (to.length > ushort.MaxValue)
      {
         error($"script {name} is {to.length} bytes; the limit is 65,535", script);
      }

      code.bytes = to.code();
      code.uses_self = uses_self;
      return code;
   }

   private void note_op(string op)
   {
      if (inputs.excluded.Contains(op) &&
          excluded_sites.Add((op, at_statement?.file ?? "", at_statement?.line ?? 0)))
      {
         error($"script op {op} is excluded by the game's exclusion manifest", at_statement);
      }
   }

   /// <summary>Refuses scripts that call themselves, and calls deeper than the machine's stack.</summary>
   private void check_calls()
   {
      Dictionary<string, List<string>> next = codes.ToDictionary(
         code => code.Key, code => code.Value.calls.Union(code.Value.jumps).Order(PythonText.order).ToList());
      Dictionary<string, int> depths = [];

      foreach (List<string> group in groups(next))
      {
         HashSet<string> members = group.ToHashSet();
         check_recursion(members, next);
         int depth = 1;

         foreach (string name in group)
         {
            depth = codes[name].calls.Where(other => !members.Contains(other))
                               .Select(other => 1 + depths.GetValueOrDefault(other)).Prepend(depth).Max();
            depth = codes[name].jumps.Where(other => !members.Contains(other))
                               .Select(other => depths.GetValueOrDefault(other)).Prepend(depth).Max();
         }

         group.ForEach(name => depths[name] = depth);
      }

      foreach ((string name, ScriptNode script) in scripts)
      {
         if (depths.GetValueOrDefault(name) > game.stack_depth)
         {
            error($"script {name} calls {depths[name]} deep; the VM stack holds {game.stack_depth_text} (stack_depth)",
                  script);
         }
      }
   }

   /// <summary>The scripts that reach each other, group by group, each after the groups it reaches.</summary>
   private List<List<string>> groups(Dictionary<string, List<string>> next)
   {
      Dictionary<string, int> index = [];
      Dictionary<string, int> low = [];
      HashSet<string> waiting = [];
      Stack<string> stack = [];
      List<List<string>> all = [];

      foreach (string root in scripts.Keys.Where(name => !index.ContainsKey(name)))
      {
         Stack<(string name, int step)> work = new([(root, 0)]);

         while (work.TryPop(out (string name, int step) at))
         {
            (string name, int step) = at;

            if (step == 0)
            {
               low[name] = index[name] = index.Count;
               stack.Push(name);
               waiting.Add(name);
            }

            if (step < next[name].Count)
            {
               string other = next[name][step];
               work.Push((name, step + 1));

               if (!index.TryGetValue(other, out int seen))
               {
                  work.Push((other, 0));
               }
               else if (waiting.Contains(other))
               {
                  low[name] = Math.Min(low[name], seen);
               }

               continue;
            }

            if (low[name] == index[name])
            {
               List<string> group = [];

               do
               {
                  group.Add(stack.Pop());
                  waiting.Remove(group[^1]);
               } while (group[^1] != name);

               all.Add(group);
            }

            if (work.TryPeek(out (string name, int step) parent))
            {
               low[parent.name] = Math.Min(low[parent.name], low[name]);
            }
         }
      }

      return all;
   }

   private void check_recursion(HashSet<string> members, Dictionary<string, List<string>> next)
   {
      foreach (string name in members.Order(PythonText.order))
      {
         if (codes[name].calls.Where(members.Contains).Order(PythonText.order).FirstOrDefault() is not string first)
         {
            continue;
         }

         // The shortest way back, for the message.
         Dictionary<string, string?> back = new() { [first] = null };
         Queue<string> queue = new([first]);

         while (!back.ContainsKey(name) && queue.TryDequeue(out string? current))
         {
            foreach (string other in next[current].Where(other => members.Contains(other) &&
                                                                  !back.ContainsKey(other)))
            {
               back[other] = current;
               queue.Enqueue(other);
            }
         }

         List<string> way = [name];

         for (string? step = back.GetValueOrDefault(name); step is not null; step = back.GetValueOrDefault(step))
         {
            way.Insert(1, step);
         }

         error($"recursion: {string.Join(" -> ", way)} -> {name} (scripts may not call themselves, directly or " +
               "indirectly; a goto to a script adds no depth)", scripts[name]);
         return;
      }
   }

   /// <summary>A script waits, or uses self switches, when one it runs does.</summary>
   private void spread_waits()
   {
      bool has_changed = true;

      while (has_changed)
      {
         has_changed = false;

         foreach (ScriptCode code in scripts.Keys.Select(name => codes[name]))
         {
            List<ScriptCode> reached = code.calls.Union(code.jumps).Select(name => codes[name]).ToList();
            bool waits = code.waits || reached.Any(other => other.waits);
            bool is_user = code.uses_self || reached.Any(other => other.uses_self);
            has_changed |= waits != code.waits || is_user != code.uses_self;
            (code.waits, code.uses_self) = (waits, is_user);
         }
      }
   }

   // -- maps ------------------------------------------------------------------------------------------------------

   private MapBuilder compile_maps()
   {
      MapBuilder built = new();

      foreach ((string name, ScriptNode map) in maps)
      {
         int first = built.triggers.Count;
         Dictionary<string, int> counts = ScriptLanguage.CONDITION_KINDS.ToDictionary(kind => kind, _ => 0);

         foreach (ScriptNode entry in map.nodes("entries"))
         {
            compile_trigger(built, name, entry, counts);
         }

         int most = vm.constant("kMaxTriggers");
         int count = built.triggers.Count - first;

         if (counts["on_frame"] > most)
         {
            error($"map {name} has {counts["on_frame"]} on_frame triggers; at most {most}", map);
         }

         if (count > byte.MaxValue)
         {
            error($"map {name} has {count} entries; at most 255", map);
         }

         built.maps.Add(new CompiledMapScripts(map_key(name), first, count, name));
      }

      if (built.triggers.Count > ushort.MaxValue || built.reads.Count > ushort.MaxValue)
      {
         error("too many map triggers or trigger dependencies in the bank (65,535 at most)");
      }

      return built;
   }

   private void compile_trigger(MapBuilder built, string map, ScriptNode entry, Dictionary<string, int> counts)
   {
      string target = entry.text("script")!;
      string kind = entry.text("kind")!;

      if (!scripts.ContainsKey(target))
      {
         error($"unknown script {JsonText.repr(target)}", entry);
         return;
      }

      used.Add(("script", target));

      if (kind != "on_frame" && codes[target].waits)
      {
         error($"{kind} script {target} waits (messages, menus, delays or waiting natives); it must run to its end " +
               "at once", entry);
      }

      int condition = NO_CONDITION;
      int first = built.reads.Count;

      if (entry.node("cond") is ScriptNode test)
      {
         counts[kind]++;
         condition = scripts.Count + built.conditions.Count;
         built.conditions.Add(($"{map}.{kind}.{counts[kind]}", compile_condition(test)));
         add_reads(built.reads, test, entry, kind == "on_frame");
      }

      built.triggers.Add(new CompiledTrigger(scripts.IndexOf(target), condition, first, built.reads.Count - first,
                                             vm.word("TriggerKind", kind)));
   }

   private byte[] compile_condition(ScriptNode test)
   {
      ScriptEmitter to = new(vm, note_op);
      string end = to.new_label();
      jump(to, test, end, false);
      to.op("TriggerTrue");
      to.place(end);
      to.op("End");

      foreach ((int position, string label, _) in to.branches)
      {
         to.patch(position, to.labels[label]);
      }

      return to.code();
   }

   private void add_reads(List<int> reads, ScriptNode test, ScriptNode entry, bool is_on_frame)
   {
      HashSet<(string kind, string name)> all = [];
      add_reads(test, all);
      List<string> dynamic = all.Where(part => part.kind == "dynamic").Select(part => part.name)
                                .Order(PythonText.order).ToList();
      int first = reads.Count;

      if (dynamic.Count > 0 && is_on_frame)
      {
         error("on_frame conditions are re-checked only when flags and variables change, so they cannot read " +
               $"{string.Join(", ", dynamic)}; use a parallel object instead", entry);
      }

      foreach ((string kind, string name) in all.OrderBy(part => part.kind, PythonText.order)
                                                .ThenBy(part => part.name, PythonText.order))
      {
         int id = kind == "flag" ? flag_order.IndexOf(name) : kind == "var" ? variables.IndexOf(name) : -1;

         if (id >= 0)
         {
            reads.Add(kind == "flag" ? id : READS_VARIABLE | id);
         }
      }

      int most = vm.constant("kMaxTriggerDeps");

      if (reads.Count - first > most)
      {
         error($"a trigger condition reads at most {most} flags and variables", entry);
      }

      if (reads.Count == first && is_on_frame)
      {
         warn("this condition reads no flag or variable: it is decided once, on entry", entry);
      }
   }

   private void warn_unused()
   {
      if (!game.warns_unused)
      {
         return;
      }

      foreach ((string kind, OrderedDictionary<string, ScriptNode> table) in new[] { ("flag", flags),
                                                                                     ("var", variables) })
      {
         foreach ((string name, ScriptNode node) in table)
         {
            if (!used.Contains((kind, name)) && inputs.world?.uses.Contains((kind, name)) != true)
            {
               warn($"{kind} {name} is never used", node);
            }
         }
      }
   }

   // -- the result ------------------------------------------------------------------------------------------------

   private CompiledScripts lay_out(MapBuilder built, List<CompiledPlaceholder> placeholders, int name_bytes)
   {
      List<int> flag_first = [0];

      foreach (string life in vm.lifetimes)
      {
         flag_first.Add(flag_first[^1] + flags.Values.Count(flag => flag.text("lifetime") == life));
      }

      List<int> flag_bytes = vm.lifetimes.Select((_, i) => (flag_first[i + 1] - flag_first[i] + BYTE_BITS - 1) /
                                                           BYTE_BITS).ToList();
      (Dictionary<string, int> offsets, List<int> var_bytes) = lay_out_variables(flag_bytes);
      List<byte> blob = [];
      List<CompiledScript> places = [];
      Dictionary<string, int> stored = [];

      foreach ((byte[] code, bool waits) in codes.Values.Select(code => (code.bytes, code.waits))
                                                 .Concat(built.conditions.Select(part => (part.code, false))))
      {
         string key = Convert.ToBase64String(code);

         if (!stored.TryGetValue(key, out int offset))
         {
            blob.AddRange(new byte[blob.Count % EVEN]);
            offset = blob.Count;
            stored[key] = offset;
            blob.AddRange(code);
         }

         places.Add(new CompiledScript(offset, code.Length, waits));
      }

      if (places.Count > ushort.MaxValue)
      {
         error("too many scripts (65,535 at most)");
      }

      return new CompiledScripts
      {
         code = blob.ToArray(), scripts = places,
         names = [.. scripts.Keys, .. built.conditions.Select(condition => condition.name)], text = text_pool,
         flag_first = flag_first, flag_bytes = flag_bytes, var_bytes = var_bytes,
         variables = variables.Select(variable => new CompiledVariable(
                                         (long)ranges[variable.Key].lowest, (long)ranges[variable.Key].highest,
                                         offsets[variable.Key],
                                         vm.word("Lifetime", variable.Value.text("lifetime")!),
                                         ranges[variable.Key].width)).ToList(),
         maps = built.maps.OrderBy(map => map.key).ToList(), triggers = built.triggers, reads = built.reads,
         flag_names = flag_order.Keys.ToList(), variable_names = variables.Keys.ToList(),
         natives = natives.Keys.ToList(), placeholders = placeholders, name_bytes = name_bytes,
         script_count = scripts.Count,
         self_users = codes.Where(code => code.Value.uses_self).Select(code => code.Key).ToList(),
      };
   }

   private (Dictionary<string, int> offsets, List<int> bytes) lay_out_variables(List<int> flag_bytes)
   {
      Dictionary<string, int> offsets = [];
      List<int> bytes = [];

      foreach (string life in vm.lifetimes)
      {
         int offset = 0;

         // The widest first: then none needs a gap before it.
         foreach (string name in variables.Where(variable => variable.Value.text("lifetime") == life)
                                          .Select(variable => variable.Key)
                                          .OrderByDescending(name => ranges[name].width))
         {
            offsets[name] = offset;
            offset += ranges[name].width;
         }

         if (offset > ushort.MaxValue || flag_bytes[bytes.Count] > ushort.MaxValue)
         {
            error($"the {life} bank is larger than 64 KB");
         }

         bytes.Add(offset);
      }

      return (offsets, bytes);
   }

   /// <summary>Checks the scripts and texts the battle data and the world name.</summary>
   private void check_game_scripts()
   {
      ScriptField? field = inputs.world?.field;
      string battle_file = manifest.text("battle") ?? "";

      foreach (FieldEffect effect in game.battle?.field_effects ?? [])
      {
         pool_text(encode(effect.label, "label", $"{battle_file}: field_effects: {effect.name}"));
      }

      foreach (FieldAction action in game.battle?.field_actions ?? [])
      {
         check_field_action(action, field);
      }

      foreach ((string kind, string name, bool is_action) in game_references())
      {
         if (!(kind == "flag" ? flags : variables).ContainsKey(name))
         {
            string reader = is_action ? field_action_file : $"{battle_file}: combine_methods";
            error($"{reader}: a requirement reads {kind}.{name}, which the scripts do not declare");
         }
      }

      foreach (FlightPoint point in field?.flight_points ?? [])
      {
         pool_text(encode(point.label, "label", $"{field_action_file}: flight point {point.name}"));
      }

      foreach (StepEffect effect in game.battle?.step_effects ?? [])
      {
         string where = $"{battle_file}: step_effects: {effect.name}";
         List<int> label = encode(effect.label, "label", where);
         check_script(effect.script, $"{where}: its script");
         pool_text(label);
      }

      if (game.battle?.has_eggs == true)
      {
         check_script(game.battle.hatch_script, "eggs: the hatch script");
      }

      foreach (string moment in game.battle?.contact_lists.Count > 0 ? ScriptBattle.CALL_EVENTS : [])
      {
         check_script(game.battle!.call_script(moment), $"calls: the {moment} script");
      }
   }

   private void check_script(string? name, string what)
   {
      if (name is not null && !scripts.ContainsKey(name))
      {
         error($"{what} {JsonText.repr(name)} is not declared");
      }
   }

   private void check_field_action(FieldAction action, ScriptField? field)
   {
      string where = $"{field_action_file}: {action.name}";
      List<int> label = encode(action.label, "label", where);
      (string list, IReadOnlyList<string>? names) = action.target switch
      {
         "behavior" => ("behaviors", field?.behaviors),
         "object" => ("object_kinds", field?.object_kinds),
         _ => ("map_tags", field?.map_tags),
      };

      if (action.target != ScriptBattle.TARGETS[0])
      {
         string target = $"its target {action.target} {JsonText.repr(action.target_name)}";

         if (names is null)
         {
            error($"{where}: {target} needs the manifest's world");
         }
         else if (!names.Contains(action.target_name!))
         {
            error($"{where}: {target} is not one of the world's {list} ({listed(names, "none")})");
         }
      }

      check_script(action.script, $"{where}: its script");
      pool_text(label);
   }

   /// <summary>The maps' part of the result while it is made.</summary>
   private sealed class MapBuilder
   {
      public List<CompiledMapScripts> maps { get; } = [];

      public List<CompiledTrigger> triggers { get; } = [];

      public List<int> reads { get; } = [];

      public List<(string name, byte[] code)> conditions { get; } = [];
   }
}

/// <summary>A compiled script, and what it runs.</summary>
internal sealed class ScriptCode
{
   /// <summary>The scripts it calls.</summary>
   public HashSet<string> calls { get; } = [];

   /// <summary>The scripts it goes on in.</summary>
   public HashSet<string> jumps { get; } = [];

   /// <summary>Whether it waits.</summary>
   public bool waits { get; set; }

   /// <summary>Whether it uses self switches.</summary>
   public bool uses_self { get; set; }

   /// <summary>The code.</summary>
   public byte[] bytes { get; set; } = [];
}
