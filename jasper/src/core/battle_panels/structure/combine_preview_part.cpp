/// @file
/// What a combination method would give.
#include <algorithm>
#include <filesystem>
#include <utility>

#include "battle_panels/fields.h"
#include "battle_panels/structure/combine_parts.h"
#include "battles/battle_kinds.h"
#include "battles/entry_tools.h"
#include "battles/previews/combine_texts.h"
#include "battles/structure/combine_words.h"
#include "battles/test_saves/save_boxes.h"
#include "battles/test_saves/saved_creature.h"
#include "battles/test_saves/test_save_files.h"
#include "collections.h"
#include "compilers/battles/combine_compiler.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kTyped = "(type species and levels)";
constexpr int64_t kMostLevel = 100;
constexpr int64_t kMostHeld = 999;
constexpr int64_t kUsualHeld = 99;

std::vector<std::string> item_choices(const BattleProject& battle, const json::Object& slot)
{
   std::vector<std::string> given = combine_words::items(slot);
   bool is_any = given.size() == 1 && given.front() == battles::CombineCompiler::kAny;
   return is_any ? names(battle.battle().data(), battle_kinds::kItems) : given;
}

} // namespace

CombinePreviewPart::CombinePreviewPart(BattlePanel& panel) : panel_(panel)
{
}

Node CombinePreviewPart::node(const BattleProject& battle, const std::string& method, const json::Object& given)
{
   std::vector<const json::Object*> slots = combine_words::slots(given);
   int count = static_cast<int>(combination::count_of(given).second);
   std::optional<Boxed> boxed = boxed_of(battle);
   std::vector<std::string> creatures = boxed ? mapped(*boxed, [](const auto& one) { return one.first; })
                                              : names(battle.battle().data(), battle_kinds::kSpecies);
   int place = 0;   // The boxed creatures fill the inputs in their order.
   std::vector<json::Object> records;
   std::vector<Node> inputs;

   for (int i = 0; i < count; i++)
   {
      bool is_item = i < count_of(slots) && combine_words::is_item_slot(*at(slots, i));
      std::vector<std::string> choices = is_item ? item_choices(battle, *at(slots, i)) : creatures;
      std::optional<std::string> name;

      if (names_.contains(i) && names_.at(i) && contains(choices, *names_.at(i)))
      {
         name = names_.at(i);
      }
      else if (!is_item && boxed && place < count_of(choices))
      {
         name = at(choices, place);
      }

      place += is_item ? 0 : 1;
      inputs.push_back(input(i, choices, name, is_item, is_item || !boxed));

      if (!name)
      {
         continue;
      }

      if (is_item)
      {
         records.push_back({{"item", *name}, {"held", number_of(i, true)}});
      }
      else if (boxed)
      {
         records.push_back(at(*boxed, index_of(choices, *name)).second);
      }
      else
      {
         records.push_back({{saved_creature::kSpecies, *name}, {saved_creature::kLevel, number_of(i, false)}});
      }
   }

   return fields::group("Preview (the engine's mirror, no random parts)", {
      save_choice(battle),
      nodes::column(inputs),
      nodes::text("Game state", state_, panel_.keeps(state_))
         .with({.tip = "Context values, flags and variables (NAME=VALUE, flag.NAME=1, var.NAME=5)"}),
      nodes::label(text_of(battle, method, records)).with({.key = "combined"}),
   });
}

Node CombinePreviewPart::save_choice(const BattleProject& battle)
{
   std::vector<std::string> saves = {kTyped};

   for (const std::filesystem::path& path : test_save_files::all(battle))
   {
      saves.push_back(path.stem().string());
   }

   return nodes::row({fields::choice("Creatures", saves, save_.value_or(kTyped), [this](const std::string& name)
   {
      save_ = name == kTyped ? std::nullopt : std::optional(name);
      names_.clear();
      panel_.refresh();
   }).with({.tip = "Typed inputs, or a test save's boxed creatures"})});
}

std::optional<CombinePreviewPart::Boxed> CombinePreviewPart::boxed_of(const BattleProject& battle)
{
   std::vector<std::filesystem::path> all = test_save_files::all(battle);
   int place = place_of_first(all, [&](const std::filesystem::path& path) { return path.stem().string() == save_; });

   if (place < 0)
   {
      save_ = std::nullopt;
      return std::nullopt;
   }

   Boxed made;

   try
   {
      std::shared_ptr<Document> save = test_save_files::open(at(all, place));

      for (const json::Object* one : save_boxes::of(*save))
      {
         made.emplace_back(message("slot ", fields::shown(one->get(saved_creature::kSlot)), ": ",
                                   fields::shown(one->get(saved_creature::kSpecies)), " Lv ",
                                   fields::shown(one->get(saved_creature::kLevel, int64_t{1}))), *one);
      }
   }
   catch (const StudioError&)
   {
      made.clear();
   }

   return made;
}

int64_t CombinePreviewPart::number_of(int input, bool is_item) const
{
   auto found = numbers_.find(input);

   if (found == numbers_.end())
   {
      return is_item ? kUsualHeld : 1;
   }

   return is_item ? found->second : std::clamp<int64_t>(found->second, 1, kMostLevel);
}

Node CombinePreviewPart::input(int index, const std::vector<std::string>& choices,
                               const std::optional<std::string>& name, bool is_item, bool has_number)
{
   std::optional<Node> number;

   if (has_number)
   {
      std::string key = message(is_item ? "held " : "level ", index + 1);
      number = nodes::number(is_item ? "Held" : "Level", number_of(index, is_item), is_item ? 0 : 1,
                             is_item ? kMostHeld : kMostLevel, [this, index](int64_t value)
      {
         numbers_[index] = value;
         panel_.refresh();
      }).with({.key = key, .tip = is_item ? "How many the bag holds" : "Level"});
   }

   return fields::row({
      fields::optional_choice(message("Input ", index + 1), choices, name,
                              [this, index](const std::optional<std::string>& chosen)
      {
         names_[index] = chosen;
         panel_.refresh();
      }),
      number,
   });
}

std::string CombinePreviewPart::text_of(const BattleProject& battle, const std::string& method,
                                        const std::vector<json::Object>& records) const
{
   if (records.empty())
   {
      return "(choose the inputs)";
   }

   try
   {
      return combine_texts::text_of(combine_texts::preview(battle, method, records, combine_texts::read_state(state_)),
                                    records);
   }
   catch (const StudioError& error)
   {
      return message("(no preview: ", error.what(), ")");
   }
}

} // namespace jasper::battle_edits::views
