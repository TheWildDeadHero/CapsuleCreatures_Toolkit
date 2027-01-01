/// @file
/// See field_effects.h.
#include "battles/structure/field_effects.h"

#include "battles/content/inventory.h"
#include "battles/logic/logic_owners.h"
#include "battles/logic/logic_references.h"
#include "battles/structure/script_mentions.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/field_compiler.h"
#include "compilers/effects/effect_formatter.h"
#include "compilers/effects/effect_parser.h"
#include "text.h"

namespace jasper::battle_edits::field_effects
{

namespace
{

namespace fields = battles::field_compiler;

constexpr const char* kUseHook = "use_field";
constexpr const char* kStatement = "field_effect";
constexpr const char* kStart = "start";
constexpr const char* kItem = "item";
constexpr const char* kHandlers = "handlers";
constexpr const char* kBody = "body";
constexpr const char* kOn = "on";

bool is_start(const json::Object& statement)
{
   return statement.get("stmt").is(kStatement) && statement.get("mode").is(kStart);
}

std::string id_of(const std::string& item)
{
   return message(kItem, ":", item);
}

} // namespace

const NamedList& list()
{
   static const NamedList kList = {fields::kEffects, "field effect", fields::kMaxEffects,
                                   [](const BattleProject& project)
   {
      fields::compile_effects(project.data_of(fields::kEffects).get(fields::kEffects), "structure");
   }};
   return kList;
}

std::vector<FieldEffectRow> rows(const BattleProject& project)
{
   return mapped(list().all(project), [&](const json::Object* one)
   {
      const std::string& name = *one->text(kName);
      const std::string* expiry = one->text(kExpiry);
      return FieldEffectRow{name, battles::shown(one->get(kLabel, name)), battles::shown(one->get(kUnit, "")),
                            battles::shown(one->get(kStack, fields::stacks()[0])), expiry != nullptr ? *expiry : "",
                            one->get(kPersists, true).is_truthy(), fields::kEffectVariable + name,
                            expiry != nullptr ? fields::kEndScript + name : "", users(project, name)};
   });
}

std::vector<std::string> users(const BattleProject& project, const std::string& name)
{
   return logic_references::per_owner(logic_references::follow(project, {fields::kEffects}, name));
}

void add(const BattleProject& project, const std::string& name, const std::optional<std::string>& unit,
         std::optional<int> at)
{
   std::string given = list().check_name(project, name);
   std::string chosen = asked::choice(unit.value_or(fields::units()[0]), fields::units(), kUnit);
   list().check_room(project);
   list().insert(project, {{kName, given}, {kUnit, chosen}}, at);
}

void remove(const BattleProject& project, const std::string& name)
{
   list().entry(project, name);

   if (std::vector<std::string> found = users(project, name); !found.empty())
   {
      deny("field effect ", json::repr(name), " is used by ", join(found, ", "));
   }

   list().remove(project, name);
}

std::vector<std::string> rename(BattleProject& project, const std::string& old, const std::string& name)
{
   std::string now = list().check_name(project, name, old);
   list().entry(project, old);
   std::vector<std::string> places;
   list().change(project, [&]
   {
      list().edit_entry(project, old).set(kName, now);
      places = logic_references::follow(project, {fields::kEffects}, old, now, "Rename field effect");
   });
   append(places, script_mentions::follow(project, {kStatement, {kStart, "active", "remaining"}}, old, now,
                                          {{fields::kEffectVariable + old, fields::kEffectVariable + now},
                                           {fields::kEndScript + old, fields::kEndScript + now}}));
   return places;
}

void set_unit(const BattleProject& project, const std::string& name, const std::string& unit)
{
   list().set(project, name, kUnit, asked::choice(unit, fields::units(), kUnit));
}

void set_stack(const BattleProject& project, const std::string& name, const std::string& stack)
{
   list().set(project, name, kStack, asked::choice(stack, fields::stacks(), kStack), fields::stacks()[0]);
}

void set_expiry(const BattleProject& project, const std::string& name, const std::string& message)
{
   std::string given = trimmed(message);

   if (static_cast<int>(character_count(given)) > fields::kMaxExpiry)
   {
      deny("an expiry message is at most ", fields::kMaxExpiry, " letters");
   }

   list().set(project, name, kExpiry, given.empty() ? json::Value() : json::Value(given));
}

void set_persists(const BattleProject& project, const std::string& name, bool persists)
{
   list().set(project, name, kPersists, persists, true);
}

std::optional<std::pair<std::string, std::string>> of_item(const BattleProject& project, const std::string& item)
{
   if (!logic_owners::has(project, kItem, item))
   {
      return std::nullopt;
   }

   json::Object tree = logic_owners::tree_of(project, id_of(item));

   for (const json::Object* handler : tree.objects(kHandlers))
   {
      for (const json::Object* statement : handler->objects(kBody))
      {
         if (handler->get(kOn).is(kUseHook) && is_start(*statement))
         {
            return std::pair(battles::shown(statement->get("effect")),
                             effects::format_expression(statement->get("amount")));
         }
      }
   }

   return std::nullopt;
}

void set_of_item(BattleProject& project, const std::string& item, const std::string& effect, int64_t amount,
                 const std::string& label)
{
   list().entry(project, effect);

   if (amount < 1 || amount > kMaxAmount)
   {
      deny("a field effect runs 1 to ", kMaxAmount, " steps or minutes (got ", amount, ")");
   }

   list().change(project, [&]
   {
      inventory::need_hook(project, item, kUseHook);

      if (!logic_owners::has(project, kItem, item))
      {
         logic_owners::add(project, kItem, item, std::nullopt, label);
      }

      logic_owners::change(project, id_of(item), label, [&](json::Object& tree)
      {
         json::Value statement = effects::parse_statement(
            message(kStatement, " ", kStart, " ", effects::format_id(effect), " ", amount, ";"));
         json::Array& handlers = tree.array_or_new(kHandlers);

         for (size_t i = 0; i < handlers.size(); i++)
         {
            const json::Object* handler = handlers[i].object();

            if (handler == nullptr || !handler->get(kOn).is(kUseHook))
            {
               continue;
            }

            // What fails without doing anything, and another start, make way for this one.
            json::Value stub = effects::parse_statement(inventory::kNewUseBody);
            json::Array body;

            for (const json::Object* one : handler->objects(kBody))
            {
               if (!(json::Value(*one) == stub) && !is_start(*one))
               {
                  body.add(*one);
               }
            }

            body.add(statement);
            handlers.edit(i).edit_object()->set(kBody, std::move(body));
            return;
         }

         handlers.add(json::Object{{kOn, kUseHook}, {kBody, json::Array({statement})}});
      });
   });
}

} // namespace jasper::battle_edits::field_effects
