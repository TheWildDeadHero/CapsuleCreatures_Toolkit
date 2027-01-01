/// @file
/// See logic_compiler.h.
#include "compilers/battles/logic_compiler.h"

#include <algorithm>

#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/condition_logic.h"
#include "compilers/effects/effect_compiler.h"
#include "compilers/effects/effect_hooks.h"
#include "compilers/effects/effect_parser.h"
#include "compilers/rulesets/pipeline_contracts.h"

namespace jasper::battles
{

namespace
{

constexpr const char* kHandlers = "handlers";
constexpr const char* kOwner = "owner";
constexpr const char* kTemplateSuffix = " (template)";

/// What a damaging move does that says nothing itself.
constexpr const char* kStandardHit =
   "move \"standard\" {\n"
   "   hit {\n"
   "      if target.alive and user.alive {\n"
   "         damage;\n"
   "         yield;\n"
   "      }\n"
   "      yield;\n"
   "   }\n"
   "}";

const std::vector<std::string> kTextArguments = {"user", "target"};

/// The first owner of a tree.
json::Value first_owner(const json::Value& tree)
{
   return (*object_in(tree).array("owners"))[0];
}

json::Value empty_node(const std::string& kind, const std::string& name)
{
   return json::Object{{kOwner, json::Object{{"kind", kind}, {"name", name}}}, {kHandlers, json::Array()}};
}

json::Value standard_hit(const std::string& name)
{
   json::Object node = *first_owner(effects::parse_tree(kStandardHit)).object();
   node.edit_child(kOwner)->set("name", name);
   return node;
}

json::Array handlers_of(const json::Value& node)
{
   const json::Array* handlers = object_in(node).array(kHandlers);
   return handlers != nullptr ? *handlers : json::Array();
}

json::Value role_entry(const RecordLayout& layout, const std::string& name, int id)
{
   json::Object entry = {{"name", name}, {"id", id}};

   if (contains(mapped(layout.unstored, &CustomRole::name), name))
   {
      entry.set("stored", false);
   }

   return entry;
}

/// @return the numbers of the texts a condition has
json::Object text_numbers(const OptionalTexts& texts)
{
   json::Object numbers;
   int index = 0;

   for (const auto& [name, codes] : texts)
   {
      if (codes)
      {
         numbers.set(name, LogicCompiler::kConditionText + index);
      }

      index++;
   }

   return numbers;
}

template <typename List, typename Entry>
json::Array json_list(const List& list, Entry entry)
{
   json::Array made;

   for (const auto& one : list)
   {
      made.add(entry(one));
   }

   return made;
}

void add_conditions(json::Object& lists, const BattleInfo& battle, const LogicCompiler::OwnTexts& own_texts)
{
   auto own = [&](const std::string& kind, const std::string& name)
   {
      auto found = own_texts.find({kind, name});
      return found != own_texts.end() ? found->second : json::Object();
   };
   lists.set("statuses", json_list(battle.statuses, [](const StatusInfo& one)
   {
      return json::Object{{"name", one.source_name}, {"texts", text_numbers(one.texts)}};
   }));
   lists.set("weathers", json_list(battle.weathers, [](const WeatherInfo& one)
   {
      return json::Object{{"name", one.source_name}, {"texts", text_numbers(one.texts)}, {"turns", one.turns}};
   }));
   lists.set("volatiles", json_list(battle.volatiles, [&](const VolatileInfo& one)
   {
      return json::Object{{"name", one.source_name},
                          {"counter", one.counter != kNone8},
                          {"word", one.word != kNone8},
                          {"texts", own("volatile", one.source_name)}};
   }));
   lists.set("side_conditions", json_list(battle.side_conditions, [&](const SideConditionInfo& one)
   {
      return json::Object{{"name", one.source_name},
                          {"turns", one.turns},
                          {"texts", own("side_condition", one.source_name)}};
   }));
   lists.set("field_conditions", json_list(battle.field_conditions, [&](const FieldConditionInfo& one)
   {
      return json::Object{{"name", one.source_name},
                          {"turns", one.turns},
                          {"texts", own("field_condition", one.source_name)}};
   }));
}

} // namespace

LogicCompiler::NamedTexts LogicCompiler::texts_of(const json::Object& manifest, const std::string& where,
                                                  const BattleTexts& texts)
{
   json::Value given = manifest.get("texts", json::Object());

   if (given.object() == nullptr || count_of(*given.object()) >= kConditionText)
   {
      refuse(where, ": texts must map names to texts (at most ", kConditionText - 1, ")");
   }

   NamedTexts found;

   for (const auto& [name, text] : *given.object())
   {
      found.first.push_back(name);
      found.second.push_back(texts.text(text, message(where, ": texts.", name), kTextArguments));
   }

   return found;
}

std::vector<std::string> LogicCompiler::names_list(const json::Object& manifest, const std::string& key, int most,
                                                   const std::string& where)
{
   json::Value given = manifest.get(key, json::Array());
   const json::Array* list = given.array();
   auto is_text = [](const json::Value& name) { return name.text() != nullptr; };

   if (list == nullptr || !std::ranges::all_of(*list, is_text) || distinct(list->texts()).size() != list->size() ||
       count_of(*list) > most)
   {
      refuse(where, ": ", key, " must be a list of distinct names (at most ", most, ")");
   }

   return list->texts();
}

effects::Catalog LogicCompiler::catalog_of(const BattleInfo& battle, const std::vector<std::string>& stages,
                                           const std::vector<std::string>& texts,
                                           const std::vector<std::string>& cues, const OwnTexts& own_texts)
{
   const BattleNames& names = battle.names;
   json::Object lists = names.chosen({"types", "categories", "moves", "items", "passives", "stats", "move_flags",
                                      "tags", "species_fields", "delayed_hits", "forms", "field_effects",
                                      "step_effects", "combine_methods", "combine_slots", "combine_items",
                                      "encounter_methods", "map_kinds", "battle_kinds", "times_of_day"},
                                     stages);
   std::vector<std::string> species = names["species"];
   std::ranges::stable_sort(species, {}, [&](const std::string& name)
   {
      return asset_key("species:" + name, battle.name);
   });
   lists.set("species", json::Array::of(species));
   lists.set("texts", json::Array::of(texts));
   lists.set("cues", json::Array::of(cues));
   lists.set("messages", json::Array::of(names.messages()));
   lists.set("roles", json_list(battle.layout.ids, [&](const auto& role)
   {
      return role_entry(battle.layout, role.first, role.second);
   }));
   lists.set("resources", json_list(names["resources"], [](const std::string& name)
   {
      return json::Object{{"name", name}, {"scope", "battler"}};
   }));
   std::vector<std::pair<std::string, int>> points;

   for (const auto& [name, point] : battle.ruleset.points)
   {
      points.emplace_back(name, point.id);
   }

   std::ranges::stable_sort(points, {}, &std::pair<std::string, int>::second);
   constexpr Bounds kRange = pipeline_contracts::kPointValueRange;
   lists.set("points", json_list(points, [&](const auto& point)
   {
      return json::Object{{"name", point.first}, {"range", json::Array{kRange.low, kRange.high}}};
   }));
   add_conditions(lists, battle, own_texts);
   return effects::Catalog(lists);
}

LogicCompiler::LogicCompiler(BattleInfo& battle, const LogicSources& sources, std::string where) :
   battle_(battle), sources_(sources), where_(std::move(where))
{
}

effects::Bank LogicCompiler::compile(const effects::Catalog& catalog, const std::vector<HandlerRef>& handlers)
{
   check_owners();

   for (MoveInfo& move : battle_.moves)
   {
      add_move(move);
   }

   for (HolderInfo& one : battle_.passives)
   {
      add_holder("passive", one);
   }

   for (HolderInfo& one : battle_.items)
   {
      add_holder("item", one);
   }

   for (StatusInfo& one : battle_.statuses)
   {
      add_condition("status", one, condition_logic::of(one));
   }

   for (WeatherInfo& one : battle_.weathers)
   {
      add_condition("weather", one, condition_logic::of(one));
   }

   for (VolatileInfo& one : battle_.volatiles)
   {
      add_condition("volatile", one, condition_logic::of(one));
   }

   for (SideConditionInfo& one : battle_.side_conditions)
   {
      add_condition("side_condition", one, condition_logic::of_texts("side_condition", one));
   }

   for (FieldConditionInfo& one : battle_.field_conditions)
   {
      add_condition("field_condition", one, condition_logic::of_texts("field_condition", one));
   }

   for (const auto& [kind, name] : sources_.owners())
   {
      if (kind == effects::hooks::kGlobal)
      {
         add(sources_.value_of(kind, name), nullptr);
      }
   }

   effects::Compiler compiler = effects::Compiler::compile(nodes_, catalog,
                                                           {where_, &sources_.positions(), &sources_.files()});

   if (std::vector<effects::Diagnostic> errors = compiler.errors(); !errors.empty())
   {
      throw ManifestError(join(mapped(errors, &effects::Diagnostic::text), "; "));
   }

   check_pauses(compiler);
   return effects::Bank(compiler, point_handlers(handlers));
}

void LogicCompiler::check_owners() const
{
   for (const auto& [kind, name] : sources_.owners())
   {
      if (kind == effects::hooks::kGlobal)
      {
         continue;
      }

      const std::string& list = LogicSources::list_of_kind(kind);

      if (!contains(battle_.names[list], name))
      {
         refuse(where_, ": .ceffect logic of an unknown ", kind, " ", quote(name), " (not in the manifest's ", list,
                ")");
      }
   }
}

std::vector<std::vector<effects::Handler>> LogicCompiler::point_handlers(const std::vector<HandlerRef>& handlers)
{
   std::vector<std::vector<effects::Handler>> found(owners_.size());

   for (size_t i = 0; i < owners_.size(); i++)
   {
      LogicOwner* owner = owners_[i];

      if (owner == nullptr)
      {
         continue;
      }

      owner->owner = static_cast<int>(i);

      for (int k = 0; k < owner->handler_count; k++)
      {
         const HandlerRef& one = at(handlers, owner->first_handler + k);
         found[i].push_back({one.hook - PointHandlers::kPointBase, effects::Handler::kPoint, one.first});
      }
   }

   return found;
}

void LogicCompiler::check_pauses(const effects::Compiler& compiler) const
{
   for (const effects::Program& one : compiler.programs())
   {
      const std::string& kind = at(compiler.owners(), one.owner).kind;

      if (contains(effects::hooks::condition_kinds(), kind) && contains(effects::hooks::yield_hooks(), one.hook) &&
          (one.flags & effects::Program::kYields) != 0)
      {
         refuse(where_, ": ", one.label, ": residual phases cannot yield or ask in this engine yet");
      }
   }
}

void LogicCompiler::add(json::Value node, LogicOwner* owner)
{
   nodes_.push_back(std::move(node));
   owners_.push_back(owner);
}

json::Value LogicCompiler::node_of(const std::string& kind, const std::string& name) const
{
   return sources_.find(kind, name) != nullptr ? sources_.value_of(kind, name) : empty_node(kind, name);
}

void LogicCompiler::add_move(MoveInfo& move)
{
   constexpr const char* kHit = "hit";
   bool is_given = sources_.find(effects::hooks::kMove, move.source_name) != nullptr;
   bool hits = at(battle_.categories, move.category).is_damaging() && move.power != 0;

   if (!is_given)
   {
      add(hits ? standard_hit(move.source_name) : empty_node(effects::hooks::kMove, move.source_name), &move);
      return;
   }

   json::Value node = sources_.value_of(effects::hooks::kMove, move.source_name);
   json::Array handlers = handlers_of(node);
   auto is_hit = [&](const json::Value& handler) { return value_in(handler, "phase").is(kHit); };

   if (hits && std::ranges::none_of(handlers, is_hit))
   {
      handlers.add(json::Object{{"phase", kHit}, {"body", json::Array{json::Object{{"stmt", "damage"}}}}});
      node.edit_object()->set(kHandlers, handlers);
   }

   add(std::move(node), &move);
}

void LogicCompiler::add_holder(const std::string& kind, HolderInfo& holder)
{
   json::Value node = node_of(kind, holder.source_name);

   if (holder.announce)
   {
      node.edit_object()->set("announce", true);
   }

   add(std::move(node), &holder);
}

void LogicCompiler::add_condition(const std::string& kind, LogicOwner& owner, const std::string& logic)
{
   const std::string& name = owner.source_name;
   json::Value node = node_of(kind, name);

   if (logic.empty() && owner.tags.empty())
   {
      add(std::move(node), &owner);
      return;
   }

   json::Array handlers;

   if (!logic.empty())
   {
      handlers = handlers_of(first_owner(effects::parse_tree(logic, message(kind, " ", name, kTemplateSuffix))));
   }

   for (const json::Value& own : handlers_of(node))
   {
      handlers.add(own);
   }

   json::Array tags = json::Array::of(owner.tags);

   if (const json::Array* own_tags = node.object()->array("tags"))
   {
      for (const json::Value& tag : *own_tags)
      {
         if (position(owner.tags, tag) < 0)
         {
            tags.add(tag);
         }
      }
   }

   json::Object* merged = node.edit_object();
   merged->set(kHandlers, handlers);

   if (!tags.empty())
   {
      merged->set("tags", tags);
   }

   add(std::move(node), &owner);
}

} // namespace jasper::battles
