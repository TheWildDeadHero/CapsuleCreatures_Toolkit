/// @file
/// See battle_messages.h.
#include "compilers/battles/battle_messages.h"

#include <utility>

#include "collections.h"
#include "compilers/battle_terms.h"

namespace jasper::battles::battle_messages
{

namespace
{

/// Placeholders every message may use.
const std::vector<std::string> kBaseArguments = {"user", "target"};

/// The further placeholder of the messages that carry something.
const std::map<std::string, std::string> kMessageArguments = {
   {"party_challenge", "party"}, {"party_sends", "party"}, {"party_defeated", "party"}, {"used_move", "move"},
   {"learned", "move"}, {"not_learned", "move"}, {"hit_count", "value"}, {"exp_gained", "value"},
   {"level_up", "value"}, {"reward", "value"}, {"stat_up", "stat"}, {"stat_up2", "stat"}, {"stat_down", "stat"},
   {"stat_down2", "stat"}, {"stat_max", "stat"}, {"stat_min", "stat"}, {"passive", "passive"}, {"item_used", "item"}};

} // namespace

const std::vector<std::string>& messages()
{
   static const std::vector<std::string> kMessages = {
      "appeared", "party_challenge", "send_out", "party_sends", "come_back", "used_move", "missed", "no_effect",
      "super_effective", "not_very_effective", "critical", "hit_count", "fainted", "stat_up", "stat_up2", "stat_down",
      "stat_down2", "stat_max", "stat_min", "confused", "confusion_hit", "confusion_end", "became_confused",
      "already_confused", "flinched", "protected", "protect_start", "recoil", "drained", "healed", "hp_full",
      "failed", "no_target", "passive", "item_used", "absorbed", "exp_gained", "level_up", "learned", "not_learned",
      "got_away", "cant_escape", "escape_blocked", "party_defeated", "reward", "out_of_creatures", "no_usable_move",
      "blocked"};
   return kMessages;
}

const std::vector<std::string>& optional_messages()
{
   static const std::vector<std::string> kMessages = {
      "super_effective", "not_very_effective", "hit_count", "confused", "confusion_hit", "confusion_end",
      "became_confused", "already_confused", "flinched", "protected", "protect_start", "recoil", "drained", "healed",
      "hp_full"};
   return kMessages;
}

std::vector<std::string> required_messages()
{
   return without(messages(), optional_messages());
}

json::Object compile_terms(const json::Value& value, const std::string& where)
{
   json::Object words;

   for (const auto& [concept_name, term] : battle_terms::compile(value, where))
   {
      words.set(concept_name, json::Object{{kOneForm, term.one}, {kManyForm, term.many}});
   }

   return words;
}

std::vector<std::string> game_messages(const json::Value& given)
{
   std::vector<std::string> keys = given.object() != nullptr ? given.object()->keys() : std::vector<std::string>();
   return kept(keys, [](const std::string& key) { return !contains(messages(), key) && key != kRetiredMessage; });
}

std::vector<std::string> declared_messages(const json::Value& given)
{
   std::vector<std::string> names;

   for (const std::string& key : messages())
   {
      bool is_there = !contains(optional_messages(), key) ||
                      (given.object() != nullptr && given.object()->contains(key));
      names.push_back(is_there ? key : kAbsent);
   }

   append(names, game_messages(given));
   return names;
}

std::vector<std::string> present(const std::vector<std::string>& names)
{
   return kept(names, [](const std::string& name) { return !name.empty(); });
}

std::vector<std::optional<Codes>> compile(const json::Value& value, const std::string& where, const BattleTexts& texts,
                                          const MessageArguments& more)
{
   const json::Object* given = value.object();

   if (given == nullptr)
   {
      refuse(where, ": messages must be an object");
   }

   if (given->contains(kRetiredMessage))
   {
      refuse(where, ": ", kRetiredMessageWhy);
   }

   std::vector<std::string> own = game_messages(value);
   std::vector<std::string> bad = kept(own, [](const std::string& key) { return !is_identifier(key); });

   if (!bad.empty())
   {
      refuse(where, ": message key(s) ", names_joined(bad, [](const std::string& key) { return quote(key); }),
             ": a message the battle declares itself needs a lower-case identifier for its key");
   }

   std::vector<std::string> missing = without(required_messages(), given->keys());

   if (!missing.empty())
   {
      refuse(where, ": missing message(s) ", join(missing, ", "));
   }

   int engine_count = count_of(messages());

   if (engine_count + count_of(own) > kMaxMessages)
   {
      refuse(where, ": at most ", kMaxMessages - engine_count, " messages besides the engine's ", engine_count,
             " (ids up to ", kMaxMessages - 1, "; ", own.size(), " given)");
   }

   std::vector<std::string> keys = messages();
   append(keys, own);
   std::vector<std::optional<Codes>> found;

   for (const std::string& key : keys)
   {
      found.push_back(given->contains(key) ? std::optional(texts.term_text(given->get(key), "messages." + key,
                                                                           arguments(key, more)))
                                           : std::nullopt);
   }

   return found;
}

std::vector<std::string> arguments(const std::string& name, const MessageArguments& more)
{
   std::vector<std::string> found = kBaseArguments;

   if (auto carried = kMessageArguments.find(name); carried != kMessageArguments.end())
   {
      found.push_back(carried->second);
   }

   if (auto further = more.find(name); further != more.end())
   {
      append(found, further->second);
   }

   return found;
}

} // namespace jasper::battles::battle_messages
