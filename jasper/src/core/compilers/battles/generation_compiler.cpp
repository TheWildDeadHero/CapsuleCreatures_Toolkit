/// @file
/// See generation_compiler.h.
#include "compilers/battles/generation_compiler.h"

#include <algorithm>

#include "collections.h"
#include "compilers/battles/when_scope.h"
#include "compilers/rulesets/formula_bounds.h"
#include "compilers/rulesets/formula_code.h"
#include "compilers/rulesets/formula_parser.h"
#include "compilers/rulesets/ruleset_compiler.h"

namespace jasper::battles
{

int GenerationEntry::kind_id() const
{
   return index_of(generation_compiler::kinds(), kind);
}

namespace generation_compiler
{

namespace
{

constexpr const char* kRandom = "random";
constexpr const char* kWide = "wide";
constexpr const char* kWideLowFirst = "wide_low_first";
constexpr const char* kConstant = "constant";
constexpr const char* kPassiveSlot = "passive_slot";
constexpr const char* kRandomRange = "random_range";
constexpr const char* kRange = "range";
constexpr const char* kOrder = "order";
constexpr const char* kLast = "last";
constexpr const char* kTrait = "trait";
constexpr const char* kTraitCount = "TRAIT_COUNT";
constexpr int64_t kOneDraw = int64_t{1} << 16;
constexpr int64_t kTwoDraws = int64_t{1} << 32;

const Keys kEntryKeys = {kDerived, kOrder, "role", kRange, kConstant, kRandomRange};

class Compiler
{
public:
   Compiler(const RecordLayout& layout, const Constants& constants, int traits, std::vector<std::string> filled,
            const std::vector<SpeciesField>& fields) :
      layout_(layout), constants_(constants), traits_(traits), filled_(std::move(filled)), fields_(fields)
   {
   }

   std::optional<GenerationEntry> compile(const json::Value& value, const std::string& where)
   {
      static const std::vector<std::string> kWays = {kRandomRange, kConstant, kDerived};
      const json::Object& given = check_keys(value, kEntryKeys, where);
      std::vector<std::string> chosen = kept(kWays, [&](const std::string& way) { return given.contains(way); });

      if (chosen.size() != 1)
      {
         refuse(where, ": give exactly one of random_range, constant or derived");
      }

      if (given.contains(kRange) && chosen[0] != kDerived)
      {
         refuse(where, ".range: only a derived entry declares its range");
      }

      if (given.contains(kOrder) && chosen[0] != kRandomRange)
      {
         refuse(where, ".order: only a wide random_range has a draw order");
      }

      GenerationEntry entry = role_of(given.get("role"), where);
      int64_t top = layout_.highest_value(entry.role);

      if (chosen[0] == kConstant)
      {
         entry.kind = kConstant;
         entry.value = whole(given.get(kConstant), 0, top, where + ".constant");
         return entry;
      }

      return chosen[0] == kRandomRange ? random(std::move(entry), given, top, where)
                                       : derive(std::move(entry), given, top, where);
   }

private:
   GenerationEntry role_of(const json::Value& value, const std::string& where) const
   {
      if (value.text() == nullptr)
      {
         refuse(where, ".role: names a record role");
      }

      const std::string& name = *value.text();

      if (contains(filled_, name))
      {
         refuse(where, ".role: ", quote(name), " is set by the engine when it makes a record (", join(filled_, ", "),
                ")");
      }

      std::optional<RoleShape> role = layout_.find(name) ? layout_.find(name) : layout_.find_unstored(name);

      if (role)
      {
         return {name, role->id, role->count};
      }

      int id = RecordLayout::number_of(name);

      if (id < 0 || contains(RecordLayout::retired_roles(), name))
      {
         refuse(where, ".role: ", quote(name), " is neither an engine role nor a custom role of the layout");
      }

      return {name, id, at(layout_.counts, id)};
   }

   std::optional<GenerationEntry> random(GenerationEntry entry, const json::Object& given, int64_t top,
                                         const std::string& where) const
   {
      std::string place = where + ".random_range";
      const json::Array* ends = given.array(kRandomRange);

      if (ends == nullptr || ends->size() != kPair)
      {
         refuse(place, ": [lo, hi]");
      }

      std::optional<int64_t> low = bound((*ends)[0], entry.role, top, place + "[0]");
      std::optional<int64_t> high = bound((*ends)[1], entry.role, top, place + "[1]");

      if (!high)
      {
         if (low != 0)
         {
            refuse(place, ": the passive slots start at 0");
         }

         entry.kind = kPassiveSlot;
         return entry;
      }

      if (entry.role == kTrait && (*ends)[1].is(kLast) && traits_ == 0)
      {
         return std::nullopt;
      }

      if (!low || *low > *high)
      {
         refuse(place, ": [lo, hi] with lo <= hi");
      }

      draw(entry, given, *low, *high - *low + 1, where);

      if (given.contains(kOrder) && entry.kind == kRandom)
      {
         refuse(where, ".order: only a wide random_range (two draws) has a draw order");
      }

      return entry;
   }

   static void draw(GenerationEntry& entry, const json::Object& given, int64_t low, int64_t span,
                    const std::string& where)
   {
      entry.value = low;

      if (span <= kOneDraw)
      {
         entry.kind = kRandom;
         entry.span = span;
         return;
      }

      if ((span & (span - 1)) != 0 || span > kTwoDraws)
      {
         refuse(where, ".random_range: more than ", kOneDraw,
                " values must be a power of two of them (two draws), got ", span);
      }

      std::vector<std::string> names = mapped(wide_orders(), [](const auto& one) { return one.first; });
      json::Value order = given.get(kOrder, names[0]);
      int index = position(names, order);

      if (index < 0)
      {
         refuse(where, ".order: one of ", join(names, ", "), ", got ", quote(order));
      }

      entry.kind = at(wide_orders(), index).second;
      entry.span = span - 1;
   }

   /// @return an end of a range, or nothing for the last passive slot
   std::optional<int64_t> bound(const json::Value& value, const std::string& role, int64_t top,
                                const std::string& where) const
   {
      if (value.is("max"))
      {
         return top;
      }

      if (!value.is(kLast))
      {
         return whole(value, 0, top, where);
      }

      if (!contains(last_roles(), role))
      {
         refuse(where, ": ", quote(kLast), " is the last value of ", join(last_roles(), " or "));
      }

      return role == kTrait ? std::optional<int64_t>(traits_ - 1) : std::nullopt;
   }

   GenerationEntry derive(GenerationEntry entry, const json::Object& given, int64_t top, const std::string& where)
   {
      Bounds range = given.contains(kRange)
         ? ruleset_compiler::check_range(given.get(kRange), constants_, where + ".range")
         : Bounds{0, top};

      if (range.low < 0 || range.high > top)
      {
         refuse(where, ".range: must lie within [0, ", top, "] (the role's values)");
      }

      Ranges ranges;
      std::vector<std::string> names;
      auto add = [&](const std::string& name, const Bounds& bounds)
      {
         ranges[name] = bounds;
         names.push_back(name);
      };

      for (const auto& [name, input] : inputs_of(layout_))
      {
         add(name, {0, input.mask});
      }

      for (const SpeciesField& field : fields_)
      {
         add(kSpeciesPrefix + field.name, {0, field.max()});
      }

      add(kElement, {0, std::max(entry.count - 1, 0)});
      std::string place = where + ".derived";
      FormulaNode tree = FormulaParser::parse(given.get(kDerived), names, constants_, place);
      Bounds bounds = bounds_of(tree, ranges, constants_, place);
      std::set<std::string> used = tree.used_inputs();
      entry.kind = kDerived;
      entry.derived = formulas_++;
      entry.formula = Formula{entry.role, {used.begin(), used.end()}, std::move(tree), *given.text(kDerived), range,
                              bounds, std::move(ranges), constants_};
      return entry;
   }

   const RecordLayout& layout_;
   const Constants& constants_;
   int traits_;
   std::vector<std::string> filled_;
   const std::vector<SpeciesField>& fields_;
   int formulas_ = 0;
};

/// Checks that what is computed on read has exactly one way.
void check_unstored(const std::vector<GenerationEntry>& entries, const RecordLayout& layout, const std::string& where)
{
   for (const CustomRole& role : layout.unstored)
   {
      std::vector<std::string> found;

      for (const GenerationEntry& entry : entries)
      {
         if (entry.role == role.name)
         {
            found.push_back(entry.kind);
         }
      }

      if (found.size() != 1 || !contains(unstored_ways(), found[0]))
      {
         refuse(where, ": the unstored role ", quote(role.name), " is computed on read: give it exactly one ",
                join(unstored_ways(), " or "), " entry (it has ", listed(found), ")");
      }
   }
}

bool is_field(const std::string& name)
{
   return name.starts_with(kSpeciesPrefix);
}

} // namespace

const std::vector<std::string>& kinds()
{
   static const std::vector<std::string> kKinds = {kRandom, kWide, kConstant, kPassiveSlot, kDerived, kWideLowFirst};
   return kKinds;
}

const std::vector<std::string>& by_engine()
{
   static const std::vector<std::string> kRoles = {"species_key", "level", "experience", "moves"};
   return kRoles;
}

const std::vector<std::pair<std::string, std::string>>& wide_orders()
{
   static const std::vector<std::pair<std::string, std::string>> kOrders = {{"high_first", kWide},
                                                                            {"low_first", kWideLowFirst}};
   return kOrders;
}

const std::vector<std::string>& last_roles()
{
   static const std::vector<std::string> kRoles = {kTrait, "passive_selector"};
   return kRoles;
}

const std::vector<std::string>& unstored_ways()
{
   static const std::vector<std::string> kUnstored = {kDerived, kConstant};
   return kUnstored;
}

OrderedMap<RecordInput> inputs_of(const RecordLayout& layout)
{
   OrderedMap<RecordInput> found;
   std::vector<std::string> custom = mapped(layout.custom, &CustomRole::name);
   std::vector<std::string> names = without(RecordLayout::role_names(), custom);
   append(names, custom);

   for (const std::string& name : names)
   {
      std::optional<RoleShape> role = layout.find(name);

      if (!role || role->count != 1)
      {
         continue;
      }

      if (role->width > kMaxWholeBits)
      {
         found.set(name + "_hi", {role->id, name, kHalfBits, kHalfMask, true});
         found.set(name + "_lo", {role->id, name, 0, kHalfMask, true});
      }
      else
      {
         found.set(name, {role->id, name, 0, (int64_t{1} << role->width) - 1, false});
      }
   }

   return found;
}

Constants constants_of(const Ruleset& ruleset, const RulesInfo& rules)
{
   Constants constants = ruleset.constants;
   constants["STAT_CAP"] = rules.stat_cap;
   constants["LEVEL_MAX"] = rules.level_max;
   return constants;
}

std::vector<GenerationEntry> compile(const json::Value& value, const RecordLayout& layout, const Ruleset& ruleset,
                                     const RulesInfo& rules, int traits, const std::string& where,
                                     const std::vector<std::string>& filled, const std::vector<SpeciesField>& fields)
{
   std::string place = where + ": generation";
   json::Value entries = value.is_null() ? json::Value(json::Array()) : value;

   if (entries.array() == nullptr || entries.array()->size() > kMaxEntries)
   {
      refuse(place, ": a list of at most ", kMaxEntries, " entries");
   }

   Constants constants = constants_of(ruleset, rules);

   if (!constants.emplace(kTraitCount, traits).second)
   {
      refuse(place, ": the ruleset's constant ", kTraitCount, " clashes with the generation's own");
   }

   std::vector<std::string> engine = by_engine();
   append(engine, filled);
   Compiler compiler(layout, constants, traits, std::move(engine), fields);
   std::vector<GenerationEntry> found;

   for (size_t i = 0; i < entries.array()->size(); i++)
   {
      if (std::optional<GenerationEntry> entry = compiler.compile((*entries.array())[i], message(place, "[", i, "]")))
      {
         found.push_back(std::move(*entry));
      }
   }

   check_unstored(found, layout, place);
   return found;
}

Lines write(const std::vector<GenerationEntry>& entries)
{
   Lines rows = mapped(entries, [](const GenerationEntry& one)
   {
      return message("    {", one.value, "u, ", one.span, "u, ", one.id, ", ", one.kind_id(), ", ", one.count, ", ",
                     one.derived, "},   // ", one.role, ": ", one.kind);
   });
   Lines lines = {"const GenData kGeneration[] = {"};
   append(lines, rows_or(std::move(rows), "    {0u, 0u, 0, 0, 0, 0},"));
   lines.emplace_back(kEndOfTable);
   return lines;
}

Lines write_fields(const std::vector<SpeciesInfo>& species, const std::vector<SpeciesField>& fields,
                   const std::vector<GenerationEntry>& entries, bool is_read_by_logic)
{
   bool is_derived = std::ranges::any_of(entries, [](const GenerationEntry& one)
   {
      return one.formula && std::ranges::any_of(one.formula->inputs, is_field);
   });
   const Lines kReader = {
      "/// A species field of a species (effect logic's `species_field(NAME)`).",
      "/// @param species  species index",
      "/// @param field    species_fields index",
      "/// @return the value",
      "int32_t species_field_of(int32_t species, int32_t field) {",
   };

   if (fields.empty() || !(is_derived || is_read_by_logic))
   {
      Lines lines = kReader;
      append(lines, Lines{"    (void)species;", "    (void)field;", "    return 0;   // no species field is read", "}",
                          ""});
      return lines;
   }

   int most = std::ranges::max(mapped(fields, &SpeciesField::max));
   const char* type = most <= kU8Max ? "uint8_t" : most <= kHalfMask ? "uint16_t" : "uint32_t";
   std::string usual = numbers_joined(mapped(fields, &SpeciesField::usual));
   Lines rows = mapped(species, [&](const SpeciesInfo& one)
   {
      std::vector<int> values = mapped(fields, [&](const SpeciesField& field) { return one.fields.at(field.name); });
      return message("    {", numbers_joined(values), "},   // ", one.name);
   });
   Lines lines = {
      "namespace {",
      "",
      "/// Number of species fields (structure species_fields).",
      message("constexpr int kSpeciesFieldCount = ", fields.size(), ";"),
      "/// Each species' fields (rows: the species in key order; columns: species_fields).",
      message("constexpr ", type, " kSpeciesFields[][kSpeciesFieldCount] = {"),
   };
   append(lines, rows_or(std::move(rows), message("    {", usual, "},")));
   append(lines, Lines
   {
      kEndOfTable,
      "/// Each species field's value for a record whose species is not in the data.",
      message("constexpr ", type, " kSpeciesFieldDefaults[kSpeciesFieldCount] = {", usual, "};"),
      "",
   });

   if (is_derived)
   {
      append(lines, Lines
      {
         "/// A species field of a record's species (its default when the data has no such species).",
         "/// @param rec    the record (its species_key role)",
         "/// @param field  species_fields index",
         "/// @return the value",
         "int32_t species_field(const monster::Record& rec, int field) {",
         "    const uint16_t sp = battle::find_species(AssetKey{monster::get(rec, monster::Role::SpeciesKey)});",
         message("    return static_cast<int32_t>(sp < ", species.size(), " ? kSpeciesFields[sp][field] : "
                 "kSpeciesFieldDefaults[field]);"),
         "}",
         "",
      });
   }

   append(lines, Lines{"} // namespace", ""});
   append(lines, kReader);
   append(lines, Lines
   {
      "    if (field < 0 || field >= kSpeciesFieldCount) { return 0; }",
      message("    return static_cast<int32_t>(species >= 0 && species < ", species.size(),
              " ? kSpeciesFields[species][field] : kSpeciesFieldDefaults[field]);"),
      "}",
      "",
   });
   return lines;
}

Lines write_formulas(const std::vector<GenerationEntry>& entries, const RecordLayout& layout,
                     const std::vector<SpeciesField>& fields)
{
   Lines lines = {"int32_t derive(int32_t index, int32_t element, const monster::Record& rec) {"};

   if (std::ranges::none_of(entries, [](const GenerationEntry& one) { return one.formula.has_value(); }))
   {
      append(lines, Lines{"    (void)index;", "    (void)element;", "    (void)rec;", "    return 0;", "}"});
      return lines;
   }

   std::map<std::string, std::string> names;

   for (const auto& [name, input] : inputs_of(layout))
   {
      std::string get = message("monster::get(rec, monster::RoleId{", input.id, "}, 0)");
      names[name] = input.is_half
         ? message("static_cast<int32_t>((", get, " >> ", input.shift, ") & ",
                   bare_hex(static_cast<uint32_t>(input.mask)), "u)")
         : message("static_cast<int32_t>(", get, ")");
   }

   for (size_t i = 0; i < fields.size(); i++)
   {
      names[kSpeciesPrefix + fields[i].name] = message("species_field(rec, ", i, ")");
   }

   lines.emplace_back("    switch (index) {");

   for (const GenerationEntry& one : entries)
   {
      if (!one.formula)
      {
         continue;
      }

      const Formula& formula = *one.formula;
      lines.push_back(message("    case ", one.derived, ": {   // ", one.role, " = ", formula.expr));

      if (!contains(formula.inputs, kElement))
      {
         lines.emplace_back("        (void)element;");
      }

      lines.push_back(message("        return rules::clamp32(",
                              formula_code::of(formula.tree, formula.constants, names), ", int32_t{", formula.range.low,
                              "}, int32_t{", formula.range.high, "});"));
      lines.emplace_back("    }");
   }

   append(lines,
          Lines{"    default:", "        (void)element;", "        (void)rec;", "        return 0;", "    }", "}"});
   return lines;
}

} // namespace generation_compiler

} // namespace jasper::battles
