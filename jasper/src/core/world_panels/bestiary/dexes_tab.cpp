/// @file
/// The Dexes tab: each has its own numbering of some entries.
#include "bestiaries/bestiary_edits.h"
#include "collections.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "text.h"
#include "world_panels/bestiary/bestiary_panel.h"
#include "world_panels/bestiary/bestiary_tabs.h"

namespace jasper
{

namespace
{

namespace edits = bestiary_edits;
namespace words = bestiaries;

class DexesTab : public BestiaryTab
{
public:
   explicit DexesTab(BestiaryPanel& panel) : BestiaryTab(panel, "dexes", "Dexes")
   {
   }

   Node view(const Bestiary& bestiary) override
   {
      std::vector<std::string> names = names_in(bestiary.dexes());
      chosen_ = kept_choice(chosen_, names);
      NamedEdits named = {
         .word = "dex", .rename = edits::rename_dex, .remove = edits::remove_dex, .move = edits::move_dex,
         .remove_tip = "A bestiary keeps at least one",
      };
      return panes(nodes::column({
                      nodes::label("Dexes (each its own numbering)"),
                      list("dexes", mapped(names, [](const std::string& name) { return ListEntry{name, name}; }),
                           chosen_),
                      part_buttons(named, [this]
                      {
                         add_named("dex", chosen_, [](Bestiary& changed, const std::string& name)
                         {
                            edits::add_dex(changed, name);
                         });
                      }, "A new dex of every entry", chosen_),
                   }),
                   entries_of(bestiary));
   }

private:
   Node entries_of(const Bestiary& bestiary)
   {
      std::vector<std::string> listed = chosen_.empty() ? std::vector<std::string>() : bestiary.dex_entries(chosen_);
      std::vector<std::string> missing =
         chosen_.empty() ? std::vector<std::string>() : without(bestiary.entry_keys(), listed);
      entry_ = contains(listed, entry_) ? entry_ : "";
      missing_ = kept_choice(missing_, missing);
      std::vector<ListEntry> shown;

      for (const std::string& key : listed)
      {
         const json::Object* entry = nullptr;

         for (const json::Object* one : bestiary.entries())
         {
            entry = entry == nullptr && one->get(words::kKey).is(key) ? one : entry;
         }

         std::string species = entry != nullptr ? entry->text_or(words::kSpecies, "") : "";
         shown.push_back({key, message(shown.size() + 1, ". ", key, in_brackets(species))});
      }

      std::vector<Node> buttons = movers("dex entry", [this](int by)
      {
         change_entry("Move in dex", [&](Bestiary& changed, const std::string& dex, const std::string& key)
         {
            edits::move_in_dex(changed, dex, key, by);
         });
      }, "Its number in this dex");
      buttons.push_back(nodes::button("Take out", [this]
      {
         change_entry("Take out of dex", edits::remove_from_dex);
      }).with({.tip = "This dex no longer numbers it"}));

      return nodes::column({
         nodes::check("Numbers every entry, in the bestiary's order",
                      !chosen_.empty() && bestiary.has_all_entries(chosen_), [this](bool is_on) { number_all(is_on); })
            .with({.key = "numbers all", .enabled = !chosen_.empty()}),
         list("dex entries", std::move(shown), entry_),
         nodes::row({
            nodes::choice("", missing, missing_, [this](const std::string& key) { missing_ = key; })
               .with({.key = "missing", .fills = true}),
            nodes::button("Add to dex", [this] { add_entry(); }).with({.tip = "Numbers it after the chosen entry"}),
         }),
         nodes::row(std::move(buttons)),
      });
   }

   void number_all(bool is_on)
   {
      change_chosen(message("Dex ", chosen_), "dex", chosen_, [&](Bestiary& bestiary, const std::string& dex)
      {
         edits::set_dex(bestiary, dex, is_on ? edits::OptionalTexts() : bestiary.dex_entries(dex));
      });
   }

   void add_entry()
   {
      if (chosen_.empty() || missing_.empty())
      {
         panel().explain_missing("Add to dex", chosen_.empty() ? "dex" : "entry outside the dex");
         return;
      }

      panel().change("Add to dex", [dex = chosen_, key = missing_, before = entry_](Bestiary& bestiary)
      {
         int after = index_of(bestiary.dex_entries(dex), before);
         edits::add_to_dex(bestiary, dex, key, after < 0 ? edits::Place() : after + 1);
      });
   }

   void change_entry(const std::string& action,
                     const std::function<void(Bestiary&, const std::string& dex, const std::string& key)>& change)
   {
      change_chosen(action, "dex entry", entry_, [&, dex = chosen_](Bestiary& bestiary, const std::string& key)
      {
         change(bestiary, dex, key);
      });
   }

   std::string chosen_;
   std::string entry_;     ///< The one chosen in the dex.
   std::string missing_;   ///< The one chosen of those outside it.
};

} // namespace

std::unique_ptr<BestiaryTab> bestiary_tabs::dexes(BestiaryPanel& panel)
{
   return std::make_unique<DexesTab>(panel);
}

} // namespace jasper
