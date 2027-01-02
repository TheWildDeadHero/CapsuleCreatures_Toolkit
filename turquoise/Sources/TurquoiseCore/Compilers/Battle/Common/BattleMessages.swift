/// A battle's messages and the words for its concepts (the engine's tools/battlec/texts.py).
public enum BattleMessages
{
   /// The engine's messages, in the order of their numbers.
   public static let MESSAGES = [
      "appeared", "party_challenge", "send_out", "party_sends", "come_back", "used_move", "missed", "no_effect",
      "super_effective", "not_very_effective", "critical", "hit_count", "fainted", "stat_up", "stat_up2",
      "stat_down", "stat_down2", "stat_max", "stat_min", "confused", "confusion_hit", "confusion_end",
      "became_confused", "already_confused", "flinched", "protected", "protect_start", "recoil", "drained",
      "healed", "hp_full", "failed", "no_target", "passive", "item_used", "absorbed", "exp_gained", "level_up",
      "learned", "not_learned", "got_away", "cant_escape", "escape_blocked", "party_defeated", "reward",
      "out_of_creatures", "no_usable_move", "blocked",
   ]

   /// The ones only a game's own logic says; a manifest may leave them out.
   public static let OPTIONAL_MESSAGES: Set = [
      "super_effective", "not_very_effective", "hit_count", "confused", "confusion_hit", "confusion_end",
      "became_confused", "already_confused", "flinched", "protected", "protect_start", "recoil", "drained",
      "healed", "hp_full",
   ]

   /// The ones every manifest gives.
   public static let REQUIRED_MESSAGES = MESSAGES.filter { !OPTIONAL_MESSAGES.contains($0) }

   /// Most messages of a battle.
   public static let MAX_MESSAGES = 255

   /// Message keys that are gone, with what replaced them.
   static let RETIRED_MESSAGES = [
      ("no_pp", "the message no_pp is no_usable_move now (a move is usable when its cost can be paid; " +
                "tools/battle_resources.py migrates a battle)"),
   ]

   /// Placeholders every message may use.
   public static let MESSAGE_BASE_ARGS: Set = ["user", "target"]

   /// The value a message carries.
   public static let MESSAGE_ARGS = [
      "party_challenge": "party", "party_sends": "party", "party_defeated": "party", "used_move": "move",
      "learned": "move", "not_learned": "move", "hit_count": "value", "exp_gained": "value", "level_up": "value",
      "reward": "value", "stat_up": "stat", "stat_up2": "stat", "stat_down": "stat", "stat_down2": "stat",
      "stat_max": "stat", "stat_min": "stat", "passive": "passive", "item_used": "item",
   ]

   /// The messages a manifest declares itself, in its order.
   public static func game_messages(_ messages: JsonObject) -> [String]
   {
      return messages.keys.filter { key in !MESSAGES.contains(key) && !RETIRED_MESSAGES.contains { $0.0 == key } }
   }

   /// The messages a manifest can name, at their numbers: nil where it leaves one out.
   public static func declared_messages(_ messages: JsonObject) -> [String?]
   {
      return MESSAGES.map { OPTIONAL_MESSAGES.contains($0) && !messages.has($0) ? nil : $0 } + game_messages(messages)
   }

   /// The codes of every message, at their numbers; nil where the manifest leaves one out.
   /// - Parameter extra: more placeholders by message.
   static func compile(_ value: Json, _ where_: String, _ texts: BattleTexts,
                       extra: [String: Set<String>] = [:]) throws -> [[Int]?]
   {
      guard let messages = value.object else
      {
         throw ManifestError("\(where_): messages must be an object")
      }

      if let (_, why) = RETIRED_MESSAGES.first(where: { messages.has($0.0) })
      {
         throw ManifestError("\(where_): \(why)")
      }

      let own = game_messages(messages)
      let bad = own.filter { !BattleChecks.is_lower_name($0) }

      guard bad.isEmpty else
      {
         throw ManifestError("\(where_): message key(s) \(BattleChecks.listed(bad.map(JsonText.repr))): a message " +
                             "the battle declares itself needs a lower-case identifier for its key")
      }

      let missing = REQUIRED_MESSAGES.filter { !messages.has($0) }

      guard missing.isEmpty else
      {
         throw ManifestError("\(where_): missing message(s) \(BattleChecks.listed(missing))")
      }

      guard MESSAGES.count + own.count <= MAX_MESSAGES else
      {
         throw ManifestError("\(where_): at most \(MAX_MESSAGES - MESSAGES.count) messages besides the engine's " +
                             "\(MESSAGES.count) (ids up to \(MAX_MESSAGES - 1); \(own.count) given)")
      }

      return try (MESSAGES + own).map { key in
         guard messages.has(key) else
         {
            return nil
         }

         var allowed = MESSAGE_BASE_ARGS.union(extra[key] ?? [])
         allowed.formUnion(MESSAGE_ARGS[key].map { [$0] } ?? [])
         return try texts.term_text(messages[key], "messages.\(key)", allowed)
      }
   }
}
