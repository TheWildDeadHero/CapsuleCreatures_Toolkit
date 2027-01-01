using Jade.Core.Battles.Content;
using Jade.Core.Battles.Logic;
using Jade.Core.Battles.Structure;
using Jade.Core.Bestiaries;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Bestiaries;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles;

/// <summary>Everything that names a battle entry, to refuse its removal or to follow its new name.</summary>
internal static class BattleReferences
{
   /// <summary>The species key of the moves that can be taught.</summary>
   public const string TEACHABLE = "teachable";

   private const string MEMBERS = "members";
   private const string FORMS = "forms";
   private const string RULES = "rules";
   private const string IMMUNE = "immune_types";

   private static readonly string[] type_tables = [StatCompiler.CATEGORY_BY_TYPE_KEY, Categories.HIT_KEY];

   /// <summary>Finds what names an entry, and lets it follow a new name.</summary>
   /// <param name="project">The battle.</param>
   /// <param name="kind">The entry's kind.</param>
   /// <param name="old">Its name.</param>
   /// <param name="name">Its new name, or null to only look.</param>
   /// <returns>The places.</returns>
   public static List<string> follow(BattleProject project, string kind, string old, string? name = null)
   {
      JsonObject data = project.merged();
      List<string> found = [];
      new Follower(project, data, old, name, found).follow(kind);

      switch (kind)
      {
         case BattleKinds.MOVES:
            found.AddRange(StructureWords.follow_move(data, old, name));
            break;

         case BattleKinds.PASSIVES:
            found.AddRange(StructureWords.follow_passive(data, old, name));
            break;

         case BattleKinds.ITEMS:
            found.AddRange(StructureWords.follow_item(data, old, name));
            break;

         case BattleKinds.STATUSES when Recruit.follow_status(project, old, name):
            found.Add("recruit: status_bonus");
            break;

         default:
            break;
      }

      found.AddRange(CombineWords.follow_entry(data, kind, old, name));

      if (BattleKinds.of(kind).is_logic)
      {
         found.AddRange(LogicReferences.follow(project, [kind], old, name));
      }

      found.AddRange(project.plugins?.Invoke(kind, old, name, $"Rename {BattleKinds.singular(kind)} {old}") ?? []);
      return found;
   }

   // Walks the manifests' own fields, kind by kind.
   private sealed class Follower(BattleProject project, JsonObject data, string old, string? name, List<string> found)
   {
      public void follow(string kind)
      {
         switch (kind)
         {
            case BattleKinds.TYPES:
               types();
               break;

            case BattleKinds.CATEGORIES:
               categories();
               break;

            case BattleKinds.MOVES:
               moves();
               break;

            case BattleKinds.SPECIES:
               members((label, one) => one.follow("species", old, name, label, found));
               bestiary($"Rename species {old}", BestiaryUses.of_species);
               GrowthEdits.follow_species(data, old, name, found);
               break;

            case BattleKinds.PASSIVES:
               each_form("passives");
               break;

            case BattleKinds.ITEMS:
               items();
               break;

            case BattleKinds.TRAITS:
               members((label, one) => one.follow("trait", old, name, label, found));
               break;

            case BattleKinds.PRESENTERS:
               each(BattleKinds.PARTIES, "party", (label, one) => one.follow_list(kind, old, name, label, found));
               break;

            default:
               break;
         }
      }

      private void types()
      {
         each(BattleKinds.MOVES, "move", (label, one) => one.follow("type", old, name, label, found));
         each_form("types");
         each(BattleKinds.STATUSES, "status", (label, one) =>
         {
            one.follow_list(IMMUNE, old, name, label, found);
            one.follow("thawed_by_hit", old, name, label, found);
         });
         each(BattleKinds.WEATHERS, "weather", (label, one) => one.follow_list(IMMUNE, old, name, label, found));

         if (Chart.follow_type(data, old, name))
         {
            found.Add(Chart.KEY);
         }

         foreach (string table in type_tables)
         {
            if (data.child(table) is JsonObject rule && rule.ContainsKey(old))
            {
               found.Add(table);

               if (name is not null)
               {
                  rule.rename_key(old, name);
               }
            }
         }
      }

      private void categories()
      {
         each(BattleKinds.MOVES, "move", (label, one) => one.follow("category", old, name, label, found));
         data.child(RULES)?.child("self_hit").follow("category", old, name, "rules.self_hit.category", found);

         foreach (string table in type_tables)
         {
            foreach (string type in data.child(table)?.Keys.ToList() ?? [])
            {
               data.child(table).follow(type, old, name, $"{table} {type}", found);
            }
         }
      }

      private void moves()
      {
         each(BattleKinds.SPECIES, "species", (label, one) =>
         {
            foreach (JsonArray learned in (one.array("learnset") ?? []).OfType<JsonArray>())
            {
               if (learned.Count == Checks.PAIR && learned[1] is string move && move == old)
               {
                  found.Add($"{label} learnset");
                  learned[1] = name ?? old;
               }
            }
         });
         members((label, one) => one.follow_list("moves", old, name, label, found));
         data.child(RULES).follow("fallback_move", old, name, "rules.fallback_move", found);

         foreach (string key in new[] { TEACHABLE, "combine_moves" })
         {
            each(BattleKinds.SPECIES, "species",
                 (label, one) => one.follow_list(key, old, name, $"{label} {key}", found));
         }

         bestiary($"Rename move {old}", BestiaryUses.of_move);
      }

      // The game's bestiary names creatures and moves of the battle too.
      private void bestiary(string label, Func<JsonObject, string, string, string?, List<string>> follow)
      {
         if (old == name || BestiaryUses.file_for(project.battle.path, project.workspace) is not string path)
         {
            return;
         }

         Document document = project.follower(path, BestiaryFormat.SCHEMA);
         string file = Path.GetFileName(path);
         List<string> uses = follow(document.data, file, old, null);
         found.AddRange(uses);

         if (name is not null && uses.Count > 0)
         {
            document.edit(label, () => follow(document.data, file, old, name));
         }
      }

      private void items()
      {
         const string ITEM = "item";
         members((label, one) => one.follow(ITEM, old, name, label, found));
         each(BattleKinds.SPECIES, "species", (label, one) =>
         {
            foreach (JsonObject row in one.objects(UnownedItemEdits.KEY))
            {
               row.follow(ITEM, old, name, $"{label} {UnownedItemEdits.KEY}", found);
            }
         });
         each("shops", "shop", (label, one) => one.follow_list(BattleKinds.ITEMS, old, name, label, found));
         GrowthEdits.follow_item(data, old, name, found);
         each(BattleKinds.PARTIES, "party",
              (label, one) => one.follow_list(BattleKinds.ITEMS, old, name, $"{label} items", found));
         AiEdits.follow_item(project, old, name, found);
      }

      private void each(string list, string noun, Action<string, JsonObject> visit)
      {
         foreach (JsonObject one in data.objects(list))
         {
            visit($"{noun} {StructureWords.shown(one.get(Given.NAME))}", one);
         }
      }

      private void members(Action<string, JsonObject> visit)
      {
         each(BattleKinds.PARTIES, "party", (label, party) =>
         {
            foreach (JsonObject member in party.objects(MEMBERS))
            {
               visit(label, member);
            }
         });
      }

      // The species' own list, and that of each of its forms.
      private void each_form(string key)
      {
         each(BattleKinds.SPECIES, "species", (label, one) =>
         {
            one.follow_list(key, old, name, label, found);

            foreach (JsonObject form in one.objects(FORMS))
            {
               form.follow_list(key, old, name, $"{label} form {StructureWords.shown(form.get(Given.NAME))}", found);
            }
         });
      }
   }
}
