/// @file
/// See encounter_words.h.
#include "world_edits/encounter_words.h"

#include <algorithm>
#include <charconv>
#include <format>
#include <limits>

#include "compilers/encounter_compiler.h"
#include "compilers/manifests.h"
#include "compilers/movement_rules.h"
#include "documents/document.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "world_edits/encounter_edits.h"
#include "worlds/map_cells.h"
#include "worlds/world.h"

namespace jasper::encounter_words
{

namespace
{

constexpr double kPercent = 100;

/// Both ends of some levels, or both parts of some odds.
constexpr size_t kPair = 2;

/// The species a slot's description lists.
constexpr size_t kSpeciesShown = 4;

/// The number a whole text is, or nothing.
template <typename Number>
std::optional<Number> read_number(std::string_view text)
{
   // Python's int() and float() take a plus sign, from_chars() does not.
   text.remove_prefix(text.starts_with('+') ? 1 : 0);
   Number number = {};
   auto [end, problem] = std::from_chars(text.data(), text.data() + text.size(), number);
   return problem == std::errc() && end == text.data() + text.size() ? std::optional(number) : std::nullopt;
}

/// The tables of a map, or none when its files can't be read.
std::vector<json::Object> tables_of(World& world, const std::string& map)
{
   std::vector<json::Object> found;

   try
   {
      for (const json::Object* table : encounter_edits::tables(encounter_edits::file(world, map)))
      {
         found.push_back(*table);
      }
   }
   catch (const StudioError&)
   {
      // The compiler's own check says what is wrong with the file.
   }

   return found;
}

std::optional<int64_t> slot_in(const json::Object& table)
{
   const int64_t* slot = table.get("slot").integer();
   return slot != nullptr ? std::optional(*slot) : std::nullopt;
}

/// The methods a step on an encounter cell rolls.
std::set<std::string> step_methods(const json::Object& world)
{
   std::set<std::string> found;

   for (const json::Object& method : encounter_edits::methods(world))
   {
      if (encounter_edits::trigger(method) == encounter_compiler::kStep)
      {
         found.insert(json::words(method.get("name")));
      }
   }

   return found;
}

/// Whether the shared file has a table.
bool is_shared(World& world, const std::string& name)
{
   try
   {
      return contains(encounter_edits::shared_names(world), name);
   }
   catch (const StudioError&)
   {
      return false;
   }
}

} // namespace

// -- fields -----------------------------------------------------------------------------------------------------------

std::string describe_rate(const json::Value& rate)
{
   if (rate.is_null())
   {
      return "-";
   }

   try
   {
      encounter_compiler::Rate odds = encounter_compiler::read_rate(rate, "rate");
      return message(odds.n, "/", odds.m, " (", std::format("{:.3g}", kPercent * odds.n / odds.m), "%)");
   }
   catch (const ManifestError&)
   {
      return json::repr(rate) + " (invalid)";
   }
}

std::string rate_text(const json::Value& rate)
{
   const json::Array* parts = rate.array();

   if (parts != nullptr && parts->size() == kPair)
   {
      return json::words((*parts)[0]) + "/" + json::words((*parts)[1]);
   }

   return rate.is_null() ? "" : json::words(rate);
}

std::string levels_text(const json::Value& levels)
{
   const json::Array* ends = levels.array();
   return ends != nullptr && ends->size() == kPair ? json::words((*ends)[0]) + "-" + json::words((*ends)[1])
                                                   : json::words(levels);
}

json::Value typed_levels(const std::string& text)
{
   std::string plain = text;
   std::erase(plain, ' ');
   auto [low, high] = split_once(plain, '-');
   std::optional<int64_t> lowest = read_number<int64_t>(low);
   std::optional<int64_t> highest = read_number<int64_t>(high);
   bool is_pair = plain.find('-') != std::string::npos;

   if (!lowest || (is_pair && !highest))
   {
      throw DocumentError("levels look like 5 or 3-5, got " + json::repr(text));
   }

   return is_pair ? json::Value(json::Array{*lowest, *highest}) : json::Value(*lowest);
}

json::Value typed_weight(const std::string& text)
{
   std::optional<int64_t> weight = read_number<int64_t>(text);

   if (!weight)
   {
      throw DocumentError("a weight is a whole number, got " + json::repr(text));
   }

   return *weight;
}

std::string modifiers_text(const json::Value& modifiers)
{
   std::vector<std::string> texts;

   for (const json::Object* modifier : modifiers.array() != nullptr ? modifiers.array()->objects()
                                                                    : std::vector<const json::Object*>())
   {
      texts.push_back(json::words(modifier->get("when")) + " x" + json::words(modifier->get("multiply")));
   }

   return join(texts, ", ");
}

json::Value typed_modifiers(const std::string& text)
{
   constexpr std::string_view kMark = " x";
   json::Array found;

   for (const std::string& piece : split(text, ','))
   {
      std::string part = trimmed(piece);
      std::string given = part;

      if (part.empty())
      {
         continue;
      }

      for (size_t star = given.find('*'); star != std::string::npos; star = given.find('*'))
      {
         given.replace(star, 1, kMark);
      }

      size_t mark = given.rfind(kMark);

      if (mark == std::string::npos)
      {
         throw DocumentError("modifiers look like 'rain x0, night x2', got " + json::repr(part));
      }

      // What is not a number ("1/2", "50%") is read by the compiler.
      std::string factor = trimmed(given.substr(mark + kMark.size()));
      std::optional<int64_t> whole = read_number<int64_t>(factor);
      std::optional<double> decimal = read_number<double>(factor);
      json::Value value = whole ? json::Value(*whole) : decimal ? json::Value(*decimal) : json::Value(factor);
      found.add(json::Object{{"when", trimmed(given.substr(0, mark))}, {"multiply", std::move(value)}});
   }

   return found;
}

// -- what tables give -------------------------------------------------------------------------------------------------

namespace
{

/// An entry's weight while some conditions hold, as the engine computes it: 0 when they keep it out.
int64_t weight_of(const json::Object& entry, const std::set<std::string>& active)
{
   auto holds = [&](const std::string& name) { return active.contains(name); };

   if (!std::ranges::all_of(entry.texts("requires"), holds) || std::ranges::any_of(entry.texts("excludes"), holds))
   {
      return 0;
   }

   int64_t weight = entry.integer("weight", 0);

   for (const json::Object* modifier : entry.objects("modifiers"))
   {
      if (!holds(modifier->text_or("when", "")))
      {
         continue;
      }

      try
      {
         int64_t factor = encounter_compiler::read_multiplier(modifier->get("multiply"), "multiply");
         weight = weight * factor >> encounter_compiler::kFixedShift;
      }
      catch (const ManifestError&)
      {
         return 0;
      }
   }

   return weight;
}

} // namespace

std::vector<double> shares(const std::vector<json::Object>& entries, const std::set<std::string>& active)
{
   std::vector<double> shares;
   double total = 0;

   for (const json::Object& entry : entries)
   {
      shares.push_back(static_cast<double>(weight_of(entry, active)));
      total += shares.back();
   }

   for (double& share : shares)
   {
      share = total == 0 ? 0 : share / total;
   }

   return shares;
}

std::optional<int> slot_of(std::optional<int64_t> attributes)
{
   bool is_encounter = attributes && attribute_cell::get(*attributes, AttributeField::Encounter) != 0;
   return is_encounter ? std::optional(static_cast<int>(attribute_cell::get(*attributes, AttributeField::Slot)))
                       : std::nullopt;
}

std::map<int, std::vector<Cell>> cells(const json::Object& map)
{
   std::map<int, std::vector<Cell>> found;

   for (const json::Object* chunk : map_cells::chunks(map))
   {
      Cell at = map_cells::position(*chunk);

      for (int y = 0; y < kChunk; y++)
      {
         for (int x = 0; x < kChunk; x++)
         {
            Cell cell = {at.x * kChunk + x, at.y * kChunk + y};

            if (std::optional<int> slot = slot_of(map_cells::attribute_in(chunk, cell)))
            {
               found[*slot].push_back(cell);
            }
         }
      }
   }

   return found;
}

std::set<int> rolling_slots(World& world, const std::string& map)
{
   std::set<std::string> steps = step_methods(world.file().data());
   std::set<int> found;

   for (const json::Object& table : tables_of(world, map))
   {
      if (std::optional<int64_t> slot = slot_in(table); slot && steps.contains(json::words(table.get("method"))))
      {
         found.insert(static_cast<int>(*slot));
      }
   }

   return found;
}

std::string describe_slot(World& world, const std::string& map, int slot)
{
   std::vector<std::string> texts;

   for (const json::Object& table : tables_of(world, map))
   {
      if (slot_in(table) != slot)
      {
         continue;
      }

      encounter_edits::Rolled rolled = encounter_edits::resolved(world, table);
      std::vector<std::string> species;

      for (const json::Object& entry : rolled.entries)
      {
         species.push_back(json::words(entry.get("species")));
      }

      species = distinct(species);
      bool has_more = species.size() > kSpeciesShown;
      species.resize(std::min(species.size(), kSpeciesShown));

      std::string label = encounter_edits::label(table);
      std::string shared = table.contains(encounter_edits::kTable)
                              ? "shared " + json::words(table.get(encounter_edits::kTable)) : "";
      std::string title = label.empty() ? shared : label;
      std::string odds = split_once(describe_rate(rolled.rate), ' ').first;

      texts.push_back(message(json::words(table.get("method")), title.empty() ? "" : " " + json::repr(title), " ",
                              odds, ": ", species.empty() ? "no entries" : join(species, ", "),
                              has_more ? ", ..." : ""));
   }

   return message("slot ", slot, ": ", texts.empty() ? "no encounter table" : join(texts, "; "));
}

// -- problems ---------------------------------------------------------------------------------------------------------

std::optional<std::string> error(World& world, const std::optional<std::string>& map)
{
   using encounter_edits::kEncounters;

   try
   {
      ManifestSources sources;
      std::vector<encounter_compiler::MapFile> maps;

      for (const encounter_edits::Owned& owned : encounter_edits::files(world))
      {
         sources.documents.emplace(owned.file->path(), owned.file->data());
      }

      for (const std::string& name : world.map_names())
      {
         const Document& document = world.map(name);
         json::Object data = document.data();

         try
         {
            data = world.resolved_map(name);
         }
         catch (const StudioError&)
         {
            // Broken levels are told on their own tab; the map's own file is checked then.
         }

         // Of a map, the compiler reads the name of its file only; the levels of the worlds tree may give it.
         sources.documents.emplace(document.path(), json::Object{{kEncounters, data.get(kEncounters)}});

         if (!map || name == *map)
         {
            maps.emplace_back(name, document.path());
         }
      }

      json::Value manifest = manifests::strip(world.file().data());
      encounter_compiler::compile(*manifest.object(), world.file().path(), VehicleClass::names(*manifest.object()),
                                  maps, sources);
      return std::nullopt;
   }
   catch (const StudioError& e)
   {
      return e.what();
   }
}

std::vector<std::string> problems(World& world, const std::string& map)
{
   if (world.map_problem(map))
   {
      return {};
   }

   std::set<std::string> steps = step_methods(world.file().data());
   std::map<int, std::vector<Cell>> painted = cells(world.map(map).data());
   std::set<int> rolling = rolling_slots(world, map);
   std::vector<std::string> found;

   for (const auto& [slot, here] : painted)
   {
      if (!rolling.contains(slot))
      {
         found.push_back(message("warning: map ", map, ": ", here.size(), " encounter cell(s) in slot ", slot,
                                 ", which has no step table (nothing rolls there) (", here.front().x, ", ",
                                 here.front().y, ")"));
      }
   }

   // Tables without a slot go last; the ones of a slot stay in their order.
   std::vector<json::Object> tables = tables_of(world, map);
   std::ranges::stable_sort(tables, {}, [](const json::Object& table)
   {
      return slot_in(table).value_or(std::numeric_limits<int64_t>::max());
   });

   for (const json::Object& table : tables)
   {
      std::string method = json::words(table.get("method"));
      std::string slot = json::words(table.get("slot"));
      std::string where = message("the ", method, " table of slot ", slot);
      std::vector<json::Object> entries = encounter_edits::resolved(world, table).entries;
      const std::string* shared = table.text(encounter_edits::kTable);
      std::optional<int64_t> number = slot_in(table);

      if (steps.contains(method) && !(number && painted.contains(static_cast<int>(*number))))
      {
         found.push_back(message("info: map ", map, ": ", where, " has no encounter cells"));
      }

      if (shared != nullptr && !is_shared(world, *shared))
      {
         found.push_back(message("error: map ", map, ": slot ", slot, " uses shared table ", json::repr(*shared),
                                 ", which does not exist"));
      }
      else if (entries.empty())
      {
         found.push_back(message("warning: map ", map, ": ", where, " has no entries (it never starts an encounter)"));
      }
      else if (std::ranges::all_of(entries, [](const json::Object& entry)
                                   { return entry.get("requires").is_truthy(); }))
      {
         found.push_back(message("info: map ", map, ": every entry of ", where,
                                 " needs a condition (no encounter without one)"));
      }
   }

   return found;
}

std::vector<std::string> shared_problems(World& world)
{
   std::set<std::string> used;
   std::vector<std::string> found;

   for (const std::string& map : world.map_names())
   {
      for (const json::Object& table : tables_of(world, map))
      {
         used.insert(table.text_or(encounter_edits::kTable, ""));
      }
   }

   for (const std::string& name : encounter_edits::shared_names(world))
   {
      if (!used.contains(name))
      {
         found.push_back("info: shared table " + json::repr(name) + " is used by no map");
      }
   }

   return found;
}

} // namespace jasper::encounter_words
