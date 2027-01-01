/// @file
/// See encounter_compiler.h.
#include "compilers/encounter_compiler.h"

#include <algorithm>
#include <limits>
#include <set>
#include <tuple>

#include "compilers/battle_manifest.h"
#include "compilers/fraction.h"
#include "compilers/manifests.h"
#include "compilers/movement_rules.h"
#include "files.h"
#include "json/json_text.h"
#include "numbers.h"
#include "text.h"

namespace jasper::encounter_compiler
{

using manifests::refuse;

namespace
{

constexpr int64_t kWeightSumLimit = int64_t{1} << 32;
constexpr int kMaxRate = 65535;
constexpr size_t kMaxTables = 0xFFFE;
constexpr size_t kMaxTotalEntries = 0xFFFF;
constexpr int64_t kOne = 1 << kFixedShift;
constexpr int64_t kMaxFixed = 0x7FFF;
constexpr const char* kMaxFixedText = "128.00";

const manifests::Keys kMethodKeys = {"name", "trigger", "vehicles"};
const manifests::Keys kFileKeys = {"schema", "id", "tables"};
const manifests::Keys kMapTableKeys = {"slot", "method", "rate", "entries", "table"};
const manifests::Keys kSharedTableKeys = {"name", "rate", "entries"};
const manifests::Keys kEntryKeys = {"species", "levels", "weight", "requires", "excludes", "modifiers"};
const manifests::Keys kModifierKeys = {"when", "multiply"};

// -- entries ----------------------------------------------------------------------------------------------------------

uint32_t read_condition_bits(const json::Value& value, const std::vector<std::string>& conditions,
                             const std::string& where)
{
   uint32_t mask = 0;

   if (value.is_null())
   {
      return mask;
   }

   if (value.array() == nullptr)
   {
      refuse(where, ": expected a list of condition names");
   }

   for (const json::Value& name : *value.array())
   {
      int bit = manifests::place_in(conditions, name);

      if (bit < 0)
      {
         std::string offered = conditions.empty() ? " (the world lists no encounter_conditions)"
                                                  : message(" (the world's: ", join(conditions, ", "), ")");
         refuse(where, ": unknown condition ", json::repr(name), offered);
      }

      mask |= uint32_t{1} << bit;
   }

   return mask;
}

std::vector<Modifier> read_modifiers(const json::Object& fields, const std::vector<std::string>& conditions,
                                     const std::string& where)
{
   json::Value listed = fields.get("modifiers", json::Array());

   if (listed.array() == nullptr || listed.array()->size() > static_cast<size_t>(kMaxModifiers))
   {
      refuse(where, ": modifiers lists up to ", kMaxModifiers, " modifiers");
   }

   std::vector<Modifier> modifiers;

   for (const json::Value& value : *listed.array())
   {
      std::string at = message(where, " modifier ", modifiers.size());
      const json::Object& given = manifests::check_keys(value, kModifierKeys, at);
      int condition = manifests::place_in(conditions, given.get("when"));

      if (condition < 0)
      {
         refuse(at, ": unknown condition ", json::repr(given.get("when")));
      }

      modifiers.push_back({condition, read_multiplier(given.get("multiply"), at + " multiply")});
   }

   return modifiers;
}

Entry read_entry(const json::Value& value, const Species& species, const std::vector<std::string>& conditions,
                 const std::string& where)
{
   const json::Object& fields = manifests::check_keys(value, kEntryKeys, where);
   Entry entry{};
   entry.species = species.number_of(fields.get("species"), where);
   const json::Value& levels = fields.get("levels");
   bool is_pair = levels.array() != nullptr && levels.array()->size() == kPairSize;

   if (levels.integer() == nullptr && !is_pair)
   {
      refuse(where, ": levels is a level or [lowest, highest]");
   }

   entry.lowest = manifests::integer(is_pair ? (*levels.array())[0] : levels, 1, species.level_max(),
                                     where + " levels");
   entry.highest = manifests::integer(is_pair ? (*levels.array())[1] : levels, entry.lowest, species.level_max(),
                                      where + " levels");
   entry.weight = manifests::integer(fields.get("weight"), 1, kMaxWeight, where + " weight");
   entry.needs = read_condition_bits(fields.get("requires"), conditions, where + " requires");
   entry.excludes = read_condition_bits(fields.get("excludes"), conditions, where + " excludes");

   if ((entry.needs & entry.excludes) != 0)
   {
      refuse(where, ": a condition is both required and excluded");
   }

   entry.modifiers = read_modifiers(fields, conditions, where);
   return entry;
}

// -- the world --------------------------------------------------------------------------------------------------------

/// Compiles one world; what several maps share is kept.
class Compiler
{
public:
   Compiler(const json::Object& world, const std::filesystem::path& folder, const ManifestSources& sources)
      : world_(world), folder_(folder), sources_(sources)
   {
   }

   void read_world(const std::vector<std::string>& classes)
   {
      result_.methods = read_methods(world_.get("encounter_methods"), classes);
      result_.conditions = read_conditions(world_.get("encounter_conditions"));

      for (const Method& method : result_.methods)
      {
         method_names_.push_back(method.name);
      }

      if (world_.get("battle").is_null())
      {
         return;
      }

      if (world_.text("battle") == nullptr)
      {
         refuse("world battle: expected a file name");
      }

      // The battle data names the world's methods and map kinds by their order here.
      if (!world_.get("encounter_methods").is_null())
      {
         check_context("encounter_methods", method_names_);
      }
      else
      {
         species("world");
      }

      if (const json::Array* kinds = world_.array("map_kinds"))
      {
         check_context("map_kinds", kinds->texts());
      }
   }

   void read_shared()
   {
      const json::Value& file = world_.get("encounter_tables");

      if (file.is_null())
      {
         return;
      }

      if (file.text() == nullptr)
      {
         refuse("world encounter_tables: expected a file name");
      }

      std::string where = message("shared encounter tables ", *file.text());
      size_t i = 0;

      for (const json::Value& value : load_tables(folder_ / *file.text(), where))
      {
         std::string at = message(where, " table ", i++);
         const json::Object& given = manifests::check_keys(value, kSharedTableKeys, at);
         const std::string* name = given.text("name");

         if (name == nullptr || trimmed(*name).empty() || shared_.contains(*name))
         {
            refuse(at, ": needs a unique name");
         }

         shared_.emplace(*name, read_table(given, message(where, " table ", json::repr(*name))));
         result_.shared.push_back(*name);
      }
   }

   void read_map(const std::string& name, const std::filesystem::path& path)
   {
      std::vector<Use>& uses = result_.uses[name];
      std::string place = message("map ", json::repr(name));
      json::Value map = sources_.load(path, place);
      const json::Value given = map.object() != nullptr ? map.object()->get("encounters") : json::Value();

      if (given.is_null())
      {
         return;
      }

      if (given.text() == nullptr)
      {
         refuse(place, " encounters: expected a file name");
      }

      std::string where = message(place, " encounters ", *given.text());
      size_t i = 0;

      for (const json::Value& value : load_tables(path.parent_path() / *given.text(), where))
      {
         read_use(value, uses, message(where, " table ", i++));
      }

      std::ranges::sort(uses, [](const Use& a, const Use& b)
      {
         return std::tie(a.slot, a.method) < std::tie(b.slot, b.method);
      });
   }

   Encounters finish()
   {
      size_t entries = 0;

      for (const Table& table : result_.tables)
      {
         entries += table.entries.size();
      }

      if (result_.tables.size() > kMaxTables)
      {
         refuse("world: ", result_.tables.size(), " distinct encounter tables; at most ", kMaxTables);
      }

      if (entries > kMaxTotalEntries)
      {
         refuse("world: ", entries, " encounter entries; at most ", kMaxTotalEntries);
      }

      if (species_)
      {
         result_.species = species_->names();
      }

      return std::move(result_);
   }

private:
   /// The battle manifest's species, read when a table first needs them.
   const Species& species(const std::string& where)
   {
      if (!species_)
      {
         const std::string* battle = world_.text("battle");

         if (battle == nullptr)
         {
            refuse(where, ": encounters name species, so the world needs \"battle\" (its ", battle_manifest::kSchema,
                   " manifest)");
         }

         species_.emplace(folder_ / *battle, sources_);
      }

      return *species_;
   }

   void check_context(const char* key, const std::vector<std::string>& names)
   {
      std::vector<std::string> given = species("world").context().texts(key);

      if (!given.empty() && given != names)
      {
         refuse("world battle: the battle structure's battle_context.", key, " (", join(given, ", "),
                ") must be the world's ", key, " in its order (", names.empty() ? "none" : join(names, ", "), ")");
      }
   }

   json::Array load_tables(const std::filesystem::path& path, const std::string& where) const
   {
      json::Value file = sources_.load(path, where);
      const json::Object& fields = manifests::check_keys(file, kFileKeys, where);

      if (!fields.get("schema").is(kSchema))
      {
         refuse(where, ": schema must be '", kSchema, "'");
      }

      return manifests::list(fields, "tables", where + ": tables must be a list");
   }

   void read_use(const json::Value& value, std::vector<Use>& uses, const std::string& at)
   {
      const json::Object& fields = manifests::check_keys(value, kMapTableKeys, at);
      int slot = manifests::integer(fields.get("slot"), 0, kMaxSlots - 1, at + " slot");
      json::Value wanted = fields.get("method", method_names_[0]);
      int method = manifests::place_in(method_names_, wanted);

      if (method < 0)
      {
         refuse(at, ": unknown method ", json::repr(wanted), " (the world's: ", join(method_names_, ", "), ")");
      }

      auto other = std::ranges::find_if(uses, [&](const Use& u) { return u.slot == slot && u.method == method; });

      if (other != uses.end())
      {
         refuse(at, ": slot ", slot, " already has a ", json::repr(wanted), " table (table ",
                static_cast<int64_t>(other - uses.begin()), ")");
      }

      std::string place = message(at, " (slot ", slot, ", ", *wanted.text(), ")");
      uses.push_back({slot, method, add(read_map_table(fields, place))});
   }

   int add(Table table)
   {
      auto [found, is_new] = table_index_.emplace(table, static_cast<int>(result_.tables.size()));

      if (is_new)
      {
         result_.tables.push_back(std::move(table));
      }

      return found->second;
   }

   /// A map's table: its own entries, or a shared table's, whose odds it may replace.
   Table read_map_table(const json::Object& fields, const std::string& where)
   {
      const json::Value& name = fields.get("table");

      if (name.is_null())
      {
         return read_table(fields, where);
      }

      if (!fields.get("entries").is_null())
      {
         refuse(where, ": give entries or a shared table, not both");
      }

      auto found = name.text() != nullptr ? shared_.find(*name.text()) : shared_.end();

      if (found == shared_.end())
      {
         bool has_file = !world_.text_or("encounter_tables", "").empty();
         refuse(where, ": unknown shared table ", json::repr(name),
                has_file ? "" : " (the world names no encounter_tables file)");
      }

      const json::Value& rate = fields.get("rate");
      return rate.is_null() ? found->second : Table{read_rate(rate, where), found->second.entries};
   }

   Table read_table(const json::Object& fields, const std::string& where)
   {
      Rate rate = read_rate(fields.get("rate"), where);
      return {rate, read_entries(fields.get("entries"), species(where), result_.conditions, where)};
   }

   const json::Object& world_;
   std::filesystem::path folder_;
   const ManifestSources& sources_;
   std::optional<Species> species_;
   Encounters result_;
   std::vector<std::string> method_names_;
   std::map<std::string, Table> shared_;
   std::map<Table, int> table_index_;
};

} // namespace

int64_t Entry::most_weight() const
{
   int64_t most = weight;

   for (const Modifier& modifier : modifiers)
   {
      most = modifier.factor > kOne ? most * modifier.factor >> kFixedShift : most;
   }

   return most;
}

Encounters compile(const json::Object& world, const std::filesystem::path& world_path,
                   const std::vector<std::string>& classes, const std::vector<MapFile>& maps,
                   const ManifestSources& sources)
{
   Compiler compiler(world, full_path(world_path).parent_path(), sources);
   compiler.read_world(classes);
   compiler.read_shared();

   for (const auto& [name, path] : maps)
   {
      compiler.read_map(name, path);
   }

   return compiler.finish();
}

std::vector<Method> read_methods(const json::Value& value, const std::vector<std::string>& classes)
{
   json::Array given = {json::Object{{"name", kStep}, {"trigger", kStep}}};

   if (!value.is_null())
   {
      if (value.array() == nullptr || value.array()->empty() ||
          value.array()->size() > static_cast<size_t>(kMaxMethods))
      {
         refuse("world encounter_methods: 1-", kMaxMethods, " methods");
      }

      given = *value.array();
   }

   std::vector<Method> methods;
   std::vector<std::string> triggers(kTriggers.begin(), kTriggers.end());

   for (const json::Value& entry : given)
   {
      std::string at = message("world encounter_methods ", methods.size());
      const json::Object& fields = manifests::check_keys(entry, kMethodKeys, at);
      const std::string* name = fields.text("name");
      bool is_taken = name == nullptr || trimmed(*name).empty() ||
                      std::ranges::any_of(methods, [&](const Method& m) { return m.name == *name; });

      if (is_taken)
      {
         refuse(at, ": needs a unique name");
      }

      std::string place = message(at, " (", *name, ")");
      int trigger = manifests::place_in(triggers, fields.get("trigger", kStep));

      if (trigger < 0)
      {
         refuse(place, ": trigger must be one of ", join(triggers, ", "));
      }

      std::optional<int> vehicles = name_mask(fields.get("vehicles", json::Array::of(classes)), classes);

      if (!vehicles)
      {
         refuse(place, ": vehicles lists vehicle classes (", join(classes, ", "), ")");
      }

      bool is_step = triggers[static_cast<size_t>(trigger)] == kStep;

      if (!is_step && fields.contains("vehicles"))
      {
         refuse(place, ": vehicles apply to step methods only");
      }

      methods.push_back({*name, trigger, is_step ? *vehicles : 0});
   }

   return methods;
}

std::vector<std::string> read_conditions(const json::Value& value)
{
   if (value.is_null())
   {
      return {};
   }

   if (value.array() == nullptr || value.array()->size() > static_cast<size_t>(kMaxConditions))
   {
      refuse("world encounter_conditions: up to ", kMaxConditions, " names");
   }

   std::vector<std::string> names;

   for (const json::Value& name : *value.array())
   {
      if (name.text() == nullptr || trimmed(*name.text()).empty())
      {
         refuse("world encounter_conditions ", names.size(), ": needs a name");
      }

      names.push_back(*name.text());
   }

   if (distinct(names).size() != names.size())
   {
      refuse("world encounter_conditions: names must be unique");
   }

   return names;
}

std::vector<Entry> read_entries(const json::Value& value, const Species& species,
                                const std::vector<std::string>& conditions, const std::string& where)
{
   if (value.array() == nullptr || value.array()->size() > static_cast<size_t>(kMaxEntries))
   {
      refuse(where, ": entries lists up to ", kMaxEntries, " entries (an empty table rolls nothing)");
   }

   std::vector<Entry> entries;
   int64_t worst = 0;

   for (const json::Value& entry : *value.array())
   {
      entries.push_back(read_entry(entry, species, conditions, message(where, " entry ", entries.size())));
      worst += entries.back().most_weight();
   }

   if (worst >= kWeightSumLimit)
   {
      refuse(where, ": weights times multipliers can reach ", worst, "; at most ", kWeightSumLimit - 1, " (P-18)");
   }

   return entries;
}

Fraction read_fraction(const json::Value& value, const std::string& where)
{
   if (value.flag() != nullptr)
   {
      refuse(where, ": expected a number");
   }

   std::optional<Fraction> found;

   if (const int64_t* number = value.integer())
   {
      found = Fraction{*number, 1};
   }
   else if (const double* decimal = value.decimal())
   {
      found = Fraction::near(*decimal, kMaxRate);
   }
   else if (const std::string* text = value.text())
   {
      found = Fraction::read(*text);

      if (!found)
      {
         refuse(where, ": expected a number like 3, 0.5, \"1/2\" or \"50%\", got ", json::repr(value));
      }
   }

   if (!found)
   {
      refuse(where, ": expected a number, got ", json::repr(value));
   }

   if (found->n < 0)
   {
      refuse(where, ": must not be negative");
   }

   return *found;
}

Rate read_rate(const json::Value& value, const std::string& where)
{
   if (value.is_null())
   {
      refuse(where, ": needs a rate (the odds a trigger starts an encounter, e.g. \"1/10\")");
   }

   int64_t n = 0;
   int64_t m = 1;

   if (const json::Array* pair = value.array())
   {
      if (pair->size() != kPairSize)
      {
         refuse(where, ": rate [n, m] has two numbers");
      }

      n = manifests::integer((*pair)[0], 0, kMaxRate, where + " rate");
      m = manifests::integer((*pair)[1], 1, kMaxRate, where + " rate");
   }
   else
   {
      Fraction found = read_fraction(value, where + " rate").limited(kMaxRate);
      n = found.n;
      m = found.d;
   }

   if (n > m)
   {
      refuse(where, ": rate ", json::repr(value), " is above 1");
   }

   return {static_cast<int>(n), static_cast<int>(m)};
}

int64_t read_multiplier(const json::Value& value, const std::string& where)
{
   constexpr int64_t kLargest = std::numeric_limits<int64_t>::max() / (4 * kOne);
   Fraction found = read_fraction(value, where);
   bool is_small = found.n / found.d <= kMaxFixed / kOne && found.n <= kLargest;

   // Doubling, adding one and halving again rounds; numbers far too large are refused before they overflow.
   int64_t rounded = is_small ? (kHalves * kOne * found.n + found.d) / (kHalves * found.d) : kMaxFixed + 1;

   if (rounded > kMaxFixed)
   {
      refuse(where, ": multiplier ", json::repr(value), " is above ", kMaxFixedText);
   }

   return rounded;
}

} // namespace jasper::encounter_compiler
