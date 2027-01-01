/// @file
/// Compiles how creatures grow: transformations, forms and training.
#pragma once

#include <string>
#include <vector>

#include "compilers/battles/growth_info.h"
#include "compilers/battles/name_index.h"
#include "compilers/battles/source_lines.h"
#include "compilers/rulesets/ruleset.h"
#include "json/value.h"

namespace jasper::battles
{

struct BattleInfo;
struct SpeciesInfo;

class GrowthCompiler
{
public:
   static constexpr int kMaxRules = kNone16 - 1;
   static constexpr int kMaxTransforms = 8;                         ///< Of a species.
   static constexpr int kMaxForms = 15;                             ///< Of a species.
   static constexpr const char* kBaseForm = "base";                 ///< A species' own form.
   static constexpr const char* kTrainingRole = "stat_training";

   /// @return what a formula of training gets
   static const std::vector<std::string>& gain_arguments();

   static std::vector<ContextValue> compile_contexts(const json::Value& value, const std::string& where);

   /// @return the names of all forms, each once, the species' own first
   static std::vector<std::string> form_names(const json::Array& species);

   static TransformationInfo compile_transformation(const json::Value& value, const RecordLayout& layout,
                                                    const std::string& where);

   /// @param battle    what was compiled before: names, creatures, layout and rules
   /// @param manifest  the whole battle
   GrowthCompiler(const BattleInfo& battle, const json::Object& manifest, const NameIndex& types,
                  const NameIndex& passives);

   GrowthInfo compile();

private:
   int add(GrowthRule rule);
   std::vector<std::string> rederived_roles() const;
   SpeciesGrowth compile_species(const SpeciesInfo& species, const json::Object& entry, const std::string& place,
                                 const std::vector<std::string>& names);
   TransformInfo compile_transform(const json::Value& value, const SpeciesInfo& species, const std::string& place);
   int compile_base(const json::Object& form, const SpeciesInfo& species, bool is_known, const std::string& place);
   int compile_form_rule(const json::Object& form, const SpeciesInfo& species, const std::string& name,
                         const std::string& place);
   FormInfo compile_form(const json::Object& form, const SpeciesInfo& species, const std::vector<FormInfo>& before,
                         const std::vector<std::string>& names, const std::string& place);
   std::vector<int> form_types(const json::Value& value, const SpeciesInfo& species, const std::string& place) const;
   std::vector<int> form_base(const json::Value& value, const std::string& place) const;
   std::vector<int> form_passives(const json::Value& value, const std::string& place) const;
   std::optional<TrainingInfo> compile_training(const json::Value& value) const;
   const Formula& gain_formula(const OrderedMap<Formula>& formulas, const json::Value& value,
                               const std::string& place) const;
   std::vector<int> compile_yields(const json::Value& value, const std::string& place, int& most) const;
   void check_gain(const Formula& gain, const std::vector<Bounds>& need) const;

   const BattleInfo& battle_;
   const json::Object& manifest_;
   const NameIndex& types_;
   const NameIndex& passives_;
   GrowthInfo found_;
};

namespace growth_writer
{

Lines write(const BattleInfo& battle);

/// @param source  the battle's file, for the messages
Lines write_ids(const GrowthInfo& growth, const std::string& source);

} // namespace growth_writer

} // namespace jasper::battles
