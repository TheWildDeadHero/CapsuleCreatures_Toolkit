/// @file
/// See record_preview.h.
#include "battles/previews/record_preview.h"

#include <set>

#include "battles/entry_tools.h"
#include "battles/previews/growth_values.h"
#include "collections.h"
#include "compilers/battles/battle_compiler.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/generation_compiler.h"
#include "compilers/battles/nursery_compiler.h"

namespace jasper::battle_edits::record_previews
{

namespace
{

using battles::BattleInfo;
using battles::GenerationEntry;
using battles::TransferTable;

constexpr const char* kSpeciesKey = "species_key";
constexpr const char* kStored = "stored";
constexpr const char* kUnstored = "unstored";
constexpr const char* kNotHeld = "not held";

/// The places of the computed roles among the rules of generation.
std::vector<int> derived_entries(const BattleInfo& battle)
{
   std::vector<int> found;

   for (int i = 0; i < count_of(battle.generation); i++)
   {
      if (at(battle.generation, i).kind == battles::generation_compiler::kDerived)
      {
         found.push_back(i);
      }
   }

   return found;
}

json::Object record_of(const BattleInfo& battle, const std::optional<std::string>& species,
                       const json::Object& values)
{
   json::Object record = values;

   if (species)
   {
      int found = place_of_first(battle.species, [&](const battles::SpeciesInfo& one) { return one.name == *species; });

      if (found < 0)
      {
         deny("no species ", battles::quote(*species));
      }

      record.set(kSpeciesKey, int64_t{at(battle.species, found).key});
   }

   return record;
}

std::shared_ptr<const BattleInfo> compiled(const BattleProject& project, const std::filesystem::path& path)
{
   try
   {
      return battles::battle_compiler::compile(path, {.page = project.page_of(path)});
   }
   catch (const StudioError& error)
   {
      deny("the sending battle data ", path.filename().string(), ": ", error.what());
   }
}

bool hatches(const BattleInfo& battle)
{
   int flags = battle.combine.eggs ? battle.combine.eggs->flags : battle.combine.transfer_flags;
   return (flags & battles::NurseryCompiler::kTransferHatch) != 0;
}

} // namespace

std::vector<std::string> input_roles(const BattleProject& project)
{
   std::shared_ptr<const BattleInfo> battle = project.compile().battle;

   if (battle == nullptr)
   {
      return {};
   }

   std::set<std::string> used;

   for (int i : derived_entries(*battle))
   {
      used.merge(at(battle->generation, i).formula->tree.used_inputs());
   }

   std::vector<std::string> roles;

   for (const auto& [name, input] : battles::generation_compiler::inputs_of(battle->layout))
   {
      if (used.contains(name) && input.role != kSpeciesKey && !contains(roles, input.role))
      {
         roles.push_back(input.role);
      }
   }

   return roles;
}

std::vector<DerivedRow> derived(const BattleProject& project, const std::optional<std::string>& species,
                                const json::Object& values)
{
   std::shared_ptr<const BattleInfo> battle = project.compiled();
   json::Object record = record_of(*battle, species, values);

   try
   {
      json::Object read = growth_values::derived(*battle, record);
      json::Object written = growth_values::derived_again(*battle, record, {});

      return mapped(derived_entries(*battle), [&](int i)
      {
         const std::string& role = at(battle->generation, i).role;
         std::string state = battle->layout.find(role)            ? kStored
                             : battle->layout.find_unstored(role) ? kUnstored
                                                                  : kNotHeld;
         return DerivedRow{i, role, state, read.get(role), state == kStored ? written.get(role) : json::Value()};
      });
   }
   catch (const ManifestError& error)
   {
      deny(error.what());
   }
}

SentRecord transfer(const BattleProject& project, const std::optional<std::string>& species,
                    const json::Object& values, const std::optional<std::filesystem::path>& sender)
{
   std::shared_ptr<const BattleInfo> receiver = project.compiled();
   std::shared_ptr<const BattleInfo> from = sender ? compiled(project, *sender) : receiver;

   try
   {
      TransferTable sending = table_of(*from);
      json::Object sent;

      for (const auto& [role, value] : record_of(*from, species, values))
      {
         if (sending.layout.find(role))
         {
            sent.set(role, value);
         }
      }

      record_codec::Bytes data = record_exchange::send(sending, sent);
      ImportedRecord made = record_exchange::receive(table_of(*receiver), data);

      if (made.is_egg && !hatches(*receiver))
      {
         deny("EggRefused");
      }

      json::Object record = growth_values::derived_again(*receiver, made.record, made.received);
      std::vector<std::string> rederived;

      for (int i : derived_entries(*receiver))
      {
         const std::string& role = at(receiver->generation, i).role;

         if (!made.received.contains(role) && record.contains(role))
         {
            rederived.push_back(role);
         }
      }

      return {std::move(made), std::move(record), std::move(rederived), count_of(data)};
   }
   catch (const ManifestError& error)
   {
      deny(error.what());
   }
}

std::string text_of(const json::Value& value)
{
   std::vector<std::string> parts;

   if (const json::Object* stats = value.object())
   {
      for (const auto& [stat, one] : *stats)
      {
         parts.push_back(message(stat, " ", json::words(one)));
      }

      return join(parts, " ");
   }

   if (const json::Array* list = value.array())
   {
      return join(mapped(*list, json::words), " ");
   }

   return value.is_null() ? std::string() : json::words(value);
}

TransferTable table_of(const BattleInfo& battle)
{
   return TransferTable::compile(battle.layout, mapped(battle.stats, [](const battles::StatInfo& stat)
   {
      return std::pair(stat.name, stat.transfer);
   }), "preview");
}

} // namespace jasper::battle_edits::record_previews
