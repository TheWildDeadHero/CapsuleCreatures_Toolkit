using Jade.Core.Battles;
using Jade.Core.Battles.Logic;
using Jade.Core.Compilers.Effects;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Logic;

/// <summary>The handlers of an owner: when they run, their order, and what they need of the effect machine.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class LogicHandlersPart(EffectsPanel panel)
{
   private const string HANDLERS = "handlers";
   private const string BODY = "body";
   private const string POINT = "point";
   private const string PHASE = "phase";
   private const string ON = "on";
   private const string REPEATS_TIP =
      "switch_in: also runs once per foe on the field; try_switch: runs when a foe of the holder switches out or " +
      "runs (a foe's trap), not for the holder's own";

   private (string member, string name)? choice;
   private bool repeats;

   private JsonArray all => panel.tree?.array(HANDLERS) ?? [];

   private JsonObject? current
   {
      get => panel.handler is int at && at < all.Count ? all[at] as JsonObject : null;
   }

   /// <summary>Takes the hook of the picked handler into the fields.</summary>
   public void follow()
   {
      if (current is JsonObject handler && LogicOwners.MEMBERS.FirstOrDefault(handler.ContainsKey) is string member)
      {
         choice = (member, handler.text(member) ?? "");
         repeats = handler.get(EffectHooks.PER_FOE) is true;
      }
   }

   /// <summary>The handlers with their fields.</summary>
   public Node node(BattleProject battle)
   {
      List<ListEntry> entries = all.objects().Index().Where(one => one.Item.text("stmt") != "comment")
         .Select(one => new ListEntry(new NodePath(HANDLERS, one.Index).text, EffectFormatter.handler_head(one.Item)))
         .ToList();
      string? now = panel.handler is int at ? new NodePath(HANDLERS, at).text : null;
      return new Column(
         new Label("Handlers", TextStyle.Heading),
         new EntryList(entries, now, id => panel.select(new NodePath(id))) { key = HANDLERS, weight = 1 },
         Fields.row(button("Up", () => move(-1), "Run it earlier"), button("Down", () => move(1), "Run it later"),
                    button("Remove", remove, "Remove the selected handler")),
         hooks(battle), new Group("Budget of the handler", budget(battle)));
   }

   private Button button(string label, Action click, string tip)
   {
      return new Button(label, click) { enabled = panel.is_editable && panel.handler is not null, tip = tip };
   }

   private Group hooks(BattleProject battle)
   {
      List<HookChoice> hooks = panel.owner is (string kind, _) ? LogicCatalog.hooks(kind) : [];
      List<PointChoice> points = panel.owner is null ? [] : LogicCatalog.points(battle);
      List<(string member, string name, string text)> choices =
      [
         .. hooks.Select(one => (one.is_phase ? PHASE : ON, one.name, one.text)),
         .. points.Select(one => (POINT, one.name, one.text)),
      ];
      int at = choices.FindIndex(one => (one.member, one.name) == choice);
      choice = at < 0 && choices.Count > 0 ? (choices[0].member, choices[0].name) : choice;
      at = choices.Count == 0 ? -1 : Math.Max(at, 0);
      bool can_repeat = hooks.Any(one => one.can_repeat && one.name == choice?.name);
      return new Group("Hook / point", new Column(
         new Choice(null, choices.Select(one => one.member == PHASE ? one.name : $"{one.member} {one.name}").ToList(),
                    at,
                    to => take(choices[to].member, choices[to].name))
         {
            key = "hook", tip = "The hook, move phase or ruleset point the handler runs on",
         },
         choices.Count == 0 ? null : new Label(choices[at].text) { selectable = true },
         new Check("per_foe (for each foe)", can_repeat && repeats, set_repeats)
         {
            enabled = panel.is_editable && can_repeat, tip = REPEATS_TIP,
         },
         Fields.row(
            new Button("Add handler", add)
            {
               enabled = panel.is_editable, tip = "Add a handler on the hook, phase or point picked above",
            },
            button("Set hook", set_hook, "Move the selected handler to the hook, phase or point picked above"))));
   }

   private void take(string member, string name)
   {
      choice = (member, name);
      panel.refresh();
   }

   private void add()
   {
      if (choice is not (string member, string name))
      {
         return;
      }

      JsonObject handler = new() { [member] = name, [BODY] = new JsonArray() };

      if (repeats && EffectHooks.PER_FOE_HOOKS.Contains(name))
      {
         handler[EffectHooks.PER_FOE] = true;
      }

      panel.change("Add handler", tree =>
      {
         JsonArray list = tree.array_or_new(HANDLERS);
         list.Add(handler);
         return new NodePath(HANDLERS, list.Count - 1);
      });
   }

   private void set_hook()
   {
      if (choice is (string member, string name))
      {
         change("Set hook", handler =>
         {
            LogicOwners.MEMBERS.Append(EffectHooks.PER_FOE).ToList().ForEach(key => handler.Remove(key));
            handler[member] = name;
         });
      }
   }

   private void set_repeats(bool given)
   {
      repeats = given;

      if (choice is not (string member, string name) || current?.text(member) != name)
      {
         panel.refresh();
         return;
      }

      change("per_foe", handler =>
      {
         handler.Remove(EffectHooks.PER_FOE);

         if (given)
         {
            handler[EffectHooks.PER_FOE] = true;
         }
      });
   }

   private void change(string label, Action<JsonObject> change)
   {
      if (panel.handler is int at)
      {
         panel.change(label, tree =>
         {
            change((JsonObject)tree.array(HANDLERS)![at]!);
            return new NodePath(HANDLERS, at);
         });
      }
   }

   private void remove()
   {
      if (panel.handler is int at)
      {
         panel.change("Remove handler", tree =>
         {
            tree.array(HANDLERS)!.RemoveAt(at);
            return new NodePath(HANDLERS, 0);
         });
      }
   }

   private void move(int by)
   {
      if (panel.handler is int at && at + by >= 0 && at + by < all.Count)
      {
         panel.change("Move handler", tree =>
         {
            JsonArray list = tree.array(HANDLERS)!;
            (list[at], list[at + by]) = (list[at + by], list[at]);
            return new NodePath(HANDLERS, at + by);
         });
      }
   }

   private Node budget(BattleProject battle)
   {
      if (!panel.is_editable || panel.handler is not int at)
      {
         return Fields.note("stack: -\nevents: -");
      }

      if (LogicCheck.budgets(battle, panel.owner_id) is not List<HandlerBudget> budgets)
      {
         return Fields.note("Fix the logic's errors to see its budget.");
      }

      if (budgets.Find(one => one.index == at) is not HandlerBudget found)
      {
         return Fields.note("stack: -\nevents: -");
      }

      string engine = EffectHooks.find(current?.text(ON) ?? current?.text(PHASE))?.draws ?? "";
      return new Label(string.Join('\n',
         $"stack {found.stack} / {EffectLimits.STACK}", $"events {found.events} / {found.events_limit}",
         (found.draws ? "may draw random numbers" : "draws nothing itself") +
         (engine.Length > 0 ? $"; the engine: {engine}" : ""),
         (found.yields ? "events per step (it may yield)" : "events per run (no yield)") + (found.asks ? ", asks" : ""),
         $"locals {found.locals} / {EffectLimits.LOCALS}")) { key = "budget" };
   }
}
