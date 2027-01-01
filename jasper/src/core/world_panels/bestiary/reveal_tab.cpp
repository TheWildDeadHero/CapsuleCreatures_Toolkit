/// @file
/// The Reveal tab: which parameters an entry shows, by its dex state and its counters.
#include <algorithm>

#include "bestiaries/bestiary_edits.h"
#include "bestiaries/bestiary_texts.h"
#include "bestiaries/bestiary_views.h"
#include "collections.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "world_panels/bestiary/bestiary_panel.h"
#include "world_panels/bestiary/bestiary_tabs.h"

namespace jasper
{

namespace
{

namespace edits = bestiary_edits;
namespace texts = bestiary_texts;
namespace views = bestiary_views;
namespace words = bestiaries;

constexpr const char* kAnyEntry = "(any entry)";

/// What is typed about a rule.
struct Typed
{
   std::vector<std::string> shown;
   std::string when;
};

class RevealTab : public BestiaryTab
{
public:
   explicit RevealTab(BestiaryPanel& panel) : BestiaryTab(panel, "reveal", "Reveal")
   {
   }

   Node view(const Bestiary& bestiary) override
   {
      return nodes::split(true, {
         rules(bestiary).with({.fills = true}),
         nodes::scroll(nodes::column({rule_form(bestiary), preview(bestiary)})).with({.fills = true}),
      }).with({.fills = true});
   }

private:
   Node rules(const Bestiary& bestiary)
   {
      std::vector<const json::Object*> all = bestiary.reveal_rules();
      chosen_ = std::clamp(chosen_, 0, std::max(0, count_of(all) - 1));
      TableNode table = {};
      table.columns = {{"#"}, {"Shows"}, {"When"}};
      table.selected = all.empty() ? -1 : chosen_;
      table.select = [this](int row)
      {
         chosen_ = row;
         panel().refresh();
      };

      for (const json::Object* rule : all)
      {
         table.rows.push_back({{to_text(table.rows.size() + 1)}, {join(rule->texts(words::kParams), ", ")},
                               {texts::format_when(rule->get(words::kWhen))}});
      }

      std::vector<Node> buttons = {
         nodes::button("Add rule", [this] { add(); }).with({.tip = "Shows the checked parameters once seen"}),
         nodes::button("Remove", [this] { change_rule("Remove rule", edits::remove_rule); })
            .with({.key = "remove rule"}),
      };
      append(buttons, movers("rule", [this](int by)
      {
         change_rule("Move rule", [&](Bestiary& changed, int rule) { chosen_ = edits::move_rule(changed, rule, by); });
      }));

      return nodes::column({
         nodes::label("Rules (one naming a parameter shows it when its condition holds; rules naming the same one are "
                      "alternatives)"),
         Node{std::move(table)}.with({.key = "rules", .fills = true}),
         nodes::row(std::move(buttons)),
         bestiary.function(words::kReveal) != nullptr
            ? std::nullopt
            : std::optional(nodes::button("Add reveal function", [this]
              {
                 panel().change("Add reveal function", [](Bestiary& changed)
                 {
                    edits::add_function(changed, words::kReveal, words::kReveal);
                 });
              }).with({.tip = "Which parameters an entry shows by its dex state and counters"})),
      });
   }

   Typed& typed(const Bestiary& bestiary)
   {
      std::vector<const json::Object*> all = bestiary.reveal_rules();
      const json::Object* rule = chosen_ < count_of(all) ? at(all, chosen_) : nullptr;
      return draft_.of(message(chosen_, "|", rule != nullptr ? json::format_flat(*rule) : ""), [&]
      {
         return rule == nullptr ? Typed() : Typed{rule->texts(words::kParams),
                                                  texts::format_when(rule->get(words::kWhen))};
      });
   }

   Node rule_form(const Bestiary& bestiary)
   {
      Typed& now = typed(bestiary);
      std::string level = bestiary.function(words::kResearch) == nullptr
                             ? "" : "; research_level>=N asks the entry's research level";
      return nodes::column({
         nodes::label("The chosen rule shows"),
         checks("subjects", bestiary.subjects(), now.shown, [this, &now](const std::vector<std::string>& ticked)
         {
            now.shown = ticked;
            panel().refresh();
         }),
         nodes::text("When", now.when, [&now](const std::string& text) { now.when = text; })
            .with({.tip = "seen | caught | COUNTER>=N | research_level>=N, joined with ',' (all must hold)"}),
         nodes::label(message("Counters (save numbers): ", words::listed(bestiary.counters(), "none declared"), level),
                      TextStyle::Muted).with({.key = "counters note"}),
         nodes::row({nodes::button("Apply", [this] { apply(); })
                        .with({.tip = "Store the rule's parameters and condition"})}),
      });
   }

   Node preview(const Bestiary& bestiary)
   {
      std::vector<std::string> entries = {kAnyEntry};
      append(entries, bestiary.entry_keys());
      entry_ = kept_choice(entry_, entries);
      auto setter = [this](std::string& text)
      {
         return [this, &text](const std::string& given)
         {
            text = given;
            panel().refresh();
         };
      };
      return nodes::column({
         nodes::choice("Preview: an entry", views::dex_states(), state_, setter(state_)),
         nodes::text("Counters", counters_, setter(counters_)).with({.tip = "COUNTER=N, ..."}),
         nodes::choice("Research of", entries, entry_, setter(entry_)),
         nodes::label(preview_text(bestiary)).with({.key = "reveal preview"}),
         bestiary.function(words::kReveal) != nullptr
            ? std::nullopt
            : std::optional(nodes::label("The bestiary declares no reveal function: every parameter shows (Add reveal "
                                         "function).", TextStyle::Muted).with({.key = "reveal note"})),
      });
   }

   std::string preview_text(const Bestiary& bestiary) const
   {
      try
      {
         std::vector<std::string> shown;
         std::vector<std::string> hidden;

         for (const auto& [name, shows] :
              views::reveal_preview(bestiary, state_, texts::parse_counters(counters_),
                                    entry_ == kAnyEntry ? std::optional<std::string>() : entry_))
         {
            (shows ? shown : hidden).push_back(name);
         }

         return message("Shows: ", words::listed(shown, "-"), "\nHides: ", words::listed(hidden, "-"));
      }
      catch (const StudioError& error)
      {
         return error.what();
      }
   }

   void change_rule(const std::string& action, const std::function<void(Bestiary&, int rule)>& change)
   {
      if (panel().current() == nullptr || panel().current()->reveal_rules().empty())
      {
         panel().explain_missing(action, "rule");
         return;
      }

      panel().change(action, [&, rule = chosen_](Bestiary& bestiary) { change(bestiary, rule); });
   }

   void apply()
   {
      if (panel().current() != nullptr)
      {
         Typed now = typed(*panel().current());
         change_rule("Reveal rule", [&](Bestiary& bestiary, int rule)
         {
            edits::set_rule(bestiary, rule, now.shown, texts::parse_when(now.when));
         });
      }
   }

   void add()
   {
      const Bestiary* bestiary = panel().current();

      if (bestiary == nullptr || bestiary->function(words::kReveal) == nullptr)
      {
         panel().say("Add rule: the bestiary declares no reveal function");
         return;
      }

      std::vector<std::string> shown = typed(*bestiary).shown;
      int added = -1;
      bool is_done = panel().change("Add reveal rule", [&](Bestiary& changed)
      {
         std::vector<std::string> subjects = changed.subjects();
         subjects.resize(std::min<size_t>(subjects.size(), 1));
         added = edits::add_rule(changed, shown.empty() ? subjects : shown, texts::parse_when(words::kSeen));
      });

      if (is_done)
      {
         chosen_ = added;
         panel().refresh();
      }
   }

   Draft<Typed> draft_;
   int chosen_ = 0;
   std::string state_ = views::dex_states().front();
   std::string counters_;
   std::string entry_ = kAnyEntry;
};

} // namespace

std::unique_ptr<BestiaryTab> bestiary_tabs::reveal(BestiaryPanel& panel)
{
   return std::make_unique<RevealTab>(panel);
}

} // namespace jasper
