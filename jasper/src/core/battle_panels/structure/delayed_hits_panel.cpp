/// @file
/// The Delayed hits panel: hits that land some turns after their move.
#include <memory>
#include <string>
#include <vector>

#include "battle_panels/entry_part.h"
#include "battle_panels/fields.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/structure/delayed_hit_edits.h"
#include "battles/structure/named_list.h"
#include "collections.h"
#include "compilers/battles/delayed_hits.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kSet = "Set delayed hit";
constexpr int64_t kMostAccuracy = 100;
constexpr const char* kNote =
   "A move's `delay_hit WHO TURNS NAME;` keeps a snapshot of its user at the target's position; when it lands (the "
   "end-of-turn phase delayed), the move's land phase `damage;` works the hit out through the damage pipeline. The "
   "record says what the landing takes from the time of use, whether the hit has a type and may be critical, and its "
   "accuracy check when it lands.";

EntryActions hit_actions()
{
   return {
      .names = [](const BattleProject& battle) { return delayed_hit_edits::list().names(battle); },
      .add = [](BattleProject& battle, const std::string& name) { delayed_hit_edits::add(battle, name); },
      .rename = [](BattleProject& battle, const std::string& old, const std::string& name)
      {
         delayed_hit_edits::rename(battle, old, name);
      },
      .remove = delayed_hit_edits::remove,
      .move = [](BattleProject& battle, const std::string& name, int by)
      {
         delayed_hit_edits::list().move(battle, name, by);
      },
   };
}

class DelayedHitsPanel : public BattlePanel
{
public:
   explicit DelayedHitsPanel(BattlePage& page)
      : BattlePanel(page, "delayed_hits", "Delayed hits"), hits_(*this, "delayed hit", hit_actions())
   {
   }

   bool pick(const std::string& name) override
   {
      hits_.pick(name);
      refresh();
      return true;
   }

protected:
   Node build(BattleProject& battle) override
   {
      return nodes::column({fields::note(kNote), hits_.beside(battle, [&](const std::string& name)
      {
         return form(battle, name);
      })}).with({.fills = true});
   }

private:
   Node form(const BattleProject& battle, const std::string& name)
   {
      std::vector<DelayedHitRow> rows = delayed_hit_edits::rows(battle);
      const DelayedHitRow& row = at(rows, index_of(mapped(rows, &DelayedHitRow::name), name));
      const std::vector<std::string>& parts = battles::delayed_hits::at_use();
      std::vector<Node> taken = {nodes::label("Taken on use")};
      std::vector<Node> flags = {nodes::label("Flags")};

      for (const std::string& one : parts)
      {
         taken.push_back(nodes::check(one, contains(row.at_use, one),
                                      [this, name, one, parts, had = row.at_use](bool is_on)
         {
            edit(kSet, [&]
            {
               delayed_hit_edits::set_at_use(project(), name, kept(parts, [&](const std::string& other)
               {
                  return other == one ? is_on : contains(had, other);
               }));
            });
         }));
      }

      for (const std::string& flag : battles::delayed_hits::hit_flags())
      {
         bool is_first = flag == battles::delayed_hits::hit_flags().front();
         flags.push_back(nodes::check(flag, is_first ? row.is_typed : row.is_crit, [this, name, flag](bool is_on)
         {
            edit(kSet, [&] { delayed_hit_edits::set_flag(project(), name, flag, is_on); });
         }));
      }

      return nodes::column({
         nodes::label(name, TextStyle::Heading),
         fields::row(taken),
         fields::row(flags),
         fields::row({
            nodes::number("Accuracy when it lands", row.accuracy, 0, kMostAccuracy, [this, name](int64_t value)
            {
               edit(kSet, [&] { delayed_hit_edits::set_accuracy(project(), name, value); });
            }).with({.tip = "0: no check"}),
            fields::choice("A miss says", delayed_hit_edits::message_choices(battle), row.miss_message,
                           [this, name](const std::string& key)
            {
               edit(kSet, [&] { delayed_hit_edits::set_miss_message(project(), name, key); });
            }),
         }),
         fields::note(message(name, " is used by: ", row.users.empty() ? "nothing" : join(row.users, ", "))),
      });
   }

   EntryPart hits_;
};

} // namespace

std::unique_ptr<BattlePanel> delayed_hits_panel(BattlePage& page)
{
   return std::make_unique<DelayedHitsPanel>(page);
}

} // namespace jasper::battle_edits::views
