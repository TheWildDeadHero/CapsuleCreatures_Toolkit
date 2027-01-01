/// @file
/// Everything a battle compiles to.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <vector>

#include "compilers/battles/ai_profiles.h"
#include "compilers/battles/battle_context.h"
#include "compilers/battles/battle_names.h"
#include "compilers/battles/call_compiler.h"
#include "compilers/battles/chart_compiler.h"
#include "compilers/battles/combine_info.h"
#include "compilers/battles/condition_info.h"
#include "compilers/battles/content_info.h"
#include "compilers/battles/delayed_hits.h"
#include "compilers/battles/field_compiler.h"
#include "compilers/battles/generation_compiler.h"
#include "compilers/battles/growth_info.h"
#include "compilers/battles/inventory_compiler.h"
#include "compilers/battles/point_handlers.h"
#include "compilers/battles/presenter_compiler.h"
#include "compilers/battles/progress_compiler.h"
#include "compilers/battles/record_layout.h"
#include "compilers/battles/recruit_compiler.h"
#include "compilers/battles/resource_compiler.h"
#include "compilers/battles/rules_compiler.h"
#include "compilers/battles/stat_compiler.h"
#include "compilers/battles/storage_compiler.h"
#include "compilers/battles/transfer_table.h"
#include "compilers/battles/turn_compiler.h"
#include "compilers/battles/unowned_items.h"
#include "compilers/effects/effect_bank.h"
#include "compilers/effects/effect_catalog.h"
#include "compilers/rulesets/ruleset.h"

namespace jasper::battles
{

struct BattleInfo
{
   std::string name;               ///< The name of the battle's file.
   std::string structure_name;
   std::string ruleset_name;
   Ruleset ruleset;
   BattleNames names = {};
   std::vector<StatInfo> stats = {};
   std::vector<PassiveSlot> passive_slots = {};
   RecordLayout layout = {};
   TransferTable transfer = {};
   std::vector<StageInfo> stages = {};
   std::vector<CategoryInfo> categories = {};
   RulesInfo rules = {};
   TurnInfo turn = {};
   std::vector<ResourceInfo> resources = {};
   std::vector<TypeInfo> types = {};
   ChartInfo chart = {};
   std::vector<std::string> move_flags = {};
   std::vector<StatusInfo> statuses = {};
   std::vector<WeatherInfo> weathers = {};
   std::vector<VolatileInfo> volatiles = {};
   std::vector<SideConditionInfo> side_conditions = {};
   std::vector<FieldConditionInfo> field_conditions = {};
   int weather_suppress_tags = 0;
   std::vector<DelayedHit> delayed_hits = {};
   std::vector<FieldEffect> field_effects = {};
   std::vector<StepEffect> step_effects = {};
   std::vector<MethodRecord> combine_records = {};
   AiProfiles ai = {};
   std::optional<std::vector<int>> hit_categories = {};
   std::vector<MoveInfo> moves = {};
   std::vector<SpeciesField> species_fields = {};
   battle_context::NameLists context = {};
   std::vector<HolderInfo> passives = {};
   std::vector<HolderInfo> items = {};
   PointHandlers points = {};
   std::vector<Codes> texts = {};
   effects::Catalog catalog = effects::Catalog();
   effects::Bank bank = {};
   InventoryInfo inventory = {};
   std::vector<TraitInfo> traits = {};
   std::vector<std::string> growth_names = {};
   std::vector<std::vector<int64_t>> growth = {};
   std::vector<SpeciesInfo> species = {};
   std::optional<UnownedItems> unowned_items = {};
   std::vector<FormatInfo> formats = {};
   std::vector<PresenterInfo> presenters = {};
   std::vector<PartyInfo> parties = {};
   LearnInfo learn = {};
   ExperienceInfo experience = {};
   std::vector<GenerationEntry> generation = {};
   std::optional<RecruitInfo> recruit = {};
   StorageInfo storage = {};
   GrowthInfo growth_rules = {};
   std::vector<GameReference> references = {};    ///< The flags and variables of the game that conditions ask.
   FieldInfo field = {};
   CombineInfo combine = {};
   std::optional<CallInfo> calls = {};
   BoundRuleset pipelines = {};
   std::vector<std::optional<Codes>> messages = {};
   std::vector<std::string> resource_formulas = {};

   std::vector<std::string> species_names() const;

   /// @return whether anything has a handler for a point of the ruleset
   bool has_handler(const std::string& point) const;
};

} // namespace jasper::battles
