/// @file
/// See statement_palette.h.
#include "battles/logic/statement_palette.h"

#include <set>

#include "battles/entry_tools.h"
#include "battles/logic/logic_names.h"
#include "compilers/effects/effect_actions.h"
#include "compilers/effects/effect_formatter.h"
#include "text.h"

namespace jasper::battle_edits::statement_palette
{

namespace
{

constexpr const char* kMoveResources = "move_resources";

struct Entry
{
   std::string label;
   std::string text;   ///< Its source, with {LIST} for a name of the battle.
};

struct Group
{
   std::string name;
   std::vector<Entry> entries;
};

const std::vector<Group>& groups()
{
   static const std::vector<Group> kGroups = {
      {"Control",
         {
            {"if", "if holder.alive {}"},
            {"if / else", "if holder.alive {} else {}"},
            {"chance", "chance 1/2 {}"},
            {"odds", "if odds(1, 2) {}"},
            {"repeat", "repeat 2 max 2 {}"},
            {"for each", "for each in foes(holder) {}"},
         }},
      {"Values",
         {
            {"let", "let n = 0;"},
            {"assign", "holder.counter({volatiles}) = 1;"},
         }},
      {"Actions",
         {
            {"damage", "damage;"},
            {"damage_hp", "damage_hp target 1;"},
            {"heal", "heal holder 1;"},
            {"inflict", "inflict target {statuses};"},
            {"cure", "cure holder;"},
            {"stage", "stage target {stages} -1;"},
            {"volatile on", "vol_on target {volatiles};"},
            {"volatile off", "vol_off target {volatiles};"},
            {"weather", "weather {weathers} 5;"},
            {"switch", "switch holder;"},
            {"lock", "lock user;"},
            {"unlock", "unlock user;"},
            {"use move", "use_move user {moves};"},
            {"consume item", "consume_item holder;"},
            {"set types", "set_types holder {types};"},
            {"restore", "restore holder {resources};"},
            {"raise", "raise holder {move_resources} 1;"},
            {"stage (silent)", "stage target {stages} -1 silent;"},
            {"reset stages", "reset_stages target;"},
            {"delay", "delay target dealt 2;"},
            {"reward", "reward 1;"},
            {"end battle", "end_battle;"},
            {"delay hit", "delay_hit target 2 {delayed_hits};"},
            {"use move unless", "use_move user user.targeted_by unless {move_flags};"},
         }},
      {"Results",
         {
            {"modify", "modify by 1.5;"},
            {"immune", "immune;"},
            {"block", "block;"},
            {"absorb", "absorb;"},
            {"stop", "stop;"},
            {"fail", "fail;"},
            {"return", "return;"},
            {"yield", "yield;"},
            {"ask", "ask switch_target holder into picked;"},
         }},
      {"Presentation",
         {
            {"text", "text {texts};"},
            {"say", "say {messages} at holder;"},
            {"announce", "announce;"},
            {"cue", "cue {cues};"},
         }},
      {"Growth",
         {
            {"form", "form holder {forms};"},
            {"transform", "transform holder;"},
            {"train", "train holder {stats} 1;"},
         }},
      {"Field",
         {
            {"start field effect", "field_effect start {field_effects} 100;"},
            {"encounter rate", "encounter_rate 3 2;"},
            {"encounter levels", "encounter_levels 1 1;"},
            {"level bias", "encounter_level_bias 1;"},
            {"skip below", "encounter_skip_below holder.level;"},
            {"prefer type", "encounter_type {types} 1 2;"},
            {"reroll", "encounter_reroll;"},
            {"step effect runs", "if field.step_effect == {step_effects} {}"},
            {"lose resource", "holder.resource({resources}) -= 1;"},
         }},
      {"Combination",
         {
            {"method runs", "if field.combine_method == {combine_methods} {}"},
            {"item given", "if field.combine_item({combine_items}) == {items} {}"},
            {"inherit", "inherit {roles} from input.1;"},
            {"inherit pick", "inherit_pick {roles} 3;"},
            {"inherit odds", "inherit_odds {roles} from input.1 1 2;"},
            {"inherit add", "inherit_add {roles} 1;"},
            {"refuse", "fail;"},
         }},
   };
   return kGroups;
}

/// The least an action needs.
std::string start_of(const effects::ActionSpec& action)
{
   using Kind = effects::ActionPart::Kind;
   std::string text = action.name;

   for (const effects::ActionPart& part : action.parts)
   {
      switch (part.kind)
      {
      case Kind::Subject:
         text += " holder";
         break;

      case Kind::Side:
         text += " side(holder)";
         break;

      case Kind::Id:
         text += " {" + part.list + "}";
         break;

      case Kind::Expression:
      case Kind::Expressions:
         text += " 1";
         break;

      default:
         break;
      }
   }

   return text + ";";
}

/// Puts the first name of each list into a template; nothing when a list it needs is empty.
std::optional<std::string> filled(std::string text, const NameLists& names)
{
   for (const auto& [key, list] : names)
   {
      std::string slot = "{" + key + "}";

      if (text.find(slot) == std::string::npos)
      {
         continue;
      }

      if (list.empty())
      {
         return std::nullopt;
      }

      text = replaced(text, slot, effects::format_id(list[0]));
   }

   return text;
}

} // namespace

std::vector<StatementTemplate> all(const BattleProject& project)
{
   NameLists names = logic_names::lists(project);
   json::Object data = project.merged();
   std::vector<std::string> move_resources;

   for (const json::Object* one : data.objects("resources"))
   {
      if (one->get("scope").is("move") && has_name(*one))
      {
         move_resources.push_back(*one->text(kName));
      }
   }

   names.set(kMoveResources, std::move(move_resources));
   std::vector<StatementTemplate> found;
   std::set<std::string> covered;

   for (const Group& group : groups())
   {
      for (const Entry& entry : group.entries)
      {
         std::string word = split_once(entry.text, ' ').first;
         covered.insert(word.substr(0, word.find(';')));
         found.push_back({.group = group.name, .label = entry.label, .text = filled(entry.text, names)});
      }
   }

   for (const auto& [name, action] : effects::actions())
   {
      if (!covered.contains(name))
      {
         found.push_back({.group = "More actions", .label = replaced(name, "_", " "),
                          .text = filled(start_of(action), names)});
      }
   }

   return found;
}

} // namespace jasper::battle_edits::statement_palette
