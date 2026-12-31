using Jade.Core.Battles;
using Jade.Core.Battles.Logic;
using Jade.Core.Compilers.Effects;
using Jade.Core.Documents;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Logic;

/// <summary>The owners of effect logic: moves, items and the like, with or without logic.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class LogicOwnersPart(EffectsPanel panel)
{
   private const string ANY_HOOK = "(any hook)";
   private const string NO_LOGIC = "(no logic)";
   private static readonly IReadOnlyList<string> groupings = ["By kind", "By source file"];

   private static readonly Dictionary<string, string> titles = new()
   {
      ["move"] = "Moves", ["passive"] = "Passives", ["item"] = "Items", ["status"] = "Statuses",
      ["weather"] = "Weathers", ["volatile"] = "Volatiles", ["side_condition"] = "Side conditions",
      ["field_condition"] = "Field conditions", ["global"] = "Global rules",
   };

   private int grouping;
   private bool only_with_logic = true;
   private string hook = ANY_HOOK;
   private BattleProject? read_from;

   /// <summary>The owners as of when the sources last parsed.</summary>
   public List<OwnerRow> rows { get; private set; } = [];

   /// <summary>Reads the owners; says whether every source parses.</summary>
   public bool read(BattleProject battle)
   {
      if (!ReferenceEquals(read_from, battle))
      {
         read_from = battle;
         rows = [];
      }

      try
      {
         rows = LogicOwners.all(battle);
         return true;
      }
      catch (DocumentError)
      {
         return false;
      }
   }

   /// <summary>An owner's row, or null when it has no logic.</summary>
   public OwnerRow? row_of(string kind, string name) => rows.Find(one => one.kind == kind && one.name == name);

   /// <summary>Finds an owner by "kind:name" or its name; shows those without logic when it has none.</summary>
   public (string kind, string name)? find(BattleProject battle, string wanted)
   {
      read(battle);
      int at = wanted.IndexOf(':');
      (string? kind, string name) = at > 0 && LogicOwners.KINDS.Contains(wanted[..at])
         ? (wanted[..at], wanted[(at + 1)..]) : (null, wanted);
      kind ??= rows.Find(one => one.name == name)?.kind;

      if (kind is null)
      {
         return null;
      }

      if (row_of(kind, name) is not null)
      {
         return (kind, name);
      }

      if (kind == EffectHooks.GLOBAL || !LogicOwners.entry_names(battle, kind).Contains(name))
      {
         return null;
      }

      only_with_logic = false;
      hook = ANY_HOOK;
      return (kind, name);
   }

   /// <summary>The owners with their filters and buttons.</summary>
   public Node node(BattleProject battle)
   {
      List<string> hooks =
      [
         ANY_HOOK, .. LogicCatalog.hooks().Select(one => one.name)
                                  .Concat(LogicCatalog.points(battle).Select(one => one.name)).Distinct(),
      ];
      hook = hooks.Contains(hook) ? hook : ANY_HOOK;
      bool has_logic = panel.owner is (string kind, string name) && row_of(kind, name) is not null;
      return new Column(
         new Choice(null, groupings, grouping, to => set(() => grouping = to)) { key = "grouping" },
         new Check("Has logic", only_with_logic, to => set(() => only_with_logic = to))
         {
            tip = "Off: every entry of the battle data; the ones without logic are grey",
         },
         Choice.of(null, hooks, hook, to => set(() => hook = to)) with
         {
            key = "hook filter", tip = "Only owners with a handler on this hook, phase or point",
         },
         new EntryList(groups(battle), panel.owner is null ? null : panel.owner_id, pick) { key = "owners",
                                                                                           weight = 1 },
         new Button("Add logic", add)
         {
            enabled = panel.owner is not null && !has_logic && panel.is_read,
            tip = "Give the selected entry an empty logic block",
         },
         new Button("Add global rule...", add_global) { enabled = panel.is_read, tip = "Logic of the game's own" },
         new Button("Remove logic", remove) { enabled = panel.is_editable, tip = "Remove the selected owner's logic" },
         new Button("Give to...", rename)
         {
            enabled = panel.is_editable, tip = "Give this logic to another entry of the same kind",
         });
   }

   private void set(Action change)
   {
      change();
      panel.refresh();
   }

   private void pick(string id)
   {
      int at = id.IndexOf(':');
      panel.show(id[..at], id[(at + 1)..]);
   }

   private List<ListEntry> groups(BattleProject battle)
   {
      bool by_file = grouping == 1;
      List<(string kind, string name, string? file, int handlers)> shown = found(battle);
      IEnumerable<string> keys = by_file ? battle.effects.Keys.Append(NO_LOGIC) : LogicOwners.KINDS;
      return keys.Select(key => (key, inside: shown.Where(one => (by_file ? one.file ?? NO_LOGIC : one.kind) == key)
                                                   .ToList()))
         .Where(one => one.key != NO_LOGIC || one.inside.Count > 0)
         .Select(one => new ListEntry($"group {one.key}", by_file ? one.key
                                      : titles.GetValueOrDefault(one.key, one.key))
         {
            detail = $"{one.inside.Count}", selectable = false,
            entries = one.inside.Select(row => new ListEntry($"{row.kind}:{row.name}",
                                                             by_file ? $"{row.kind} {row.name}" : row.name)
            {
               detail = row.file is null ? null : $"{row.handlers}", tip = row.file ?? "no logic yet (Add logic)",
               style = row.file is null ? TextStyle.Muted : TextStyle.Normal,
            }).ToList(),
         }).ToList();
   }

   private List<(string kind, string name, string? file, int handlers)> found(BattleProject battle)
   {
      IEnumerable<OwnerRow> with_logic = rows;

      if (hook != ANY_HOOK)
      {
         Dictionary<(string kind, string name), List<string>> members = panel.is_read
            ? LogicOwners.member_names(battle) : [];
         with_logic = rows.Where(one => members.GetValueOrDefault((one.kind, one.name))?.Contains(hook) == true);
      }

      List<(string, string, string?, int)> shown =
         with_logic.Select(one => (one.kind, one.name, (string?)one.file, one.handlers)).ToList();

      if (!only_with_logic && hook == ANY_HOOK)
      {
         shown.AddRange(from kind in LogicOwners.KINDS
                        where kind != EffectHooks.GLOBAL
                        from name in LogicOwners.entry_names(battle, kind)
                        where row_of(kind, name) is null
                        select (kind, name, (string?)null, 0));
      }

      return shown;
   }

   private void add()
   {
      if (panel.owner is (string kind, string name))
      {
         panel.edit("Add logic", () => LogicOwners.add(panel.project, kind, name));
      }
   }

   private void add_global()
   {
      panel.ask_name("Add global rule", "", name =>
      {
         if (panel.edit("Add logic", () => LogicOwners.add(panel.project, EffectHooks.GLOBAL, name)))
         {
            panel.pick($"{EffectHooks.GLOBAL}:{name}");
         }
      });
   }

   private void remove() => panel.edit("Remove logic", () => LogicOwners.remove(panel.project, panel.owner_id));

   private void rename()
   {
      if (panel.owner is not (string kind, string name))
      {
         return;
      }

      if (kind == EffectHooks.GLOBAL)
      {
         panel.ask_name("Rename global rule", name, give, "New name:");
         return;
      }

      List<string> free = LogicOwners.entry_names(panel.project, kind).Where(one => row_of(kind, one) is null).ToList();

      if (free.Count == 0)
      {
         panel.report($"Give to: every {kind} has logic already");
      }
      else
      {
         panel.ask_one("Give logic to", $"The {kind} that gets {name}'s logic:", free, give);
      }
   }

   private void give(string name)
   {
      string id = panel.owner_id;

      if (panel.edit("Rename logic", () =>
          {
             LogicOwners.rename(panel.project, id, name);
             panel.renamed(name);
          }))
      {
         panel.pick(panel.owner_id);
      }
   }
}
