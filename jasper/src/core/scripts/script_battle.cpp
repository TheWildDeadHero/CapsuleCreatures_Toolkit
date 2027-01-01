/// @file
/// See script_battle.h.
#include "scripts/script_battle.h"

#include <algorithm>
#include <cctype>

#include "numbers.h"
#include "text.h"

namespace jasper
{

namespace
{

/// The engine's own roles, with the numbers they keep: name, number, bits of an element, elements.
const std::vector<ScriptBattle::Role> kEngineRoles = {
   {"species_key", 0, 32, 1},   {"seed", 1, 32, 1},           {"owner_id", 2, 16, 1},     {"experience", 4, 24, 1},
   {"level", 5, 8, 1},          {"moves", 6, 16, 4},          {"pp", 7, 7, 4},            {"pp_ups", 8, 2, 4},
   {"stat_genes", 9, 5, 6},     {"stat_training", 10, 8, 6},  {"stat_awaken", 11, 8, 6},  {"trait", 12, 5, 1},
   {"passive_selector", 13, 4, 1}, {"held_item", 14, 16, 1},  {"current_hp", 15, 16, 1},  {"primary_status", 16, 8, 1},
   {"nickname", 20, 8, 12},     {"text_language", 23, 8, 1}};

bool is_digit(char letter)
{
   return std::isdigit(static_cast<unsigned char>(letter)) != 0;
}

/// Whether a character may be part of a dotted name.
bool is_part(char letter)
{
   return std::isalnum(static_cast<unsigned char>(letter)) != 0 || letter == '_' || letter == '.';
}

} // namespace

const char* ScriptName::word_of(Kind kind)
{
   constexpr std::array<const char*, 4> kWords = {"flag", "var", "script", "native"};
   return kWords[static_cast<size_t>(kind)];
}

std::string ScriptBattle::FieldEffect::variable() const
{
   return "field_effect_" + name;
}

std::string ScriptBattle::FieldEffect::end_script() const
{
   return "field_effect_end_" + name;
}

std::string ScriptBattle::StepEffect::variable() const
{
   return "step_effect_" + name;
}

std::string ScriptBattle::FieldAction::asking_script() const
{
   return "field_action_ask_" + name;
}

ScriptBattle::ScriptBattle() : roles(kEngineRoles)
{
}

const ScriptBattle::Role* ScriptBattle::role(const std::string& name) const
{
   auto found = std::ranges::find(roles, name, &Role::name);
   return found != roles.end() ? &*found : nullptr;
}

std::vector<ScriptName> ScriptBattle::references(const std::vector<std::string>& expressions)
{
   std::vector<ScriptName> found;

   for (const std::string& text : expressions)
   {
      auto at = text.begin();

      while ((at = std::find_if(at, text.end(), is_part)) != text.end())
      {
         // A word and the points in it; "a.flag.x" reads no flag.
         auto end = std::find_if_not(at, text.end(), is_part);
         std::vector<std::string> parts = split(std::string(at, end), '.');
         at = end;

         if (parts.size() < kPairSize || parts[1].empty() || is_digit(parts[1].front()))
         {
            continue;
         }

         for (ScriptName::Kind kind : {ScriptName::Kind::Flag, ScriptName::Kind::Variable, ScriptName::Kind::Script,
                                       ScriptName::Kind::Native})
         {
            ScriptName name = {kind, parts[1]};

            if (parts[0] == ScriptName::word_of(kind) && std::ranges::find(found, name) == found.end())
            {
               found.push_back(std::move(name));
            }
         }
      }
   }

   return found;
}

} // namespace jasper
