/// @file
/// See resource_compiler.h.
#include "compilers/battles/resource_compiler.h"

#include <algorithm>
#include <map>

#include "collections.h"

namespace jasper::battles
{

namespace
{

constexpr int kBattlerBits = 16;
constexpr int kMoveBits = 8;
constexpr const char* kRegenPhase = "regen";
constexpr const char* kEditorKey = "editor";

const Keys kResourceKeys = {"name", "label", "scope", "stat", "base", "max", "raises", "persist", "empty", "regen"};

/// The roles taken by pools, with the pool and key that took each.
using TakenRoles = std::map<int, std::string>;

bool is_among(const std::vector<ResourceInfo>& resources, const std::string& name)
{
   return std::ranges::find(resources, name, &ResourceInfo::name) != resources.end();
}

void of_a_battler(ResourceInfo& one, const json::Object& given, const std::vector<StatInfo>& stats,
                  const std::string& pool, const std::string& place)
{
   for (const char* key : {"base", "max", "raises"})
   {
      if (given.contains(key))
      {
         refuse(place, ".", key, ": only a move resource has a ", key);
      }
   }

   one.stat = stat_compiler::index_of(stats, given.get("stat"));

   if (one.stat < 0)
   {
      refuse(place, ".stat: the stat that is its maximum, one of ", names_joined(stats, &StatInfo::name));
   }

   if (one.faints && at(stats, one.stat).name != pool)
   {
      refuse(place, ": the faint resource is the pool stat's (", quote(pool), "): hit points");
   }
}

/// The number of the role a pool is kept in.
int role(const json::Value& name, const RecordLayout& layout, bool of_moves, const std::string& what,
         const std::string& place)
{
   const std::string& scope = at(ResourceInfo::scopes(), of_moves ? 1 : 0);
   std::string where = place + "." + what;

   if (name.text() == nullptr)
   {
      refuse(where, ": names a record role");
   }

   std::optional<RoleShape> shape = layout.find(*name.text());

   if (!shape)
   {
      refuse(where, ": the layout holds no role ", quote(name));
   }

   using StorageRole = ResourceCompiler::StorageRole;
   std::vector<StorageRole> fitting = kept(ResourceCompiler::engine_storage_roles(), [&](const StorageRole& one)
   {
      return one.scope == scope;
   });
   std::vector<std::string> fits = mapped(fitting, &StorageRole::role);

   if (shape->id < RecordLayout::kFirstCustom && !contains(fits, *name.text()))
   {
      refuse(where, ": ", quote(name), " is an engine role the engine fills itself; a ", scope, " resource names ",
             join(fits, ", "), " or a custom role");
   }

   int wanted = of_moves ? layout.move_slots : 1;
   int bits = of_moves ? kMoveBits : kBattlerBits;

   if (shape->count != wanted)
   {
      refuse(where, ": ", quote(name), " holds ", shape->count, " element(s); a ", scope, " resource needs ", wanted,
             " (", of_moves ? "one per move slot" : "one", ")");
   }

   if (shape->width > bits)
   {
      refuse(where, ": ", quote(name), " is ", shape->width, " bits wide; a ", scope, " pool is stored in ", bits);
   }

   return shape->id;
}

void claim(TakenRoles& roles, int role, const std::string& name, const std::string& key, const std::string& place)
{
   if (role == kNone8)
   {
      return;
   }

   auto [taken, is_new] = roles.try_emplace(role, name + "'s " + key);

   if (!is_new)
   {
      refuse(place, ".", key, ": the role is also ", taken->second);
   }
}

void check_set(const std::vector<ResourceInfo>& found, const std::string& pool, const TurnInfo& turn,
               const PlatformLimits& limits, const std::string& place)
{
   auto fainting = std::ranges::count_if(found, &ResourceInfo::faints);

   if (fainting != 1)
   {
      refuse(place, ": exactly one battler resource has \"empty\": \"faint\" (the pool stat's ", quote(pool),
             ": hit points); found ", int64_t{fainting});
   }

   int of_moves = count_of(kept(found, &ResourceInfo::of_moves));
   int of_battlers = count_of(found) - of_moves;

   if (of_battlers > limits.max_battler_resources)
   {
      refuse(place, ": ", of_battlers, " battler resources; this platform's engine holds ",
             limits.max_battler_resources, " (hit points included)");
   }

   if (of_moves > limits.max_move_resources)
   {
      refuse(place, ": ", of_moves, " move resources; this platform's engine holds ", limits.max_move_resources);
   }

   std::vector<ResourceInfo> back = kept(found, [](const ResourceInfo& one)
   {
      return one.regen != 0 || one.regen_formula;
   });

   if (!back.empty() && !turn.ends_with(kRegenPhase))
   {
      refuse(place, ": ", names_joined(back, &ResourceInfo::name), " regenerate(s) at the end of the turn: the turn's "
             "end_of_turn needs a {\"run\": \"regen\"} phase");
   }
}

} // namespace

const std::vector<std::string>& ResourceInfo::scopes()
{
   static const std::vector<std::string> kScopes = {"battler", kMove};
   return kScopes;
}

const std::vector<std::string>& ResourceInfo::empty_rules()
{
   static const std::vector<std::string> kRules = {"none", "faint"};
   return kRules;
}

int ResourceInfo::scope() const
{
   return of_moves ? 1 : 0;
}

const std::string& ResourceInfo::scope_name() const
{
   return at(scopes(), scope());
}

int64_t ResourceInfo::storage_max() const
{
   return of_moves ? kU8Max : kU16Max;
}

const std::vector<ResourceCompiler::StorageRole>& ResourceCompiler::engine_storage_roles()
{
   static const std::vector<StorageRole> kRoles = {{"current_hp", "battler"}, {"pp", "move"}, {"pp_ups", "move"}};
   return kRoles;
}

const std::vector<std::string>& ResourceCompiler::formula_arguments(const std::string& use)
{
   static const std::vector<std::string> kOfMax = {"base", "raises"};
   static const std::vector<std::string> kOfOthers = {"value", "max"};
   return use == "max" ? kOfMax : kOfOthers;
}

const Keys& ResourceCompiler::move_fields()
{
   static const Keys kFields = {"name", "type", "category", "power", "accuracy", "priority", "target", "flags",
                                "crit_stage", "cost"};
   return kFields;
}

Keys ResourceCompiler::base_fields(const std::vector<ResourceInfo>& resources)
{
   Keys fields;

   for (const ResourceInfo& pool : resources)
   {
      if (pool.base_field)
      {
         fields.insert(*pool.base_field);
      }
   }

   return fields;
}

std::vector<int> ResourceCompiler::bases(const json::Object& move, const std::vector<ResourceInfo>& resources,
                                         const std::string& where)
{
   return mapped(kept(resources, &ResourceInfo::of_moves), [&](const ResourceInfo& pool)
   {
      const std::string& field = pool.base_field.value();

      if (!move.contains(field))
      {
         refuse(where, ": needs ", quote(field), " (the base of the move resource ", quote(pool.name),
                "; no default)");
      }

      return integer(move.get(field), 0, kU8Max, where + "." + field);
   });
}

ResourceCompiler::ResourceCompiler(const Ruleset& ruleset, std::string ruleset_name) :
   named_(ruleset.named_formulas()), ruleset_name_(std::move(ruleset_name))
{
}

std::vector<ResourceInfo> ResourceCompiler::compile(const json::Value& value, const std::vector<StatInfo>& stats,
                                                    const RecordLayout& layout, const TurnInfo& turn,
                                                    const PlatformLimits& limits, const std::string& where,
                                                    const BattleTexts& texts) const
{
   std::string place = where + ": resources";

   if (value.array() == nullptr || value.array()->empty())
   {
      refuse(place, ": a list of resources; a battle needs at least the battler resource with \"empty\": \"faint\" on "
                    "the pool stat (hit points)");
   }

   const std::string& pool = at(stats, place_of_first(stats, &StatInfo::pool)).name;
   std::vector<ResourceInfo> found;
   TakenRoles roles;

   for (const json::Value& entry : *value.array())
   {
      std::string at = message(place, "[", found.size(), "] (",
                               shown(entry.object() != nullptr ? entry.object()->get("name") : entry), ")");
      const json::Object& given = check_keys(entry, kResourceKeys, at);
      ResourceInfo one = resource(given, found, stats, pool, layout, at, texts);
      claim(roles, one.persist, one.name, "persist", at);
      claim(roles, one.raises, one.name, "raises", at);

      if (given.contains("regen"))
      {
         Amount back = amount(given.get("regen"), "regen", -kI16Max - 1, kI16Max, at + ".regen");
         one.regen = back.number;
         one.regen_formula = back.formula;
      }

      if (!one.faints)
      {
         one.slot = count_of(kept(found, [&](const ResourceInfo& other)
         {
            return other.of_moves == one.of_moves && !other.faints;
         }));
      }

      found.push_back(std::move(one));
   }

   check_set(found, pool, turn, limits, place);
   return found;
}

std::vector<MoveCost> ResourceCompiler::cost(const json::Object& move, const std::vector<ResourceInfo>& resources,
                                             const std::string& where) const
{
   std::vector<MoveCost> costs;

   if (!move.contains("cost"))
   {
      for (int i = 0; i < count_of(resources); i++)
      {
         if (at(resources, i).of_moves)
         {
            costs.push_back({i, kDefaultCost, std::nullopt});
         }
      }

      return costs;
   }

   const json::Object* given = move.child("cost");

   if (given == nullptr)
   {
      refuse(where, ".cost: an object {resource: amount or formula}");
   }

   for (const std::string& name : given->keys())
   {
      if (!is_among(resources, name))
      {
         refuse(where, ".cost: unknown resource ", quote(name), " (resources: ",
                names_joined(resources, &ResourceInfo::name), ")");
      }
   }

   for (int i = 0; i < count_of(resources); i++)
   {
      const ResourceInfo& pool = at(resources, i);

      if (given->contains(pool.name))
      {
         Amount taken = amount(given->get(pool.name), "cost", 0, pool.storage_max(), where + ".cost." + pool.name);

         if (taken.number != 0 || taken.formula)
         {
            costs.push_back({i, taken.number, taken.formula});
         }
      }
   }

   return costs;
}

ResourceInfo ResourceCompiler::resource(const json::Object& given, const std::vector<ResourceInfo>& others,
                                        const std::vector<StatInfo>& stats, const std::string& pool,
                                        const RecordLayout& layout, const std::string& place,
                                        const BattleTexts& texts) const
{
   const json::Value& name = given.get("name");

   if (!is_identifier(name))
   {
      refuse(place, ".name: a lower-case identifier, got ", quote(name));
   }

   if (is_among(others, *name.text()))
   {
      refuse(place, ": resource ", quote(name), " is declared twice");
   }

   bool of_moves = choice(given.get("scope"), ResourceInfo::scopes(), place + ".scope") == 1;
   bool faints = choice(given.get("empty", ResourceInfo::empty_rules().front()), ResourceInfo::empty_rules(),
                        place + ".empty") == 1;
   ResourceInfo one = {.name = *name.text(), .label = texts.text(given.get("label", name), place + ".label"),
                       .of_moves = of_moves, .faints = faints};

   if (of_moves)
   {
      of_a_move(one, given, others, layout, place);
   }
   else
   {
      of_a_battler(one, given, stats, pool, place);
   }

   if (const json::Value& persist = given.get("persist"); !persist.is_null())
   {
      one.persist = role(persist, layout, of_moves, "persist", place);
      one.persist_name = *persist.text();
   }

   return one;
}

void ResourceCompiler::of_a_move(ResourceInfo& one, const json::Object& given,
                                 const std::vector<ResourceInfo>& others, const RecordLayout& layout,
                                 const std::string& place) const
{
   if (given.contains("stat"))
   {
      refuse(place, ".stat: a move resource's maximum is its \"max\" formula of the move's base");
   }

   if (one.faints)
   {
      refuse(place, ".empty: only a battler resource faints its battler");
   }

   const json::Value& field = given.get("base");

   if (!is_identifier(field) || move_fields().contains(*field.text()) || field.is(kEditorKey))
   {
      refuse(place, ".base: the move field holding its base (a lower-case identifier that is not one of ",
             join(std::vector<std::string>(move_fields().begin(), move_fields().end()), ", "), "), got ",
             quote(field));
   }

   if (std::ranges::any_of(others, [&](const ResourceInfo& other) { return other.base_field == *field.text(); }))
   {
      refuse(place, ".base: another resource reads the move field ", quote(field));
   }

   one.base_field = *field.text();

   if (given.contains("max"))
   {
      one.max = named_formula(given.get("max"), "max", place + ".max");
   }

   if (!given.contains("raises"))
   {
      return;
   }

   if (!one.max)
   {
      refuse(place, ".raises: raises only change a \"max\" formula of (base, raises)");
   }

   one.raises = role(given.get("raises"), layout, true, "raises", place);
   one.raises_name = text_in(given, "raises");
}

ResourceCompiler::Amount ResourceCompiler::amount(const json::Value& value, const std::string& use, int64_t lowest,
                                                  int64_t highest, const std::string& where) const
{
   if (value.text() != nullptr)
   {
      return {.formula = named_formula(value, use, where)};
   }

   return {.number = integer(value, lowest, highest, where)};
}

std::string ResourceCompiler::named_formula(const json::Value& name, const std::string& use,
                                            const std::string& where) const
{
   const std::vector<std::string>& arguments = formula_arguments(use);
   const Formula* formula = name.text() != nullptr ? named_.find(*name.text()) : nullptr;

   if (formula == nullptr)
   {
      refuse(where, ": names a formula of ", ruleset_name_, " with \"args\" (", join(arguments, ", "),
             "); its named formulas: ", listed(named_.names()));
   }

   if (formula->inputs.size() != arguments.size())
   {
      refuse(where, ": ", ruleset_name_, "'s ", *name.text(), " takes ", formula->inputs.size(), " args; a ", use,
             " formula takes (", join(arguments, ", "), ")");
   }

   return *name.text();
}

} // namespace jasper::battles
