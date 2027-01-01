/// @file
/// See test_save_parts.h.
#include "battle_panels/content/test_save_parts.h"

#include <algorithm>
#include <cstdint>
#include <limits>

#include "battle_panels/fields.h"
#include "battles/battle_kinds.h"
#include "battles/content/inventory.h"
#include "battles/structure/nurseries.h"
#include "battles/structure/storage.h"
#include "battles/test_saves/save_bag.h"
#include "battles/test_saves/save_boxes.h"
#include "battles/test_saves/save_nursery.h"
#include "collections.h"
#include "saves/game_block.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr int64_t kMostNumber = std::numeric_limits<int32_t>::max();
constexpr int64_t kHighestLevel = UINT8_MAX;
constexpr float kHexLines = 6;

std::string or_first(const std::string& before, const std::vector<std::string>& names)
{
   return contains(names, before) ? before : names.empty() ? "" : names.front();
}

std::vector<json::Object> copies(const std::vector<const json::Object*>& objects)
{
   return mapped(objects, [](const json::Object* one) { return *one; });
}

} // namespace

// -- the bag ----------------------------------------------------------------------------------------------------------

BagPart::BagPart(BattlePanel& panel, ChangeSave change)
   : panel_(panel), change_(std::move(change)), slots_(panel, "bag")
{
}

Node BagPart::node(const BattleProject& battle, const Document& save)
{
   std::vector<PocketRow> pockets = pockets::rows(battle);

   if (pockets.empty())
   {
      return fields::group("Bag", {nodes::label("The structure states no pockets.")});
   }

   std::vector<std::string> names = mapped(pockets, &PocketRow::name);
   pocket_ = or_first(pocket_, names);
   const PocketRow& row = at(pockets, index_of(names, pocket_));
   std::vector<json::Object> held;

   for (const auto& [pocket, slots] : save_bag::of(save))
   {
      held = pocket == pocket_ ? copies(slots) : held;
   }

   std::vector<std::string> items = kept(battle.names(battle_kinds::kItems), [&](const std::string& name)
   {
      return inventory::fields_of(battle, name).pocket == pocket_;
   });
   item_ = or_first(item_, items);
   count_ = std::clamp<int64_t>(count_, 1, std::max<int64_t>(row.quantity_max, 1));

   std::vector<std::string> held_items = mapped(held, [](const json::Object& one)
   {
      return fields::shown(one.get(save_bag::kItem));
   });
   RowActions actions;
   actions.more = [&](std::optional<int> picked) { return buttons(row, items, held_items, picked); };
   return fields::group("Bag", {
      fields::row({
         fields::choice("Pocket", names, pocket_, panel_.keeps(pocket_)),
         nodes::label(message(held.size(), "/", row.capacity, " slots, up to ", row.quantity_max, " each")),
      }),
      slots_.node({{.title = "Item"}, {.title = "Count"}}, mapped(held, [](const json::Object& one)
      {
         return Cells{{fields::shown(one.get(save_bag::kItem))}, {fields::shown(one.get(save_bag::kCount))}};
      }), actions),
   });
}

std::vector<Node> BagPart::buttons(const PocketRow& row, const std::vector<std::string>& items,
                                   const std::vector<std::string>& held, std::optional<int> picked)
{
   return {
      fields::choice("Item", items, item_, panel_.keeps(item_)),
      nodes::number("Count", count_, 1, std::max<int64_t>(row.quantity_max, 1), panel_.keeps(count_)),
      nodes::button("Put", [this]
      {
         change_("Put items", [this](Document& save) { save_bag::put(save, panel_.project(), item_, count_); });
      }).with({.enabled = !items.empty()}),
      nodes::button("Take", [this, item = picked ? at(held, *picked) : ""]
      {
         change_("Take items", [this, item](Document& save) { save_bag::take(save, item, count_); });
      }).with({.enabled = picked.has_value()}),
   };
}

// -- the boxes --------------------------------------------------------------------------------------------------------

BoxedPart::BoxedPart(BattlePanel& panel, ChangeSave change)
   : panel_(panel), change_(std::move(change)), rows_(panel, "boxes")
{
}

Node BoxedPart::node(const BattleProject& battle, const Document& save)
{
   std::vector<std::string> names = storage::names(battle);
   std::vector<std::string> all = battle.names(battle_kinds::kSpecies);
   std::vector<json::Object> boxed = copies(save_boxes::of(save));
   int64_t size = storage::sizes(battle).second;
   species_ = or_first(species_, all);
   level_ = std::clamp<int64_t>(level_, 1, saved_creature::most_level(battle));

   if (names.empty() && boxed.empty())
   {
      return fields::group("Boxes", {nodes::label("The structure states no storage boxes.")});
   }

   int64_t now = save_boxes::current(save);
   RowActions actions;
   actions.more = [&](std::optional<int> picked) { return buttons(battle, boxed, all, picked); };
   return fields::group("Boxes", {
      nodes::choice_at("Current box", names, now < static_cast<int64_t>(names.size()) ? static_cast<int>(now) : -1,
                       [this](int index)
      {
         change_("Current box", [this, index](Document& one)
         {
            save_boxes::set_current(one, panel_.project(), index);
         });
      }),
      rows_.node({{.title = "Slot"}, {.title = "Box"}, {.title = "Species"}, {.title = "Level"},
                  {.title = "Egg (steps left)"}}, mapped(boxed, [&](const json::Object& one)
      {
         int64_t slot = saved_creature::slot_of(one);
         int64_t box = slot >= 0 && size > 0 ? slot / size : 0;
         bool is_named = box < static_cast<int64_t>(names.size());
         return Cells{{fields::shown(one.get(saved_creature::kSlot))},
                      {is_named ? names[static_cast<size_t>(box)] : std::to_string(box)},
                      {fields::shown(one.get(saved_creature::kSpecies))},
                      {fields::shown(one.get(saved_creature::kLevel))},
                      {fields::shown(one.get(saved_creature::kHatch))}};
      }), actions),
   });
}

std::vector<Node> BoxedPart::buttons(const BattleProject& battle, const std::vector<json::Object>& boxed,
                                     const std::vector<std::string>& species, std::optional<int> picked)
{
   int64_t slot = picked ? saved_creature::slot_of(at(boxed, *picked)) : -1;
   auto set_egg = [this, slot](std::optional<int64_t> left)
   {
      change_("Boxed egg", [this, slot, left](Document& save)
      {
         save_boxes::set_egg(save, panel_.project(), slot, left);
      });
   };
   std::vector<Node> made = {
      fields::choice("Species", species, species_, panel_.keeps(species_)),
      nodes::number("Level", level_, 1, saved_creature::most_level(battle), panel_.keeps(level_)),
      nodes::button("Box", [this]
      {
         change_("Box creature", [this](Document& save)
         {
            save_boxes::put(save, panel_.project(), species_, level_);
         });
      }).with({.tip = "Put a creature into the current box (else the first free slot)", .enabled = !species.empty()}),
      nodes::button("Unbox", [this, slot]
      {
         change_("Unbox creature", [slot](Document& save) { save_boxes::remove(save, slot); });
      }).with({.tip = "Take the selected creature out", .enabled = picked.has_value()}),
   };

   if (nurseries::eggs(battle) != nullptr)
   {
      bool is_egg = picked && at(boxed, *picked).contains(saved_creature::kHatch);
      made.push_back(nodes::number("Steps left", steps_, 0, saved_creature::most_steps(battle), panel_.keeps(steps_)));
      made.push_back(nodes::button("Egg", [this, set_egg] { set_egg(steps_); })
                        .with({.tip = "Make the selected creature an egg with these steps left",
                               .enabled = picked.has_value()}));
      made.push_back(nodes::button("Not egg", [set_egg] { set_egg(std::nullopt); })
                        .with({.tip = "The selected egg is a creature again", .enabled = is_egg}));
   }

   return made;
}

// -- the nurseries ----------------------------------------------------------------------------------------------------

KeptPart::KeptPart(BattlePanel& panel, ChangeSave change)
   : panel_(panel), change_(std::move(change)), rows_(panel, "nursery")
{
}

Node KeptPart::node(const BattleProject& battle, const Document& save)
{
   constexpr const char* kTitle = "Nursery (Structure > Nursery)";
   constexpr const char* kEmpty = "(empty)";
   std::vector<std::string> names = nurseries::names(battle);
   std::vector<std::string> all = battle.names(battle_kinds::kSpecies);
   home_ = or_first(home_, names);
   species_ = or_first(species_, all);

   if (names.empty())
   {
      return fields::group(kTitle, {nodes::label("The structure states no nursery.")});
   }

   std::map<int64_t, const json::Object*> held;
   std::vector<int64_t> full;

   for (const json::Object* one : save_nursery::held(save, battle, home_))
   {
      if (held.try_emplace(saved_creature::slot_of(*one), one).second)
      {
         full.push_back(saved_creature::slot_of(*one));
      }
   }

   Rows rows;

   for (int64_t slot = 0; slot < save_nursery::slots(battle, home_); slot++)
   {
      const json::Object* one = held.contains(slot) ? held.at(slot) : nullptr;
      rows.push_back({{std::to_string(slot)},
                      {one != nullptr ? fields::shown(one->get(saved_creature::kSpecies)) : kEmpty},
                      {one != nullptr ? fields::shown(one->get(saved_creature::kLevel)) : ""},
                      {one != nullptr ? std::to_string(one->integer(save_nursery::kGained, 0)) : ""}});
   }

   RowActions actions;
   actions.more = [&](std::optional<int> picked) { return buttons(all, full, picked); };
   return fields::group(kTitle, {
      names.size() > 1 ? std::optional(fields::choice("Nursery", names, home_, panel_.keeps(home_))) : std::nullopt,
      rows_.node({{.title = "Slot"}, {.title = "Species"}, {.title = "Level when left"},
                  {.title = "Experience gained"}}, std::move(rows), actions),
      result(battle, save, all),
   });
}

std::vector<Node> KeptPart::buttons(const std::vector<std::string>& species, const std::vector<int64_t>& full,
                                    std::optional<int> picked)
{
   int64_t slot = picked.value_or(0);
   bool is_full = picked && std::ranges::find(full, slot) != full.end();
   return {
      fields::choice("Species", species, species_, panel_.keeps(species_)).with({.key = "kept species"}),
      nodes::number("Level", level_, 1, kHighestLevel, panel_.keeps(level_)).with({.key = "kept level"}),
      nodes::number("Gained", gained_, 0, kMostNumber, panel_.keeps(gained_)),
      nodes::button("Leave", [this, slot]
      {
         change_("Nursery slot", [this, slot](Document& save)
         {
            save_nursery::put(save, panel_.project(), home_, slot, {species_, level_, gained_});
         });
      }).with({.tip = "Leave a record in the selected slot", .enabled = picked && !species.empty()}),
      nodes::button("Take back", [this, slot]
      {
         change_("Nursery slot", [this, slot](Document& save)
         {
            save_nursery::take(save, panel_.project(), home_, slot);
         });
      }).with({.tip = "Empty the selected slot", .enabled = is_full}),
   };
}

Node KeptPart::result(const BattleProject& battle, const Document& save, const std::vector<std::string>& species) const
{
   const json::Object* waiting = save_nursery::result(save, battle, home_);
   const std::string* text = waiting != nullptr ? waiting->text(saved_creature::kSpecies) : nullptr;
   std::optional<std::string> name = text != nullptr ? std::optional(*text) : std::nullopt;
   std::optional<int64_t> hatch = waiting != nullptr ? waiting->get(saved_creature::kHatch).whole() : std::nullopt;
   auto give = [this](const std::optional<std::string>& picked, std::optional<int64_t> steps)
   {
      change_("Nursery result", [this, picked, steps](Document& one)
      {
         save_nursery::set_result(one, panel_.project(), home_, picked, steps);
      });
   };
   return fields::row({
      fields::optional_choice("Waiting result", species, name,
                              [give, hatch](const std::optional<std::string>& picked) { give(picked, hatch); }),
      nodes::check("Egg, steps left", hatch.has_value(), [give, name](bool is_on)
      {
         give(name, is_on ? std::optional<int64_t>(0) : std::nullopt);
      }).with({.enabled = nurseries::eggs(battle) != nullptr && name}),
      nodes::number("", hatch.value_or(0), 0, saved_creature::most_steps(battle),
                    [give, name](int64_t steps) { give(name, steps); })
         .with({.key = "hatch", .enabled = hatch.has_value()}),
   });
}

// -- the game's own block ---------------------------------------------------------------------------------------------

GameBlockPart::GameBlockPart(BattlePanel& panel, ChangeSave change) : panel_(panel), change_(std::move(change))
{
}

Node GameBlockPart::node(const Document& save)
{
   take(save);
   bool has_block = game_block::settings(save) != nullptr;
   return fields::group("Game block (the image's Game section: the game's own save data)", {
      fields::row({
         nodes::number("Version", version_, 0, game_block::kMaxVersion, [this](int64_t value) { version_ = value; })
            .with({.tip = "The version the game passes in its save::GameBlock (another one: not loaded)"}),
         nodes::number("Size", size_, 1, kMostNumber, [this](int64_t value) { size_ = value; })
            .with({.tip = "The game's game_block_bytes() (another size: not loaded)"}),
         nodes::button("Apply", [this]
         {
            change_("Game block", [this](Document& one)
            {
               Bytes typed;

               try
               {
                  typed = game_block::parse(hex_);
               }
               catch (const StudioError&)
               {
                  deny("the bytes are hex digits, two per byte");
               }

               game_block::set(one, version_, size_, typed);
            });
         }).with({.tip = "Write the version, size and bytes"}),
         nodes::button("From a save file", [this]
         {
            panel_.ask_file({.title = "Game block from a save file", .extensions = {"sav", "bin"}},
                            [this](const std::filesystem::path& path)
            {
               change_("Game block from a save", [path](Document& one) { game_block::take(one, path); });
            });
         }).with({.tip = "Take the Game section of a save the game wrote"}),
         nodes::button("Remove", [this] { change_("No game block", game_block::clear); })
            .with({.key = "remove game block", .tip = "The image has no Game section", .enabled = has_block}),
      }),
      nodes::lines(hex_, [this](const std::string& text) { hex_ = text; })
         .with({.key = "hex", .tip = "Hex bytes (the rest of the block is zeros)", .height = kHexLines}),
      nodes::label(game_block::describe(save).value_or("(no game block: the image has no Game section)"))
         .with({.key = "game_info"}),
   });
}

void GameBlockPart::take(const Document& save)
{
   if (shown_ == &save && revision_ == save.revision())
   {
      return;
   }

   shown_ = &save;
   revision_ = save.revision();
   version_ = 0;
   size_ = 1;
   hex_.clear();

   if (const json::Object* block = game_block::settings(save))
   {
      version_ = block->integer("version", 0);
      size_ = block->integer("size", 1);

      try
      {
         hex_ = join(game_block::hex_rows(save), "\n");
      }
      catch (const StudioError&)
      {
         // The line under the bytes says what is wrong with them.
      }
   }
}

} // namespace jasper::battle_edits::views
