/// The neutral, minimal battle data a new battle starts from: the editor's Blank template
/// (editor/capsule_studio/templates/blank). It compiles: one type, one trait, the hit points and no logic.
public enum BlankBattle
{
   private static let TEMPLATE = "blank"
   private static let VERSION = 1

   /// What a manifest made from the template says about where it is from.
   private static let ORIGIN: Json = ["template": ["id": .string(TEMPLATE), "version": .int(VERSION)]]

   /// A new battle manifest (the content), a new structure manifest and a new ruleset, each a copy to change.
   public static func battle() -> JsonObject { new(BATTLE) }
   public static func structure() -> JsonObject { new(STRUCTURE) }
   public static func ruleset() -> JsonObject { new(RULESET) }

   private static func new(_ text: String) -> JsonObject
   {
      // The texts below are constants of this file, which parse.
      let data = (try? JsonText.parse(text))?.object ?? JsonObject()
      data["editor"] = ORIGIN.copy()
      return data
   }

   private static let BATTLE = #"""
      {
        "schema": "capsule.battle/1",
        "id": "blank",
        "editor": {},
        "ruleset": "ruleset.json",
        "structure": "structure.json",
        "types": [{"name": "Plain", "color": 0}],
        "moves": [],
        "passives": [],
        "items": [],
        "traits": [{"name": "Neutral"}],
        "species": [],
        "presenters": [],
        "parties": [],
        "messages": {
          "appeared": "{user} appeared!",
          "party_challenge": "{party} wants to battle!",
          "send_out": "Go, {user}!",
          "party_sends": "{party} sent out {user}!",
          "come_back": "{user}, come back!",
          "used_move": "{user} used {move}!",
          "missed": "{user} missed!",
          "no_effect": "It has no effect on {target}.",
          "super_effective": "It's highly effective!",
          "not_very_effective": "It's barely effective.",
          "critical": "A critical hit!",
          "hit_count": "Hit {value} time(s)!",
          "fainted": "{user} is knocked out!",
          "stat_up": "{user}'s {stat} rose!",
          "stat_up2": "{user}'s {stat} rose a lot!",
          "stat_down": "{user}'s {stat} fell!",
          "stat_down2": "{user}'s {stat} fell a lot!",
          "stat_max": "{user}'s {stat} can't go higher!",
          "stat_min": "{user}'s {stat} can't go lower!",
          "confused": "{user} is dazed!",
          "confusion_hit": "{user} hurt itself in its daze!",
          "confusion_end": "{user} is no longer dazed!",
          "became_confused": "{user} became dazed!",
          "already_confused": "{user} is already dazed!",
          "flinched": "{user} hesitated!",
          "protected": "{target} is protected!",
          "protect_start": "{user} is guarding itself!",
          "recoil": "{user} is hurt by recoil!",
          "drained": "{user} lost energy!",
          "healed": "{user} recovered health!",
          "hp_full": "{user} is already at full health!",
          "failed": "It failed!",
          "no_target": "There was no target.",
          "passive": "[{user}'s {passive}]",
          "item_used": "{user}'s {item} activated!",
          "absorbed": "{user} absorbed it!",
          "exp_gained": "{user} gained {value} {@exp}!",
          "level_up": "{user} reached {@level} {value}!",
          "learned": "{user} learned {move}!",
          "not_learned": "{user} couldn't learn {move}.",
          "got_away": "Escaped!",
          "cant_escape": "Can't escape!",
          "escape_blocked": "There is no escape from this battle!",
          "party_defeated": "{party} was defeated!",
          "reward": "{@reward}: {value}",
          "out_of_creatures": "No one is left to fight!",
          "no_usable_move": "{user} has no moves left!",
          "blocked": "It didn't work on {user}!"
        }
      }
      """#

   private static let STRUCTURE = #"""
      {
        "schema": "capsule.structure/1",
        "editor": {},
        "monster_layout": {
          "party_size": 6,
          "move_slots": 4,
          "roles": ["species_key", "experience", "level", "moves", "trait", "current_hp", "primary_status"]
        },
        "stats": [
          {"name": "hp", "label": "Health", "formula": "stat_pool", "pool": true},
          {"name": "power", "label": "Power", "formula": "stat_other"},
          {"name": "guard", "label": "Guard", "formula": "stat_other"},
          {"name": "speed", "label": "Speed", "formula": "stat_other", "order": true}
        ],
        "resources": [
          {
            "name": "hp",
            "label": "Health",
            "scope": "battler",
            "stat": "hp",
            "empty": "faint",
            "persist": "current_hp"
          }
        ],
        "rules": {
          "stat_cap": 999,
          "level_max": 100,
          "rank_max": 1,
          "self_hit": {"power": 1, "category": "physical"},
          "fallback_move": null
        },
        "chart": {
          "tiers": [{"name": "normal", "q8": 256}],
          "combine": "multiply",
          "types_per_species": 1,
          "matchups": {}
        },
        "categories": [{"name": "physical", "offense": "power", "defense": "guard"}, {"name": "support"}],
        "statuses": [],
        "volatiles": [],
        "weathers": [],
        "side_conditions": [],
        "field_conditions": [],
        "move_flags": [],
        "growth": {"standard": "n*n"},
        "formats": [{"name": "Single", "sides": [[0], [1]], "range": "all", "layout": [[64, 92], [176, 52]]}],
        "learn": {"default_moves": "last_n_by_level"},
        "exp_policy": {"share": "faced"},
        "terms": {}
      }
      """#

   private static let RULESET = #"""
      {
        "schema": "capsule.ruleset/2",
        "editor": {},
        "constants": {"PERCENT": 100, "ESCAPE_ALWAYS": 256},
        "inputs": {
          "base": [1, 255],
          "gene": [0, 31],
          "training": [0, 255],
          "awaken": [0, 255],
          "level": [1, 100],
          "trait_pct": [100, 100],
          "power": [1, 1023],
          "attack": [1, 999],
          "defense": [1, 999],
          "yield": [0, 65535],
          "victor_level": [1, 100],
          "participants": [1, 24],
          "foe_rank": [0, 1],
          "outsider": [0, 1],
          "speed": [1, 999],
          "foe_speed": [1, 999],
          "attempts": [0, 255],
          "reward_base": [0, 65535]
        },
        "stat_formulas": {
          "stat_pool": {"expr": "base", "range": [1, 255]},
          "stat_other": {"expr": "base * trait_pct / PERCENT", "range": [1, 255]}
        },
        "formulas": {
          "damage_base": {
            "args": ["level", "power", "attack", "defense"],
            "expr": "max(1, power * attack / defense)",
            "range": [1, 65535]
          },
          "exp_gain": {"expr": "max(1, yield / participants)", "range": [1, 65535]},
          "reward": {"expr": "reward_base", "range": [0, 65535]},
          "escape_odds": {"expr": "ESCAPE_ALWAYS", "range": [0, 65535]}
        },
        "points": {},
        "pipelines": {
          "damage": [
            {
              "let": "d",
              "expr": "damage_base(level, move_power, offense_raw, defense_raw)",
              "range": [0, 65535]
            },
            {"let": "d", "expr": "type_scale(d)", "range": [0, 65535]},
            {"let": "damage", "expr": "max(d, 1)", "range": [1, 65535]}
          ],
          "self_hit": [
            {
              "let": "damage",
              "expr": "damage_base(level, move_power, offense_raw, defense_raw)",
              "range": [1, 65535]
            }
          ],
          "speed": [{"let": "speed", "expr": "speed_raw", "range": [1, "STAT_CAP"]}],
          "accuracy": [
            {"let": "chance", "expr": "move_accuracy"},
            {"let": "out_of", "expr": "PERCENT"},
            {"roll": "r", "span": "if(chance > 0 && chance < out_of, out_of, 0)"},
            {"let": "hit", "expr": "chance >= out_of || r < chance"}
          ],
          "crit": [{"let": "chance", "expr": "0"}, {"let": "out_of", "expr": "1"}, {"let": "crit", "expr": "0"}]
        }
      }
      """#
}
