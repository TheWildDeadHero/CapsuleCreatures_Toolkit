/// @file
/// See pipeline_contracts.h.
#include "compilers/rulesets/pipeline_contracts.h"

#include <algorithm>

#include "json/json_text.h"

namespace jasper::pipeline_contracts
{

namespace
{

using namespace ruleset_limits;

constexpr Bounds kU16 = {0, kU16Max};
constexpr Bounds kI16 = {INT16_MIN, INT16_MAX};
constexpr Bounds kU8 = {0, kByteMax};
constexpr Bounds kValue = {0, kCombineValueMax};

constexpr std::string_view kOptionalSteps = R"json({
   "effect_odds": [
      {"let": "chance", "expr": "effect_chance"},
      {"let": "out_of", "expr": "effect_out_of"},
      {"roll": "r", "span": "if(chance < out_of, out_of, 0)"},
      {"let": "hit", "expr": "chance >= out_of || r < chance"}
   ],
   "ai_score": [{"let": "score", "expr": "0"}],
   "recruit_odds": [{"let": "sure", "expr": "0"}, {"let": "chance", "expr": "0"}, {"let": "out_of", "expr": "1"}],
   "encounter_rate": [{"let": "sure", "expr": "0"},
                      {"let": "chance", "expr": "if(rate_m <= 256, rate_n * rate_scale, rate_n * rate_scale >> 8)",
                       "range": [0, 65536]},
                      {"let": "out_of", "expr": "if(rate_m <= 256, rate_m << 8, rate_m)", "range": [1, 65536]}],
   "encounter_level": [{"roll": "r", "span": "max_level - min_level + 1"}, {"let": "level", "expr": "min_level + r"}],
   "combine_odds": [{"let": "odds", "expr": "min(value, 65535)"}],
   "combine_fee": [{"let": "fee", "expr": "value"}],
   "nursery_gain": [{"let": "gain", "expr": "1"}],
   "nursery_fee": [{"let": "fee", "expr": "0"}]
})json";

std::vector<PipelineContract> all_pipelines()
{
   std::vector<std::pair<std::string, Bounds>> chance = {{"hit", kBoolRange}, {"chance", kU16}, {"out_of", kU16}};
   std::vector<std::pair<std::string, Bounds>> crit = {{"crit", kBoolRange}, {"chance", kU16}, {"out_of", kU16}};
   std::vector<std::pair<std::string, Bounds>> odds = {
      {"sure", kBoolRange}, {"chance", {0, kDrawSpan}}, {"out_of", {1, kDrawSpan}}};

   return {
      {"damage", "DamageInputs",
       {"level", "move_power", "offense_raw", "offense_stage", "defense_raw", "defense_stage", "crit", "spread",
        "same_type", "type_exp", "offense_stage_id", "defense_stage_id"},
       {{"damage", kU16}}},
      {"self_hit", "SelfHitInputs",
       {"level", "move_power", "offense_raw", "offense_stage", "defense_raw", "defense_stage", "offense_stage_id",
        "defense_stage_id"},
       {{"damage", kU16}}},
      {"speed", "SpeedInputs", {"speed_raw", "speed_stage", "speed_stage_id"}, {{"speed", {1, kU16Max}}}},
      {"accuracy", "AccuracyInputs", {"move_accuracy", "accuracy_stage", "evasion_stage"}, chance},
      {"crit", "CritInputs", {"crit_stage", "move_crit_stage"}, crit},
      {"effect_odds", "EffectOddsInputs",
       {"effect_chance", "effect_out_of", "user_stat", "target_stat", "user_level", "target_level"}, chance},
      {"ai_score", "AiScoreInputs",
       {"so_far", "damage", "ko", "damaging", "move_accuracy", "move_statuses", "user_hp", "user_max_hp", "target_hp",
        "target_max_hp", "turn"},
       {{"score", kI16}}},
      {"recruit_odds", "RecruitOddsInputs",
       {"target_hp", "target_max_hp", "recruit_rate", "bonus", "status_bonus", "target_level", "user_level", "turn",
        "rate_bonus"},
       odds},
      {"encounter_rate", "EncounterRateInputs", {"rate_n", "rate_m", "rate_scale", "lead_level", "method"}, odds,
       false},
      {"encounter_level", "EncounterLevelInputs", {"min_level", "max_level", "lead_level", "level_bias", "method"},
       {{"level", kU8}}, false},
      {"combine_odds", "CombineOddsInputs",
       {"method", "count", "level_min", "level_max", "level_avg", "same_species", "value"}, {{"odds", kU16}}, false},
      {"combine_fee", "CombineFeeInputs",
       {"method", "count", "level_min", "level_max", "level_avg", "result_level", "value"}, {{"fee", kValue}}, false},
      {"nursery_gain", "NurseryGainInputs", {"level", "slot"}, {{"gain", kU16}}, false},
      {"nursery_fee", "NurseryFeeInputs", {"levels_gained", "level", "count"}, {{"fee", kValue}}, false}};
}

Bounds stage_range(const PipelineBattle& battle, std::string_view kind)
{
   std::vector<int64_t> ends;

   for (const StageScale& stage : battle.stages)
   {
      if (stage.kind == kind)
      {
         ends.insert(ends.end(), {stage.range.low, stage.range.high});
      }
   }

   return ends.empty() ? Bounds{} : Bounds::around(ends);
}

} // namespace

const std::vector<std::string>& holder_sources()
{
   static const std::vector<std::string> kSources = {"passive", "item", "status", "side", "volatile"};
   return kSources;
}

const std::vector<std::string>& holders()
{
   static const std::vector<std::string> kHolders = {"user", "target", "self"};
   return kHolders;
}

const std::vector<std::string>& point_sources()
{
   static const std::vector<std::string> kSources = {
      "user.passive", "user.item", "user.status", "target.passive", "target.item", "target.status", "weather", "move",
      "user.side", "target.side", "user.volatile", "target.volatile"};
   return kSources;
}

const std::vector<std::pair<std::string, std::vector<std::string>>>& formula_slots()
{
   static const std::vector<std::pair<std::string, std::vector<std::string>>> kSlots = {
      {"exp_gain", {"yield", "level", "victor_level", "participants", "foe_rank", "outsider"}},
      {"reward", {"reward_base", "level"}},
      {"escape_odds", {"speed", "foe_speed", "attempts"}}};
   return kSlots;
}

const std::vector<std::string>* slot_inputs(std::string_view name)
{
   auto found = std::ranges::find_if(formula_slots(), [&](const auto& slot) { return slot.first == name; });
   return found != formula_slots().end() ? &found->second : nullptr;
}

const std::vector<std::string>& stat_inputs()
{
   static const std::vector<std::string> kInputs = {"base", "gene", "training", "awaken", "level", "trait_pct"};
   return kInputs;
}

const Values& input_defaults()
{
   static const Values kDefaults = {{"offense_stage_id", kNoStage}, {"defense_stage_id", kNoStage},
                                    {"speed_stage_id", kNoStage}, {"rate_bonus", 0}};
   return kDefaults;
}

const std::vector<PipelineContract>& pipelines()
{
   static const std::vector<PipelineContract> kPipelines = all_pipelines();
   return kPipelines;
}

const PipelineContract* find(std::string_view name)
{
   auto found = std::ranges::find(pipelines(), name, &PipelineContract::name);
   return found != pipelines().end() ? &*found : nullptr;
}

const json::Object& optional_pipelines()
{
   static const json::Value kSteps = json::parse(kOptionalSteps);
   return *kSteps.object();
}

std::map<std::string, Ranges> input_ranges(const PipelineBattle& battle)
{
   const ChartScale& chart = battle.chart;
   std::vector<int64_t> powers = {0};

   if (chart.combine == "exponent")
   {
      powers.insert(powers.end(), chart.exps.begin(), chart.exps.end());
   }

   Bounds exponents = Bounds::around(powers);
   Bounds stage = stage_range(battle, "stat");
   Bounds crit = stage_range(battle, "crit");
   Bounds stat = {1, battle.stat_cap};
   Bounds spent_stat = {0, battle.stat_cap};
   Bounds level = {1, battle.level_max};
   Bounds lead_level = {0, battle.level_max};
   Bounds power = {1, kU16Max >> kQ8Shift};
   Bounds id = {0, kNoStage};
   Bounds combination = {0, kMaxCombineMethods - 1};
   Bounds count = {kPairCount, kMaxCombineCount};
   Bounds method = {0, kMaxEncounterMethod};

   Ranges hit = {{"level", level}, {"move_power", power}, {"offense_raw", stat}, {"offense_stage", stage},
                 {"defense_raw", stat}, {"defense_stage", stage}, {"offense_stage_id", id}, {"defense_stage_id", id}};
   Ranges damage = hit;
   damage.insert({{"crit", kBoolRange}, {"spread", kBoolRange}, {"same_type", kBoolRange},
                  {"type_exp", {chart.types * exponents.low, chart.types * exponents.high}}});
   Ranges combine = {{"method", combination}, {"count", count}, {"level_min", level}, {"level_max", level},
                     {"level_avg", level}, {"value", kValue}};
   Ranges combine_odds = combine;
   combine_odds["same_species"] = kBoolRange;
   Ranges combine_fee = combine;
   combine_fee["result_level"] = level;

   std::map<std::string, Ranges> found = {
      {"damage", damage},
      {"self_hit", hit},
      {"speed", {{"speed_raw", stat}, {"speed_stage", stage}, {"speed_stage_id", id}}},
      {"accuracy",
       {{"move_accuracy", power}, {"accuracy_stage", stage_range(battle, "accuracy")},
        {"evasion_stage", stage_range(battle, "evasion")}}},
      {"crit", {{"crit_stage", crit}, {"move_crit_stage", {0, crit.high}}}},
      {"effect_odds",
       {{"effect_chance", {1, kU16Max}}, {"effect_out_of", {1, kU16Max}}, {"user_stat", spent_stat},
        {"target_stat", spent_stat}, {"user_level", level}, {"target_level", level}}},
      {"ai_score",
       {{"so_far", kI16}, {"damage", kU16}, {"ko", kBoolRange}, {"damaging", kBoolRange},
        {"move_accuracy", {0, kPercentMax}}, {"move_statuses", kU8}, {"user_hp", spent_stat}, {"user_max_hp", stat},
        {"target_hp", spent_stat}, {"target_max_hp", stat}, {"turn", kU16}}},
      {"recruit_odds",
       {{"target_hp", spent_stat}, {"target_max_hp", stat}, {"recruit_rate", kU8}, {"bonus", kU8},
        {"status_bonus", kU8}, {"target_level", level}, {"user_level", level}, {"turn", kU16},
        {"rate_bonus", {-kByteMax, kByteMax}}}},
      {"encounter_rate",
       {{"rate_n", kU16}, {"rate_m", {1, kU16Max}}, {"rate_scale", {0, kMaxRateScale}}, {"lead_level", lead_level},
        {"method", method}}},
      {"encounter_level",
       {{"min_level", level}, {"max_level", level}, {"lead_level", lead_level}, {"level_bias", kU8},
        {"method", method}}},
      {"combine_odds", combine_odds},
      {"combine_fee", combine_fee},
      {"nursery_gain", {{"level", level}, {"slot", {0, kMaxNurserySlots - 1}}}},
      {"nursery_fee", {{"levels_gained", lead_level}, {"level", level}, {"count", {0, kMaxNurserySlots}}}}};

   for (const auto& [name, given] : battle.inputs)
   {
      for (const auto& [input, range] : given)
      {
         found[name][input] = range;
      }
   }

   return found;
}

} // namespace jasper::pipeline_contracts
