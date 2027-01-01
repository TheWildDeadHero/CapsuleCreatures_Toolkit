/// @file
/// Writes how a battle's creatures grow as the C++ the engine reads (see growth_compiler.h).
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/growth_compiler.h"
#include "compilers/rulesets/formula_code.h"

namespace jasper::battles::growth_writer
{

namespace
{

Lines conditions(const std::vector<GrowthRule>& rules)
{
   if (rules.empty())
   {
      return {"    (void)rule;", "    (void)in;", "    return false;   // no growth rules"};
   }

   Lines lines = {"    switch (rule) {"};
   std::map<const WhenScope*, std::map<std::string, std::string>> codes;

   for (size_t i = 0; i < rules.size(); i++)
   {
      const GrowthRule& rule = rules[i];
      auto [names, is_new] = codes.try_emplace(rule.scope.get());

      if (is_new)
      {
         names->second = rule.scope->codes();
      }

      lines.push_back(message("    case ", i, ":   // ", rule.owner, ": ", rule.expr));
      lines.push_back(message("        return ", formula_code::of(rule.tree, rule.scope->constants, names->second),
                              " != 0;"));
   }

   append(lines, Lines{"    default:", "        (void)in;", "        return false;", "    }"});
   return lines;
}

Lines gain(const std::optional<TrainingInfo>& training)
{
   if (!training)
   {
      return {"    (void)yield;", "    (void)value;", "    (void)total;", "    (void)level;",
              "    return 0;   // no training"};
   }

   return {message("    return ", formula_code::kFormulaPrefix, training->gain, "(yield, value, total, level);")};
}

Lines transforms(const GrowthInfo& growth)
{
   Lines rows;

   for (const SpeciesGrowth& one : growth.species)
   {
      for (const TransformInfo& change : one.transforms)
      {
         rows.push_back(message("    {", change.into, ", ", hex_word(change.also), ", ", change.rule, ", ",
                                hex_byte(change.triggers), ", ", change.takes_item ? 1 : 0, "},   // ", one.name,
                                " -> ", change.into_name));
      }
   }

   return rows_or(std::move(rows), "    {0, 0, 0, 0, 0},");
}

Lines forms(const BattleInfo& battle)
{
   Lines texts;
   Lines rows;

   for (size_t i = 0; i < battle.growth_rules.species.size(); i++)
   {
      const SpeciesInfo& own = battle.species[i];

      for (const FormInfo& form : battle.growth_rules.species[i].forms)
      {
         std::string text = message("kFormSpeciesName", rows.size());
         texts.push_back(codes_line(text, own.text));
         rows.push_back(message(
            "    {{", text, ", battle::kLearn", i, ", AssetKey{", hex_text(own.key), "u}, AssetKey{",
            hex_text(form.front), "u}, AssetKey{", hex_text(form.back), "u}, {", numbers_joined(form.base_stats),
            "}, {", numbers_joined(form.types), "}, {", numbers_joined(form.passives), "}, ", own.growth, ", ",
            own.exp_yield, ", ", own.learnset.size(), ", 0}, ", hex_word(form.rule.value_or(kNone16)), ", ",
            form.name_id, ", ", hex_byte(form.triggers), "},   // ", own.name, " ", form.name));
      }
   }

   Lines lines = std::move(texts);
   lines.emplace_back("const FormData kForms[] = {");
   append(lines, rows_or(std::move(rows), "    {{nullptr, nullptr, AssetKey{0}, AssetKey{0}, AssetKey{0}, {0}, {0}, "
                                          "{0}, 0, 0, 0, 0}, 0, 0, 0},"));
   lines.emplace_back(kEndOfTable);
   return lines;
}

Lines species_rows(const GrowthInfo& growth)
{
   Lines rows;
   size_t transform = 0;
   size_t form = 0;

   for (const SpeciesGrowth& one : growth.species)
   {
      rows.push_back(message("    {", transform, ", ", form, ", ", hex_word(one.base_rule.value_or(kNone16)), ", ",
                             one.transforms.size(), ", ", one.forms.size(), ", ", hex_byte(one.base_triggers),
                             ", {0, 0, 0}},   // ", one.name));
      transform += one.transforms.size();
      form += one.forms.size();
   }

   return rows_or(std::move(rows), "    {0, 0, 0xFFFF, 0, 0, 0, {0, 0, 0}},");
}

Lines context_rows(const std::vector<ContextValue>& contexts)
{
   Lines rows = mapped(contexts, [](const ContextValue& one)
   {
      return message("    {", one.usual, ", ", one.range.low, ", ", one.range.high, ", static_cast<ContextSource>(",
                     one.source, "), {0, 0, 0}},   // ", one.name);
   });
   return rows_or(std::move(rows), "    {0, 0, 0, ContextSource::Game, {0, 0, 0}},");
}

/// @return the roles as bits, the engine's and the custom ones
std::pair<uint32_t, uint32_t> role_bits(const RecordLayout& layout, const std::vector<std::string>& names)
{
   uint32_t engine = 0;
   uint32_t custom = 0;

   for (const std::string& name : names)
   {
      std::optional<RoleShape> role = layout.find(name) ? layout.find(name) : layout.find_unstored(name);
      bool is_custom = role.value().id >= RecordLayout::kFirstCustom;
      (is_custom ? custom : engine) |= 1U << (is_custom ? role->id - RecordLayout::kFirstCustom : role->id);
   }

   return {engine, custom};
}

Lines data(const BattleInfo& battle)
{
   const GrowthInfo& growth = battle.growth_rules;
   const TransformationInfo& change = growth.transformation;
   std::string role = change.form_role ? message("monster::RoleId{", hex_byte(*change.form_role), "}")
                                       : "monster::kNoRole";
   auto [engine, custom] = role_bits(battle.layout, growth.rederive);
   std::string training = "{0, 0, {0}, 0, 0xFF}";

   if (growth.training)
   {
      int point = growth.training->point ? battle.ruleset.points.at(*growth.training->point).id : kNone8;
      training = message("{", growth.training->stat_cap, ", ", growth.training->total_cap, ", {",
                         numbers_joined(growth.training->yields), "}, 1, ", hex_byte(point), "}");
   }

   size_t transform_count = 0;
   size_t form_count = 0;

   for (const SpeciesGrowth& one : growth.species)
   {
      transform_count += one.transforms.size();
      form_count += one.forms.size();
   }

   return {
      message("static_assert(", change.contexts.size(),
              " <= kMaxContextValues, \"more context values than the engine holds\");"),
      "const GrowthData kGrowth = {",
      message("    kTransforms, kForms, kSpeciesGrowth, kContexts, ", transform_count, ", ", form_count, ", ",
              growth.species.size(), ", ", hex_word(growth.blocked.value_or(kNone16)), ","),
      message("    {", hex_text(engine), "u, ", hex_text(custom), "u}, ", role, ", ", change.contexts.size(), ", ",
              hex_byte(change.cancel), ", ", change.learn ? 1 : 0, ","),
      message("    ", training),
      kEndOfTable,
      "",
   };
}

} // namespace

Lines write(const BattleInfo& battle)
{
   const GrowthInfo& growth = battle.growth_rules;
   Lines lines = {
      "namespace capsule::rules {",
      "",
      "/// Whether growth rule @p rule holds (generated from the transformation rules and forms; G4).",
      "bool growth_when(int32_t rule, const growth::WhenInputs& in) {",
   };
   append(lines, conditions(growth.rules));
   append(lines, Lines
   {
      "}",
      "",
      "/// The training gain of one stat for one defeated foe (structure training.gain; G4).",
      "int32_t train_gain(int32_t yield, int32_t value, int32_t total, int32_t level) {",
   });
   append(lines, gain(growth.training));
   append(lines, Lines{"}", "", "} // namespace capsule::rules", "", "namespace capsule::growth {", "", "namespace {",
                       "", "const TransformRule kTransforms[] = {"});
   append(lines, transforms(growth));
   lines.emplace_back(kEndOfTable);
   append(lines, forms(battle));
   lines.emplace_back("const SpeciesGrowth kSpeciesGrowth[] = {");
   append(lines, species_rows(growth));
   append(lines, Lines{kEndOfTable, "const ContextValue kContexts[] = {"});
   append(lines, context_rows(growth.transformation.contexts));
   append(lines, Lines{kEndOfTable, "", "} // namespace", ""});
   append(lines, data(battle));
   append(lines, Lines{"} // namespace capsule::growth", ""});
   return lines;
}

Lines write_ids(const GrowthInfo& growth, const std::string& source)
{
   constexpr const char* kByte = "uint8_t";
   IdentifierLines ids(source, "growth");
   auto count = [&](const std::string& name, size_t number)
   {
      ids.lines.push_back(message("inline constexpr int ", name, " = ", number, ";"));
   };
   const std::vector<std::string>& triggers = WhenScope::triggers();

   for (size_t i = 0; i < triggers.size(); i++)
   {
      ids.add("TRIGGER_" + ident(triggers[i]), kByte, std::to_string(i));
   }

   count("NUM_TRIGGERS", triggers.size());
   const std::vector<ContextValue>& contexts = growth.transformation.contexts;

   for (size_t i = 0; i < contexts.size(); i++)
   {
      std::string name = "CONTEXT_" + ident(contexts[i].name);
      ids.add(name, kByte, std::to_string(i));

      for (size_t k = 0; k < contexts[i].values.size(); k++)
      {
         ids.add(message(name, "_", ident(contexts[i].values[k])), "int32_t", std::to_string(k));
      }
   }

   count("NUM_CONTEXTS", contexts.size());

   for (size_t i = 0; i < growth.form_names.size(); i++)
   {
      ids.add("FORM_" + ident(growth.form_names[i]), kByte, std::to_string(i));
   }

   count("NUM_FORM_NAMES", growth.form_names.size());
   ids.lines.emplace_back();
   return ids.lines;
}

} // namespace jasper::battles::growth_writer
