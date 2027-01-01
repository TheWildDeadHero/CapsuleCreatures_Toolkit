using Jade.Core.Battles.Structure;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;

namespace Jade.Core.Battles.Content;

/// <summary>Parties with lists of flags for the foes' choices, as older versions wrote them (the engine's
/// tools/battle_ai.py).</summary>
internal static class OldAiFlags
{
   private const string PARTIES = "parties";
   private const string PROFILES = "ai_profiles";
   private const string AI = "ai";
   private const string BASIC = "basic";

   private static readonly string[] flags = ["damage", "avoid_useless", "status", "save_resources"];
   private static readonly string[] always = ["noise", "status_move"];
   private static readonly string[] order =
      ["noise", "damage", "avoid_useless", "status", "status_move", "save_resources"];

   /// <summary>The parties that still have flags.</summary>
   public static List<string> parties(BattleProject project)
   {
      return project.data_of(PARTIES).objects(PARTIES).Where(one => one.array(AI) is not null)
                    .Select(one => Checks.shown(one.get("name"))).ToList();
   }

   /// <summary>Turns the flags into profiles; nothing when the battle has profiles.</summary>
   /// <returns>What changed.</returns>
   /// <exception cref="ManifestError">A flag is unknown.</exception>
   public static List<string> migrate(BattleProject project)
   {
      JsonObject content = project.data_of(PARTIES);

      if (content.ContainsKey(PROFILES))
      {
         return [];
      }

      OrderedDictionary<string, JsonArray> profiles = new() { [BASIC] = rules_of([]) };
      List<string> notes = [];
      JsonArray made = JsonValues.copy(content.array(PARTIES)) as JsonArray ?? [];

      foreach ((int i, JsonObject party) in made.objects().Index())
      {
         if (party.get(AI, new JsonArray()) is not JsonArray given)
         {
            continue;
         }

         string name = profile_name(given);

         try
         {
            profiles[name] = rules_of(given);
         }
         catch (ManifestError error)
         {
            throw new ManifestError($"parties[{i}].ai: {error.Message}");
         }

         party.put(AI, given.Count > 0 ? name : null);
         notes.Add($"party {JsonText.repr(party.get("name", (long)i))}: ai {JsonText.repr(given)} -> profile " +
                   Checks.quote(name));
      }

      notes.Add($"ai_profiles: {string.Join(", ", profiles.Keys)}");
      project.guarded(() =>
      {
         content[PROFILES] = new JsonArray(profiles.Select(one => profile(one.Key, one.Value)));
         content[PARTIES] = made;
      });
      return notes;
   }

   private static JsonObject profile(string name, JsonArray rules)
   {
      JsonObject made = new() { ["name"] = name };
      made.put("default", name == BASIC ? true : null);
      made["rules"] = rules;
      return made;
   }

   private static string profile_name(JsonArray given)
   {
      string name = string.Join('_', flags.Where(flag => given.Contains(flag)));
      return name.Length > 0 ? name : BASIC;
   }

   private static JsonArray rules_of(JsonArray given)
   {
      foreach (object? one in given)
      {
         if (Checks.position(flags, one) < 0)
         {
            throw new ManifestError($"unknown AI flag {JsonText.repr(one)} (flags: {string.Join(", ", flags)})");
         }
      }

      return new JsonArray(order.Where(rule => always.Contains(rule) || given.Contains(rule))
                                .Select(rule => new JsonObject { ["rule"] = rule }));
   }
}
