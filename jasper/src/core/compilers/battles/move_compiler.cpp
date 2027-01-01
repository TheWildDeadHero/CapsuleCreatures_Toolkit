/// @file
/// See move_compiler.h.
#include "compilers/battles/move_compiler.h"

#include <algorithm>

#include "collections.h"
#include "compilers/effects/effect_tree.h"

namespace jasper::battles::move_compiler
{

namespace
{

constexpr const char* kDamage = "damage";
constexpr const char* kInflict = "inflict";
constexpr const char* kHandlers = "handlers";
constexpr const char* kUses = "pp";
constexpr int64_t kShareShift = 8;    ///< A share of the hit points is of 256.

std::vector<const json::Object*> statements_of(const json::Object& owner)
{
   std::vector<const json::Object*> found;

   for (const json::Object* handler : owner.objects(kHandlers))
   {
      append(found, effects::all_statements(handler->array("body")));
   }

   return found;
}

/// @return what a statement is, if it has a statement's kind
std::string kind_of(const json::Object& statement)
{
   return statement.text_or(effects::kStatement, "");
}

/// @return whether a value is a reading with nothing else to it
bool is_reading(const json::Value& value, std::string_view name)
{
   const json::Object* reading = value.object();
   return reading != nullptr && reading->size() == 1 && reading->text_or("ref", "") == name;
}

/// @return the arguments of an operation or call of exactly two, or null
const json::Array* pair_of(const json::Value& value, std::string_view key, std::string_view name)
{
   const json::Object* node = value.object();
   const json::Array* args = node != nullptr && node->text_or(key, "") == name ? node->array("args") : nullptr;
   return args != nullptr && args->size() == kPair ? args : nullptr;
}

/// @return the share of `max(1, target.hp * SHARE >> 8)`, or 0
int share_of(const json::Value& value)
{
   const json::Array* most = pair_of(value, "call", "max");
   const json::Array* shift = most != nullptr && (*most)[0] == json::Value(1) ? pair_of((*most)[1], "op", ">>")
                                                                              : nullptr;
   const json::Array* product = shift != nullptr && (*shift)[1] == json::Value(kShareShift)
      ? pair_of((*shift)[0], "op", "*")
      : nullptr;

   if (product == nullptr || !is_reading((*product)[0], "target.hp"))
   {
      return 0;
   }

   const int64_t* share = (*product)[1].integer();
   return share != nullptr && *share >= 1 && *share <= kQ8One ? static_cast<int>(*share) : 0;
}

DamageHints hints_of(const json::Object* owner)
{
   DamageHints hints;

   if (owner == nullptr)
   {
      return hints;
   }

   for (const json::Object* statement : statements_of(*owner))
   {
      if (kind_of(*statement) != "damage_hp" || statement->text_or("who", "") != "target" ||
          !statement->get("typed").is_truthy())
      {
         continue;
      }

      const json::Value& amount = statement->get("amount");

      if (amount.integer() != nullptr)
      {
         hints.amount += *amount.integer();
      }
      else if (is_reading(amount, "user.level"))
      {
         hints.levels++;
      }
      else if (hints.share == 0)
      {
         hints.share = share_of(amount);
      }
   }

   return hints;
}

bool has_hit(const json::Object& logic)
{
   return std::ranges::any_of(logic.objects(kHandlers), [](const json::Object* handler)
   {
      return handler->text_or("phase", "") == "hit";
   });
}

/// Compiles one move.
class MoveChecker
{
public:
   MoveChecker(const json::Object& entry, std::string place, const Scope& scope, const ResourceCompiler& pools,
               const BattleTexts& texts) :
      entry_(entry), place_(std::move(place)), scope_(scope), pools_(pools), texts_(texts)
   {
   }

   MoveInfo compile(const json::Object* logic)
   {
      check_fields();
      int category = category_of();
      bool hits = at(scope_.categories, category).is_damaging();
      int target = position(targets(), entry_.get("target", targets()[0]));

      if (target < 0)
      {
         refuse(place_, ": target must be one of ", join(targets(), ", "));
      }

      int flags = flags_of();
      int power = integer(entry_.get("power", 0), 0, kU16Max, place_ + ".power");

      if (!hits && power != 0)
      {
         refuse(place_, ": moves of a non-damaging category have no power");
      }

      MoveInfo move = {};
      bool has_damage = count_operations(logic, hits, power, move.statuses);
      move.hints = hints_of(logic);
      move.name = texts_.text(entry_.get("name"), place_ + ".name");
      move.source_name = text_in(entry_, "name");
      move.formula = has_damage;
      move.type = scope_.types.of(entry_.get("type"), place_ + ".type");
      move.category = category;
      move.power = power;
      json::Value accuracy = entry_.get("accuracy", kPercent);
      move.accuracy = accuracy.is_null() ? 0 : integer(accuracy, 1, kPercent, place_ + ".accuracy");
      move.bases = ResourceCompiler::bases(entry_, scope_.resources, place_);
      move.cost = pools_.cost(entry_, scope_.resources, place_);
      move.priority = integer(entry_.get("priority", 0), -kMaxPriority, kMaxPriority, place_ + ".priority");
      move.target = target;
      move.flags = flags;
      move.crit_stage = integer(entry_.get("crit_stage", 0), 0, scope_.crit_max, place_ + ".crit_stage");

      if (move.hints.amount > kI16Max || move.hints.levels > kU8Max)
      {
         refuse(place_, ": too much fixed damage");
      }

      return move;
   }

private:
   void check_fields() const
   {
      Keys bases = ResourceCompiler::base_fields(scope_.resources);

      if (entry_.contains(kUses) && !bases.contains(kUses))
      {
         refuse(place_, ".pp: a move's pp is the base of a move resource now: declare {\"name\": \"pp\", \"scope\": "
                "\"move\", \"base\": \"pp\", ...} in the structure's resources (tools/battle_resources.py migrates a "
                "battle)");
      }

      bases.insert(ResourceCompiler::move_fields().begin(), ResourceCompiler::move_fields().end());
      check_keys(entry_, bases, place_);
   }

   int category_of() const
   {
      const std::vector<std::string>& names = scope_.category_names.names();
      std::string where = place_ + ".category";

      if (!scope_.type_categories)
      {
         return scope_.category_names.of(entry_.get("category", names.at(0)), where);
      }

      int by_type = at(*scope_.type_categories, scope_.types.of(entry_.get("type"), place_ + ".type"));
      int found = entry_.contains("category") ? scope_.category_names.of(entry_.get("category"), where) : by_type;

      if (at(scope_.categories, found).is_damaging() && found != by_type)
      {
         refuse(where, ": the structure's category_by_type decides a damaging move's category (", at(names, by_type),
                " for ", shown(entry_.get("type")), "); state none, or a non-damaging one");
      }

      return found;
   }

   int flags_of() const
   {
      int flags = 0;

      for (const json::Value& name : list_of(entry_, "flags"))
      {
         int bit = position(scope_.flags, name);

         if (bit < 0)
         {
            refuse(place_, ": unknown flag ", quote(name), " (the manifest's move_flags: ", listed(scope_.flags), ")");
         }

         flags |= 1 << bit;
      }

      return flags;
   }

   /// @param[out] statuses  how many statuses the move inflicts
   /// @return whether the move runs the damage pipeline
   bool count_operations(const json::Object* logic, bool hits, int power, int& statuses) const
   {
      std::vector<std::string> kinds;

      if (logic != nullptr)
      {
         kinds = mapped(statements_of(*logic), [](const json::Object* one) { return kind_of(*one); });
      }
      else if (hits && power == 0)
      {
         refuse(place_, ": a move of a damaging category without .ceffect logic hits with its power (give it power, or "
                "logic)");
      }

      // A move that says nothing about its hit has the standard one.
      bool is_standard = hits && (logic == nullptr || (power != 0 && !has_hit(*logic)));
      bool has_damage = is_standard || contains(kinds, kDamage);

      if (has_damage && (!hits || power == 0))
      {
         refuse(place_, ": a damage effect needs a move of a damaging category with power");
      }

      statuses = static_cast<int>(std::min<int64_t>(kU8Max, std::ranges::count(kinds, kInflict)));
      return has_damage;
   }

   const json::Object& entry_;
   std::string place_;
   const Scope& scope_;
   const ResourceCompiler& pools_;
   const BattleTexts& texts_;
};

} // namespace

const std::vector<std::string>& targets()
{
   static const std::vector<std::string> kTargets = {"selected", "selected_foe", "self", "ally",
                                                     "all_foes", "all_others", "random_foe", "field"};
   return kTargets;
}

std::vector<MoveInfo> compile(const json::Array& entries, const Scope& scope, const ResourceCompiler& pools,
                              const LogicSources& logic, const std::string& where, const BattleTexts& texts)
{
   std::vector<MoveInfo> moves;

   for (const json::Object* entry : entries.objects())
   {
      std::string place = message(where, ": moves[", moves.size(), "] (", shown(entry->get("name")), ")");
      moves.push_back(MoveChecker(*entry, place, scope, pools, texts)
                         .compile(logic.find("move", text_in(*entry, "name"))));
   }

   return moves;
}

} // namespace jasper::battles::move_compiler
