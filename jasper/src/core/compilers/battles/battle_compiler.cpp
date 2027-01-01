/// @file
/// See battle_compiler.h.
#include "compilers/battles/battle_compiler.h"

#include <algorithm>
#include <stdexcept>

#include "collections.h"
#include "compilers/battle_manifest.h"
#include "compilers/battles/battle_source.h"
#include "compilers/battles/combine_compiler.h"
#include "compilers/battles/condition_compiler.h"
#include "compilers/battles/growth_compiler.h"
#include "compilers/battles/method_records.h"
#include "compilers/battles/move_compiler.h"
#include "compilers/battles/nursery_compiler.h"
#include "compilers/battles/party_compiler.h"
#include "compilers/battles/pipeline_binder.h"
#include "compilers/battles/resource_checks.h"
#include "compilers/battles/species_compiler.h"
#include "compilers/battles/volatile_compiler.h"
#include "compilers/effects/effect_hooks.h"
#include "compilers/rulesets/ruleset_compiler.h"
#include "files.h"
#include "game_text/field_text.h"

namespace jasper::battles
{

namespace
{

/// The most entries of each part.
using Limits = std::vector<std::pair<std::string, int>>;

constexpr const char* kSpecies = "species";
constexpr const char* kMoves = "moves";
constexpr const char* kItems = "items";
constexpr const char* kPassives = "passives";
constexpr const char* kStatuses = "statuses";
constexpr const char* kWeathers = "weathers";
constexpr const char* kTypes = "types";
constexpr const char* kCategories = "categories";
constexpr const char* kTraits = "traits";
constexpr const char* kFormats = "formats";
constexpr const char* kPresenters = "presenters";
constexpr const char* kParties = "parties";
constexpr const char* kMessages = "messages";
constexpr const char* kPipelines = "pipelines";
constexpr const char* kRuleset = "ruleset";
constexpr const char* kTags = "tags";
constexpr int kMaxHandlers = 0xFFFF;
constexpr int kMaxTexts = LogicCompiler::kConditionText - 1;
constexpr int kMaxTags = 16;
constexpr int kMaxCues = 0xFF;

/// The name of an entry and the number of its first, by list.
struct ListKind
{
   const char* key;
   const char* kind;
   int first;
};

constexpr ListKind kListKinds[] = {
   {kTypes, "type", 0},     {kCategories, "category", 0}, {kStatuses, "status", 1},      {kWeathers, "weather", 0},
   {kMoves, "move", 0},     {kPassives, "passive", 0},    {kItems, "item", 1},           {kTraits, "trait", 0},
   {kFormats, "format", 0}, {kPresenters, "presenter", 0}, {kParties, "party", 0},
};

/// Compiles one battle, part by part: each uses what those before it made.
class BattleCompiler
{
public:
   BattleCompiler(const std::filesystem::path& path, const BattleOptions& options, BattleSource& source);

   std::shared_ptr<const BattleInfo> compile();

private:
   const std::string& place_of(const std::string& key) const;
   void read_lists();
   void compile_basics();
   void compile_turns();
   void compile_conditions();
   void compile_field();
   void compile_moves();
   void name_everything();
   void compile_logic();
   LogicCompiler::OwnTexts own_texts(LogicCompiler::NamedTexts& texts) const;
   std::vector<std::string> hooks_of(const HolderInfo& item) const;
   void check_delayed_phase() const;
   void compile_creatures();
   void check_numbers();
   void compile_progress();
   void compile_growth();
   void compile_combinations();
   void compile_messages();

   const BattleOptions& options_;
   PlatformLimits limits_;
   BattleSource& source_;
   std::filesystem::path folder_;
   json::Object manifest_;
   std::vector<std::string> pipelines_;
   std::shared_ptr<BattleInfo> made_ = std::make_shared<BattleInfo>();
   BattleInfo& battle_ = *made_;
   std::string where_;
   std::string structure_where_;
   std::map<std::string, json::Array> lists_;
   std::map<std::string, NameIndex> indexes_;
   std::optional<BattleTexts> texts_;
   std::vector<std::string> message_names_;
   std::vector<std::string> stage_names_;
   LogicSources logic_;
};

BattleCompiler::BattleCompiler(const std::filesystem::path& path, const BattleOptions& options,
                               BattleSource& source) :
   options_(options), source_(source)
{
   std::filesystem::path full = real_path(path);
   folder_ = full.parent_path();
   where_ = full.filename().string();
   manifest_ = source.read_battle(full);
   const std::string* ruleset_name = manifest_.text(kRuleset);

   if (ruleset_name == nullptr)
   {
      refuse(where_, ": ruleset must name a ", ruleset_compiler::kSchema, " file");
   }

   std::filesystem::path ruleset_path = real_path(folder_ / *ruleset_name);
   json::Value rules = source.read(ruleset_path);
   structure_where_ = std::filesystem::path(text_in(manifest_, battle_manifest::kStructureKey)).filename().string();
   battle_.name = where_;
   battle_.structure_name = structure_where_;
   battle_.ruleset_name = ruleset_path.filename().string();
   battle_.ruleset = ruleset_compiler::load(rules, battle_.ruleset_name);
   json::Value pipelines = value_in(rules, kPipelines);
   pipelines_ = pipelines.object() != nullptr ? pipelines.object()->keys() : std::vector<std::string>();
   limits_ = PlatformLimits::of(options.platform);
}

std::shared_ptr<const BattleInfo> BattleCompiler::compile()
{
   read_lists();
   compile_basics();
   compile_turns();
   compile_conditions();
   compile_field();
   compile_moves();
   name_everything();
   compile_logic();
   compile_creatures();
   check_numbers();
   compile_progress();
   compile_growth();
   compile_combinations();
   battle_.calls = CallCompiler::compile(battle_, manifest_, limits_, *texts_);

   if (battle_.growth_rules.rules.size() > GrowthCompiler::kMaxRules)
   {
      refuse(where_, ": more than ", GrowthCompiler::kMaxRules, " growth rules (with the lead rule)");
   }

   battle_.pipelines = pipeline_binder::bind(battle_, method_records::fewest_creatures(battle_.combine_records));
   compile_messages();
   battle_.resource_formulas = ResourceChecks::formula_names(battle_.resources, battle_.moves);
   return made_;
}

const std::string& BattleCompiler::place_of(const std::string& key) const
{
   return contains(battle_manifest::structure_keys(), key) ? structure_where_ : where_;
}

void BattleCompiler::read_lists()
{
   for (const auto& [key, most] : battle_compiler::limits())
   {
      json::Value given = manifest_.get(key, json::Array());

      if (given.array() == nullptr)
      {
         refuse(place_of(key), ": ", key, " must be a list");
      }

      if (given.array()->size() > static_cast<size_t>(most))
      {
         refuse(place_of(key), ": at most ", most, " ", key);
      }

      lists_[key] = *given.array();
   }

   for (const auto& [key, what] : {std::pair(kTypes, "type"), {kFormats, "format"}, {kCategories, "move category"}})
   {
      if (lists_.at(key).empty())
      {
         refuse(place_of(key), ": needs at least one ", what);
      }
   }

   for (const ListKind& one : kListKinds)
   {
      indexes_[one.key] = NameIndex(one.kind, lists_.at(one.key), message(place_of(one.key), ": ", one.key),
                                    one.first);
   }
}

void BattleCompiler::compile_basics()
{
   json::Object terms = battle_messages::compile_terms(manifest_.get("terms", json::Object()),
                                                       structure_where_ + ": terms");
   message_names_ = battle_messages::declared_messages(manifest_.get(kMessages, json::Object()));
   texts_.emplace(*options_.page, terms, battle_compiler::placeholders_of(options_.scripts, options_.page, where_));
   battle_.stats = stat_compiler::compile_stats(manifest_.get("stats"), battle_.ruleset, battle_.ruleset_name,
                                                limits_.max_stats, structure_where_, *texts_);
   battle_.passive_slots = species_compiler::compile_slots(manifest_.get("passive_slots"), limits_.max_passive_slots,
                                                           structure_where_);
   std::string layout_where = structure_where_ + ": monster_layout";
   const json::Value& layout = manifest_.get("monster_layout");
   layout_compiler::require_counts(layout, layout_where);
   battle_.layout = layout_compiler::compile(layout, layout_where, limits_, count_of(battle_.stats),
                                             count_of(lists_.at(kStatuses)));
   battle_.transfer = TransferTable::compile(battle_.layout, mapped(battle_.stats, [](const StatInfo& stat)
   {
      return std::pair(stat.name, stat.transfer);
   }), structure_where_);
   battle_.stages = stat_compiler::compile_stages(manifest_.get("stages"), battle_.stats, battle_.ruleset,
                                                  battle_.ruleset_name, limits_.max_stats, structure_where_, *texts_);
   stage_names_ = NameIndex("stage", mapped(battle_.stages, &StageInfo::name), structure_where_ + ": stages").names();
   battle_.categories = stat_compiler::compile_categories(lists_.at(kCategories), battle_.stats, structure_where_);
   battle_.growth_names = progress_compiler::growth_names(manifest_.get("growth", json::Object()), structure_where_);
}

void BattleCompiler::compile_turns()
{
   battle_.rules = rules_compiler::compile(manifest_.get("rules", json::Object()), lists_.at(kCategories),
                                           battle_.categories, indexes_.at(kCategories), indexes_.at(kMoves),
                                           structure_where_);
   battle_.turn = turn_compiler::compile_turn(manifest_.get("turn"), structure_where_);
   battle_.resources = ResourceCompiler(battle_.ruleset, battle_.ruleset_name)
                          .compile(manifest_.get("resources"), battle_.stats, battle_.layout, battle_.turn, limits_,
                                   structure_where_, *texts_);
   battle_.types = chart_compiler::compile_types(lists_.at(kTypes), where_, *texts_);
   battle_.chart = chart_compiler::compile(manifest_.get("chart"), indexes_.at(kTypes), structure_where_,
                                           message_names_);
}

void BattleCompiler::compile_conditions()
{
   battle_.move_flags = condition_compiler::compile_move_flags(manifest_, structure_where_);
   battle_.statuses = condition_compiler::compile_statuses(lists_.at(kStatuses), indexes_.at(kTypes),
                                                           structure_where_, *texts_, battle_.move_flags);
   battle_.weathers = condition_compiler::compile_weathers(lists_.at(kWeathers), indexes_.at(kTypes),
                                                           structure_where_, *texts_);
   VolatileCompiler compiler(structure_where_, *texts_, battle_.move_flags, message_names_);
   battle_.volatiles = compiler.compile(manifest_.get("volatiles", json::Array()));
   battle_.side_conditions = compiler.compile_sides(manifest_.get("side_conditions", json::Array()));
   battle_.field_conditions = compiler.compile_fields(manifest_.get("field_conditions", json::Array()));
}

void BattleCompiler::compile_field()
{
   std::vector<std::string> tags = LogicCompiler::names_list(manifest_, kTags, kMaxTags, structure_where_);

   if (const json::Value& tag = manifest_.get("weather_suppress_tag"); !tag.is_null())
   {
      int number = position(tags, tag);

      if (number < 0)
      {
         refuse(structure_where_, ": weather_suppress_tag: one of the structure's tags (", listed(tags), "), got ",
                quote(tag));
      }

      battle_.weather_suppress_tags = 1 << number;
   }

   battle_.delayed_hits = delayed_hits::compile(manifest_.get("delayed_hits"), structure_where_, message_names_);
   battle_.field_effects = field_compiler::compile_effects(manifest_.get(field_compiler::kEffects), structure_where_);
   battle_.step_effects = field_compiler::compile_steps(manifest_.get(field_compiler::kSteps), message_names_,
                                                        structure_where_);
   battle_.combine_records = method_records::read(manifest_.get(CombineCompiler::kKey), limits_.max_combine_inputs,
                                                  structure_where_);
   battle_.ai = AiProfiles::compile(manifest_.get("ai_profiles"), where_, pipelines_, indexes_.at(kItems).names());
   logic_ = LogicSources::load(manifest_.get("effects"), folder_, where_, source_);
}

void BattleCompiler::compile_moves()
{
   int crit = stat_compiler::stage_of_kind(battle_.stages, "crit");
   std::optional<std::vector<int>> by_type = stat_compiler::compile_category_by_type(
      manifest_.get(stat_compiler::kCategoryByTypeKey), lists_.at(kTypes), lists_.at(kCategories),
      battle_.categories, structure_where_);
   battle_.hit_categories = stat_compiler::compile_hit_category_by_type(
      manifest_.get(stat_compiler::kHitCategoryKey), lists_.at(kTypes), lists_.at(kCategories), battle_.categories,
      by_type, structure_where_);
   move_compiler::Scope scope = {indexes_.at(kTypes),
                                 indexes_.at(kCategories),
                                 battle_.categories,
                                 battle_.move_flags,
                                 crit != kNone8 ? at(battle_.stages, crit).scale.range.high : 0,
                                 battle_.resources,
                                 by_type};
   battle_.moves = move_compiler::compile(lists_.at(kMoves), scope,
                                          ResourceCompiler(battle_.ruleset, battle_.ruleset_name), logic_, where_,
                                          *texts_);
   battle_.species_fields = species_compiler::compile_fields(manifest_.get("species_fields"), structure_where_);
   std::vector<ContextValue> contexts = GrowthCompiler::compile_contexts(
      value_in(manifest_.get("transformation"), "context_values"),
      structure_where_ + ": transformation.context_values");
   auto clock = std::ranges::find_if(contexts, [](const ContextValue& context) { return context.source != 0; });
   battle_.context = battle_context::compile(manifest_.get(battle_context::kKey),
                                             clock != contexts.end() ? clock->values : std::vector<std::string>(),
                                             structure_where_);
}

void BattleCompiler::name_everything()
{
   BattleNames names(message_names_);

   for (const auto& [key, own] : battle_.context)
   {
      names.set(key, own);
   }

   for (const auto& [key, entries] : lists_)
   {
      names.set(key, mapped(entries, [](const json::Value& entry) { return text_in(object_in(entry), "name"); }));
   }

   names.set("stats", mapped(battle_.stats, &StatInfo::name));
   names.set("volatiles", mapped(battle_.volatiles, &VolatileInfo::source_name));
   names.set("side_conditions", mapped(battle_.side_conditions, &SideConditionInfo::source_name));
   names.set("field_conditions", mapped(battle_.field_conditions, &FieldConditionInfo::source_name));
   names.set("move_flags", battle_.move_flags);
   names.set(kTags, LogicCompiler::names_list(manifest_, kTags, kMaxTags, structure_where_));
   names.set("resources", mapped(battle_.resources, &ResourceInfo::name));
   names.set("species_fields", mapped(battle_.species_fields, &SpeciesField::name));
   names.set("delayed_hits", mapped(battle_.delayed_hits, &DelayedHit::name));
   names.set("ai_profiles", battle_.ai.names());
   names.set("forms", GrowthCompiler::form_names(lists_.at(kSpecies)));
   names.set("field_effects", mapped(battle_.field_effects, &FieldEffect::name));
   names.set("step_effects", mapped(battle_.step_effects, &StepEffect::name));
   names.set("combine_methods", mapped(battle_.combine_records, &MethodRecord::name));

   for (bool items : {false, true})
   {
      method_records::SlotRoles roles = method_records::slot_roles(battle_.combine_records, items);
      append(roles, method_records::qualified_roles(battle_.combine_records, items));
      names.set_slots(items ? "combine_items" : "combine_slots", roles);
   }

   battle_.names = std::move(names);
}

void BattleCompiler::compile_logic()
{
   battle_.points = PointHandlers(battle_.ruleset.points,
                                  effects::Catalog(battle_.names.point_lists(stage_names_)), logic_);
   PointHandlers& points = battle_.points;
   battle_.passives = points.compile_holders(lists_.at(kPassives), kPassives, where_, *texts_);
   battle_.items = points.compile_holders(lists_.at(kItems), kItems, where_, *texts_);
   points.compile_conditions(lists_.at(kStatuses), kStatuses, battle_.statuses, structure_where_);
   points.compile_conditions(lists_.at(kWeathers), kWeathers, battle_.weathers, structure_where_);
   points.compile_sources(kMoves, battle_.moves, where_);
   points.compile_sources("volatiles", battle_.volatiles, structure_where_);
   points.compile_sources("side_conditions", battle_.side_conditions, structure_where_);

   if (count_of(points.handlers) > kMaxHandlers)
   {
      refuse(where_, ": more than ", kMaxHandlers, " handlers");
   }

   LogicCompiler::NamedTexts texts = LogicCompiler::texts_of(manifest_, where_, *texts_);
   LogicCompiler::OwnTexts own = own_texts(texts);
   battle_.texts = texts.second;

   if (count_of(battle_.texts) > kMaxTexts)
   {
      refuse(where_, ": more than ", kMaxTexts, " owner texts (with the condition records' own)");
   }

   std::vector<std::string> cues = LogicCompiler::names_list(manifest_, "cues", kMaxCues, where_);
   battle_.catalog = LogicCompiler::catalog_of(battle_, stage_names_, texts.first, cues, own);
   battle_.bank = LogicCompiler(battle_, logic_, where_).compile(battle_.catalog, points.handlers);
   check_delayed_phase();
   const std::vector<std::string>& items = indexes_.at(kItems).names();
   battle_.inventory = inventory_compiler::compile(
      manifest_, [&](int item) { return hooks_of(at(battle_.items, item)); }, limits_, structure_where_, where_,
      *texts_);
   inventory_compiler::check_held(lists_.at(kParties), items, battle_.inventory.items, where_);
   auto has_score = [&](int item) { return contains(hooks_of(at(battle_.items, item - 1)), "ai_score"); };
   battle_.ai.check_items(battle_.inventory.items, has_score, items, where_);
}

/// Adds the conditions' own texts to the battle's.
LogicCompiler::OwnTexts BattleCompiler::own_texts(LogicCompiler::NamedTexts& texts) const
{
   LogicCompiler::OwnTexts own;
   auto add = [&](const std::string& kind, const auto& conditions)
   {
      for (const auto& one : conditions)
      {
         for (const auto& [slot, text] : one.texts)
         {
            if (text.codes)
            {
               own[{kind, one.source_name}].set(slot, count_of(texts.first));
               texts.first.push_back(message(kind, " ", one.source_name, ": ", slot));
               texts.second.push_back(*text.codes);
            }
         }
      }
   };
   add("volatile", battle_.volatiles);
   add("side_condition", battle_.side_conditions);
   add("field_condition", battle_.field_conditions);
   return own;
}

std::vector<std::string> BattleCompiler::hooks_of(const HolderInfo& item) const
{
   uint64_t hooks = at(battle_.bank.owners, item.owner).hooks;
   std::vector<std::string> names;

   for (const effects::HookSpec& hook : effects::hooks::all())
   {
      if ((hooks & 1) != 0)
      {
         names.push_back(hook.name);
      }

      hooks >>= 1;
   }

   return names;
}

void BattleCompiler::check_delayed_phase() const
{
   auto is_delay = [](const effects::Instruction& one)
   {
      return one.op->name == "Delay" || one.op->name == "DelayHit";
   };

   if (!battle_.turn.ends_with("delayed") &&
       std::ranges::any_of(effects::instructions_of(battle_.bank.code), is_delay))
   {
      refuse(structure_where_, ": turn.end_of_turn: effect logic uses `delay` or `delay_hit`, so it needs a "
                               "{\"run\": \"delayed\"} phase (where the pending effects land)");
   }
}

void BattleCompiler::compile_creatures()
{
   battle_.traits = stat_compiler::compile_traits(lists_.at(kTraits), battle_.stats, battle_.ruleset,
                                                  battle_.ruleset_name, where_, *texts_);
   const json::Object* growth = manifest_.child("growth");
   battle_.growth = progress_compiler::compile_growth(growth != nullptr ? *growth : json::Object(), battle_.ruleset,
                                                      battle_.rules.level_max, structure_where_);
   species_compiler::Scope scope = {indexes_.at(kTypes),     indexes_.at(kPassives), indexes_.at(kMoves),
                                    battle_.growth_names,    battle_.names["stats"], battle_.passive_slots,
                                    battle_.species_fields};
   battle_.species = species_compiler::compile(lists_.at(kSpecies), scope, battle_.rules.level_max,
                                               battle_.chart.types_per_species, where_, *texts_);
   battle_.unowned_items = UnownedItems::read(manifest_, where_, structure_where_);

   if (battle_.unowned_items)
   {
      battle_.unowned_items->check_items(battle_.inventory.items, indexes_.at(kItems).names(), where_);
   }

   battle_.formats = turn_compiler::compile_formats(lists_.at(kFormats), structure_where_, *texts_,
                                                    battle_.layout.party_size);
   battle_.presenters = PresenterCompiler(folder_, *options_.page, source_.files, *texts_)
                           .compile(lists_.at(kPresenters), where_);
   battle_.parties = party_compiler::compile(lists_.at(kParties),
                                             {battle_.species, indexes_.at(kMoves), indexes_.at(kItems),
                                              indexes_.at(kTraits), indexes_.at(kPresenters), battle_.rules,
                                              battle_.layout, battle_.passive_slots, battle_.ai},
                                             where_, *texts_);
}

void BattleCompiler::check_numbers()
{
   int64_t experience = 0;

   for (const std::vector<int64_t>& curve : battle_.growth)
   {
      experience = std::max(experience, std::ranges::max(curve));
   }

   layout_compiler::check_fits(battle_.layout,
                               {{kMoves, std::ssize(battle_.moves)},
                                {"held_item", std::ssize(battle_.items)},
                                {"trait", std::ssize(battle_.traits) - 1},
                                {"level", battle_.rules.level_max},
                                {"passive_selector", std::ssize(battle_.passive_slots) - 1},
                                {"experience", experience}},
                               structure_where_ + ": monster_layout");
   rules_compiler::check_ranges(battle_.ruleset, battle_.ruleset_name, battle_.rules, battle_.species, battle_.parties,
                                battle_.layout, battle_.stats, battle_.traits);
   ResourceChecks checks(battle_.resources, battle_.moves, battle_.ruleset, battle_.ruleset_name, battle_.layout,
                         battle_.rules, battle_.stats);
   checks.check_formulas();
   checks.check_kept(structure_where_);
   checks.check_costs(lists_.at(kMoves), where_);
}

void BattleCompiler::compile_progress()
{
   std::vector<std::string> filled;

   for (const ResourceInfo& pool : battle_.resources)
   {
      if (pool.persist_name)
      {
         filled.push_back(*pool.persist_name);
      }
   }

   battle_.learn = progress_compiler::compile_learn(manifest_.get("learn"), structure_where_);
   battle_.experience = progress_compiler::compile_experience(manifest_.get("exp_policy"), battle_.layout,
                                                              structure_where_);
   battle_.generation = generation_compiler::compile(manifest_.get("generation"), battle_.layout, battle_.ruleset,
                                                     battle_.rules, count_of(battle_.traits), structure_where_, filled,
                                                     battle_.species_fields);
   battle_.recruit = recruit_compiler::compile(manifest_.get(recruit_compiler::kKey), indexes_.at(kStatuses).names(),
                                               battle_.species_fields, battle_.layout, count_of(battle_.items) + 1,
                                               message_names_, pipelines_, structure_where_);
   battle_.storage = StorageInfo::compile(manifest_.get("storage"), battle_.layout, limits_, structure_where_,
                                          *texts_);
}

void BattleCompiler::compile_growth()
{
   battle_.growth_rules = GrowthCompiler(battle_, manifest_, indexes_.at(kTypes), indexes_.at(kPassives)).compile();
   const json::Value& lead = manifest_.get(field_compiler::kLead);
   battle_.field.lead_rule = field_compiler::compile_lead(lead, battle_.growth_rules, structure_where_);
   battle_.field.hook_lead_rule = field_compiler::compile_hook_lead(lead, battle_.growth_rules, structure_where_);
   std::vector<std::string> texts = method_records::expression_texts(manifest_.get(CombineCompiler::kKey));
   append(texts, NurseryCompiler::expression_texts(manifest_));
   append(texts, CallCompiler::expression_texts(manifest_));
   std::tie(battle_.field.actions, battle_.references) = field_compiler::compile_actions(
      manifest_.get(field_compiler::kActions), battle_.growth_rules, battle_.names, structure_where_, texts);
   battle_.field.references = battle_.references;
   battle_.field.effects = battle_.field_effects;
   battle_.field.steps = battle_.step_effects;
}

void BattleCompiler::compile_combinations()
{
   battle_.combine = CombineCompiler::compile(battle_, battle_.combine_records, lists_.at(kSpecies), *texts_);
   NurseryCompiler nursery(battle_, manifest_);
   battle_.combine.eggs = nursery.compile_eggs(*texts_);
   nursery.check_egg_key(battle_.combine.eggs);

   if (battle_.combine.eggs)
   {
      battle_.transfer.mark_egg_role(battle_.combine.eggs->role_name);
   }

   battle_.combine.transfer_flags = nursery.transfer_flags();
   battle_.combine.nurseries = nursery.compile(limits_);
   battle_.combine.has_named_nurseries = manifest_.contains(NurseryCompiler::kNurseries);
   nursery.check_methods();
}

void BattleCompiler::compile_messages()
{
   MessageArguments arguments = method_records::message_arguments(battle_.combine_records);

   for (const auto& [key, more] : recruit_compiler::message_arguments(battle_.recruit))
   {
      arguments[key].insert(more.begin(), more.end());
   }

   battle_.messages = battle_messages::compile(manifest_.get(kMessages, json::Object()), where_, *texts_, arguments);
}

} // namespace

const std::vector<std::pair<std::string, int>>& battle_compiler::limits()
{
   static const Limits kLimits = {
      {kTypes, 32},    {kCategories, 4}, {kStatuses, 63},     {kWeathers, 255}, {kMoves, 0xFFFE},    {kPassives, 255},
      {kItems, 0xFFFE}, {kTraits, 32},   {kSpecies, 0xFFFE}, {kFormats, 255},  {kPresenters, 254}, {kParties, 0xFFFE},
   };
   return kLimits;
}

std::shared_ptr<const BattleInfo> battle_compiler::compile(const std::filesystem::path& path,
                                                           const BattleOptions& options,
                                                           std::vector<std::filesystem::path>* files)
{
   BattleSource source(options.sources);

   // Hands over the files that were read on every way out.
   struct HandOver
   {
      ~HandOver()
      {
         if (to != nullptr)
         {
            append(*to, from);
         }
      }

      const std::vector<std::filesystem::path>& from;
      std::vector<std::filesystem::path>* to;
   } hand_over{source.files, files};

   // Damaged data breaks a compiler in many ways.
   try
   {
      return BattleCompiler(path, options, source).compile();
   }
   catch (const std::logic_error& error)
   {
      refuse(path.filename().string(), ": damaged data (", error.what(), ")");
   }
   catch (const std::bad_optional_access& error)
   {
      refuse(path.filename().string(), ": damaged data (", error.what(), ")");
   }
}

text_format::Arguments battle_compiler::placeholders_of(const std::optional<std::filesystem::path>& scripts,
                                                        const std::shared_ptr<const CodePage>& page,
                                                        const std::string& where)
{
   if (!scripts)
   {
      return {};
   }

   std::string name = scripts->filename().string();
   text_format::Arguments found;

   try
   {
      std::optional<FieldText> text = FieldText::load(*scripts, page);
      found = text ? text->placeholders : text_format::Arguments();
   }
   catch (const StudioError& error)
   {
      refuse(where, ": scripts ", name, ": ", error.what());
   }

   std::vector<std::string> clash;

   for (const auto& [placeholder, code] : found)
   {
      if (text_format::battle_placeholders().contains(placeholder))
      {
         clash.push_back(placeholder);
      }
   }

   if (!clash.empty())
   {
      refuse(where, ": the field placeholder(s) ", join(clash, ", "), " of ", name,
             " are also battle placeholders; rename them");
   }

   return found;
}

} // namespace jasper::battles
