/// @file
/// See scenario_edits.h.
#include "battles/bench/scenario_edits.h"

#include <algorithm>

#include "battles/bench/scenario_cells.h"
#include "battles/bench/scenario_files.h"
#include "battles/bench/scenario_words.h"
#include "battles/entry_tools.h"
#include "battles/structure/level_rules.h"
#include "collections.h"
#include "documents/document.h"
#include "files.h"

namespace jasper::battle_edits::scenario_edits
{

namespace
{

using namespace scenario_words;

constexpr const char* kExpectedSuffix = ".expected.txt";
constexpr const char* kSpecies = "species";
constexpr const char* kLevel = "level";
constexpr const char* kSide = "side";
constexpr const char* kController = "controller";
constexpr int kFoeSide = 1;

/// A new member: the first species, at the level of those beside it.
json::Object new_member(const BattleProject& project, const json::Object& scenario = {}, std::optional<int> party = {})
{
   std::vector<std::string> species = project.names(kSpecies);

   if (species.empty())
   {
      deny("the battle data has no species to put in a scenario");
   }

   return {{kSpecies, species.front()}, {kLevel, new_level(project, scenario, party)}};
}

/// The members of a party of the data, with what a scenario can say about them.
json::Array data_members(const BattleProject& project, const std::string* name)
{
   json::Array made;
   const json::Object* party = name != nullptr ? named(project.data_of(kParties), kParties, *name) : nullptr;

   if (party == nullptr)
   {
      return made;
   }

   std::vector<std::string> keys = mapped(scenario_cells::members(), &ScenarioColumn::key);

   for (const json::Object* one : party->objects(kMembers))
   {
      json::Object member;

      for (const auto& [key, value] : *one)
      {
         if (contains(keys, key))
         {
            member.set(key, value);
         }
      }

      made.add(std::move(member));
   }

   return made;
}

} // namespace

std::shared_ptr<Document> create(const BattleProject& project, const std::string& name)
{
   std::string stem = trimmed(name);

   if (stem.empty() || stem.find('/') != std::string::npos || stem.starts_with('.'))
   {
      deny(json::repr(name), ": a scenario name is a plain file name (no folders)");
   }

   if (stem.ends_with(scenario_files::kSuffix))
   {
      stem.resize(stem.size() - std::string_view(scenario_files::kSuffix).size());
   }

   std::filesystem::path path = scenario_files::folder(project) / (stem + scenario_files::kSuffix);

   if (is_there(path))
   {
      deny(scenario_files::relative(project, path), " already exists");
   }

   Document(start(project, stem), path, scenario_files::kSchema).save();
   return scenario_files::open(project, path);
}

json::Object start(const BattleProject& project, const std::string& name)
{
   std::vector<std::string> known = project.names(kParties);
   json::Array parties;

   for (int side = 0; side <= kFoeSide; side++)
   {
      bool is_foe = side == kFoeSide;
      json::Object party = {{kSide, side}, {kController, is_foe ? kDefaultController : kPlayerController}};

      if (side < count_of(known))
      {
         party.set(kPartyData, at(known, side));
      }
      else
      {
         if (is_foe)
         {
            party.set("flags", json::Array{kUnowned});
         }

         party.set(kMembers, json::Array{new_member(project)});
      }

      parties.add(std::move(party));
   }

   return {{"schema", scenario_files::kSchema}, {"name", name}, {kSeed, kDefaultSeed},
           {kParties, std::move(parties)}};
}

void add_party(const BattleProject& project, json::Object& scenario)
{
   json::Object party = {{kSide, kFoeSide}, {kController, kDefaultController},
                         {kMembers, json::Array{new_member(project, scenario)}}};
   scenario.array_or_new(kParties).add(std::move(party));
}

void add_member(const BattleProject& project, json::Object& scenario, int party)
{
   const json::Object* found = party_at(scenario, party);

   if (found == nullptr || found->contains(kPartyData))
   {
      deny("Pick a party with its own members (not a party of the data) first.");
   }

   json::Object made = new_member(project, scenario, party);
   edit_object_at(*scenario.edit_array(kParties), party)->array_or_new(kMembers).add(std::move(made));
}

void set_party(const BattleProject& project, json::Object& scenario, int index, json::Object party)
{
   const json::Object* old = party_at(scenario, index);

   if (party.contains(kPartyData))
   {
      party.remove(kMembers);
   }
   else if (!party.contains(kMembers))
   {
      party.set(kMembers, data_members(project, old != nullptr ? old->text(kPartyData) : nullptr));
   }

   scenario.edit_array(kParties)->edit(static_cast<size_t>(index)) = std::move(party);
}

std::vector<json::Object> members(const BattleProject& project, const json::Object* party)
{
   if (party != nullptr && party->text(kPartyData) != nullptr)
   {
      party = named(project.data_of(kParties), kParties, *party->text(kPartyData));
   }

   std::vector<json::Object> found;

   if (party != nullptr)
   {
      for (const json::Object* one : party->objects(kMembers))
      {
         found.push_back(*one);
      }
   }

   return found;
}

const json::Object* party_at(const json::Object& scenario, int index)
{
   const json::Array* parties = scenario.array(kParties);
   bool is_there = parties != nullptr && index >= 0 && index < count_of(*parties);
   return is_there ? (*parties)[static_cast<size_t>(index)].object() : nullptr;
}

int64_t new_level(const BattleProject& project, const json::Object& scenario, std::optional<int> party)
{
   const json::Object* own = party ? party_at(scenario, *party) : nullptr;
   std::vector<const json::Object*> candidates =
      own != nullptr ? own->objects(kMembers) : std::vector<const json::Object*>();
   std::ranges::reverse(candidates);

   std::vector<const json::Object*> parties = project.data_of(kParties).objects(kParties);

   if (!parties.empty())
   {
      append(candidates, parties.front()->objects(kMembers));
   }

   int64_t most = level_rules::most(project);

   for (const json::Object* one : candidates)
   {
      if (const int64_t* level = one->get(kLevel).integer())
      {
         return std::clamp<int64_t>(*level, 1, most);
      }
   }

   return most;
}

std::optional<std::filesystem::path> expected_path(const Document& scenario)
{
   const std::string* relative = scenario.data().text(kExpect);
   return relative != nullptr ? std::optional(scenario.path().parent_path() / *relative) : std::nullopt;
}

std::filesystem::path save_expected(Document& scenario, const std::string& transcript)
{
   std::string relative = scenario.data().text_or(kExpect, scenario.path().stem().string() + kExpectedSuffix);
   std::filesystem::path path = scenario.path().parent_path() / relative;
   write_text_file(path, transcript);

   if (!scenario.data().get(kExpect).is(relative))
   {
      scenario.edit("Save as expected", [&] { scenario.edit_data().set(kExpect, relative); });
   }

   if (scenario.dirty())
   {
      scenario.save();
   }

   return path;
}

std::optional<std::string> difference(const std::string& expected, const std::string& transcript,
                                      const std::string& name)
{
   if (expected == transcript)
   {
      return std::nullopt;
   }

   std::vector<std::string> wanted = lines_of(expected);
   std::vector<std::string> got = lines_of(transcript);
   auto line = [](const std::vector<std::string>& lines, size_t i) { return i < lines.size() ? lines[i] : "<end>"; };

   for (size_t i = 0; i < std::max(wanted.size(), got.size()); i++)
   {
      if (line(wanted, i) != line(got, i))
      {
         return message(name, ":", i + 1, "\n  expected: ", line(wanted, i), "\n  bench:    ", line(got, i));
      }
   }

   return name + ": differs only in line endings";
}

} // namespace jasper::battle_edits::scenario_edits
