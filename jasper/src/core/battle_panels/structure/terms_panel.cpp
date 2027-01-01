/// @file
/// The Terms panel: the game's own words for what the engine has.
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/structure/terms.h"
#include "collections.h"
#include "compilers/battle_terms.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kNote =
   "The game's words for what the engine calls party, trait, passive, ... Editor labels use them, and battle texts "
   "write {@concept} or {@concept:many} for them. Greyed words are the engine's defaults; a plural left out is derived "
   "by the plural rule.";
constexpr const char* kMany = "many";
constexpr int kWordColumn = 1;

/// Whether the game gives a word's plural itself.
bool has_own_plural(const BattleProject& battle, const std::string& concept_name)
{
   const json::Object* section = battle.data_of(terms::kKey).child(terms::kKey);
   const json::Object* given = section != nullptr ? section->child(concept_name) : nullptr;
   return given != nullptr && given->contains(kMany);
}

class TermsPanel : public BattlePanel
{
public:
   explicit TermsPanel(BattlePage& page) : BattlePanel(page, "terms", "Terms"), words_(*this, "terms")
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      OrderedMap<TermWords> all = terms::all(battle);
      std::vector<std::string> concepts = mapped(all, [](const auto& one) { return one.first; });
      const std::vector<std::string>& rules = battle_terms::plural_rules();
      RowActions actions;
      actions.commit = [this, concepts](int row, int column, const std::string& text)
      {
         change(at(concepts, row), column, trimmed(text));
      };
      actions.more = [this, concepts](std::optional<int> row)
      {
         std::string name = row ? at(concepts, *row) : "";
         return std::vector<Node>{nodes::button("Reset to default", [this, name]
         {
            edit("Reset terms", [&] { terms::set(project(), name, std::nullopt); });
         }).with({.tip = "The selected concept uses the engine's words again",
                  .enabled = row && terms::is_own(project(), name)})};
      };
      Rows rows;

      for (const auto& [name, shown] : all)
      {
         bool is_own = terms::is_own(battle, name);
         bool has_many = has_own_plural(battle, name);
         std::string origin = !is_own ? "engine default" : has_many ? "game word" : "game word, plural derived";
         rows.push_back({{name}, styled(shown.one, is_own ? TextStyle::Normal : TextStyle::Muted),
                         styled(shown.many, has_many ? TextStyle::Normal : TextStyle::Muted),
                         styled(origin, TextStyle::Muted)});
      }

      return fields::page({
         fields::note(kNote),
         nodes::row({fields::choice("Plurals left out", rules, terms::rule(battle).value_or(rules.front()),
                                    [this, usual = rules.front()](const std::string& rule)
         {
            edit("Plural rule", [&]
            {
               terms::set_rule(project(), rule == usual ? std::nullopt : std::optional(rule));
            });
         })}),
         words_.node({{.title = "Concept"}, {.title = "Word", .is_text = true}, {.title = "Plural", .is_text = true},
                      {.title = ""}}, std::move(rows), actions),
      });
   }

private:
   void change(const std::string& name, int column, const std::string& text)
   {
      OrderedMap<TermWords> all = terms::all(project());
      const TermWords& now = all.at(name);
      std::string one = column == kWordColumn ? text : now.one;

      if (one.empty())
      {
         refuse("A word can't be empty (Reset to default gives the engine's word back).");
         return;
      }

      // A plural that the compiler makes itself is not written; it follows a new word.
      std::string many = column != kWordColumn ? text : has_own_plural(project(), name) ? now.many : "";
      bool is_derived = many.empty() || many == terms::plural_of(project(), one);
      edit("Term " + name, [&]
      {
         terms::set(project(), name, one, is_derived ? std::nullopt : std::optional(many));
      });
   }

   RowPart words_;
};

} // namespace

std::unique_ptr<BattlePanel> terms_panel(BattlePage& page)
{
   return std::make_unique<TermsPanel>(page);
}

} // namespace jasper::battle_edits::views
