/// @file
/// The Contacts panel: creatures one can reach from afar, and how.
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/entry_part.h"
#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/battle_kinds.h"
#include "battles/entry_tools.h"
#include "battles/previews/call_preview.h"
#include "battles/structure/calls.h"
#include "battles/structure/field_actions.h"
#include "battles/structure/named_list.h"
#include "battles/structure/nurseries.h"
#include "battles/structure/step_effects.h"
#include "collections.h"
#include "compilers/battles/call_compiler.h"
#include "compilers/battles/checks.h"
#include "compilers/rulesets/ruleset_limits.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

using battles::CallCompiler;

constexpr const char* kNote =
   "A contact list keeps creatures outside the party and the boxes; a call method is a rule for reaching one of them. "
   "What they are (a phone, letters, a whistle) is the game's: scripts use them with `contact`. Values are numbers or "
   "expressions over the contact (callee), the first party member (caller), the call, the context values, flags and "
   "variables.";
constexpr int64_t kPreviewLevel = 10;
constexpr int kValueColumn = 2;

/// How one value of a method is shown.
struct ValueTexts
{
   std::string label;
   std::string hint = {};   ///< What it is without a text, and an example.
};

const std::map<std::string, ValueTexts>& value_texts()
{
   static const std::map<std::string, ValueTexts> kTexts = {
      {calls::kRequires, {"Condition", "Empty: always. E.g. callee.level >= 10"}},
      {calls::kOdds, {"Odds", "Empty: always. E.g. 50 + calls"}},
      {calls::kOutOf, {"Odds out of"}},
      {calls::kFee, {"Fee", "Empty: free. E.g. callee.level * 10"}},
      {calls::kAfter, {"Arrives after (steps)", "Empty: at once. E.g. 200"}},
      {calls::kArriveOdds, {"Arrival odds", "Empty: always. E.g. 90"}},
      {calls::kArriveOutOf, {"Arrival odds out of"}},
      {calls::kRest, {"Rest (steps)", "Empty: none. E.g. 100"}},
   };
   return kTexts;
}

std::string event_title(const std::string& event)
{
   return event == "ring" ? "A call rings" : event == "arrive" ? "A contact arrived" : "A contact was lost";
}

/// The moments only a contact that comes has.
const std::vector<std::string>& arrival_moments()
{
   static const std::vector<std::string> kMoments = {"arrived", "lost"};
   return kMoments;
}

std::string words_tip()
{
   std::vector<std::string> words =
      mapped(CallCompiler::records(), [](const std::string& one) { return one + ".ROLE"; });
   append(words, CallCompiler::parts());
   return join(words, ", ") + ", flag.NAME, var.NAME";
}

using Add = std::function<void(BattleProject&, const std::string&)>;

EntryActions actions_of(const std::string& kind, Add add)
{
   return {
      .names = [kind](const BattleProject& battle) { return calls::names(battle, kind); },
      .add = std::move(add),
      .rename = [kind](BattleProject& battle, const std::string& old, const std::string& name)
      {
         calls::rename(battle, kind, old, name);
      },
      .remove = [kind](BattleProject& battle, const std::string& name) { calls::remove(battle, kind, name); },
      .move = [kind](BattleProject& battle, const std::string& name, int by) { calls::move(battle, kind, name, by); },
   };
}

/// What a method does for a creature of a species and level.
std::string preview_text(const BattleProject& battle, const std::string& method, const std::string& species,
                         int64_t level)
{
   std::shared_ptr<const battles::BattleInfo> compiled = battle.compile().battle;

   if (compiled == nullptr)
   {
      return "";
   }

   json::Object record = {{"species", species}, {"level", level}};
   json::Object merged = battle.merged();
   const json::Object* layout = merged.child("monster_layout");

   if (layout != nullptr)
   {
      for (const json::Object* role : layout->objects("roles"))
      {
         const std::string* custom = role->text("custom");

         if (custom != nullptr && role->contains("default"))
         {
            record.set(*custom, role->get("default"));
         }
      }
   }

   try
   {
      return call_preview::text_of(call_preview::of(*compiled, method, {.callee = record, .caller = record},
                                                    {{"contacts", 1}, {"alike", 1}}));
   }
   catch (const StudioError& error)
   {
      return error.what();
   }
}

class CallsPanel : public BattlePanel
{
public:
   explicit CallsPanel(BattlePage& page)
      : BattlePanel(page, CallCompiler::kKey, "Contacts"),
        lists_(*this, calls::noun(calls::kLists), actions_of(calls::kLists, [](BattleProject& battle,
                                                                               const std::string& name)
        {
           calls::add_list(battle, name);
        })),
        methods_(*this, calls::noun(calls::kMethods), actions_of(calls::kMethods, [](BattleProject& battle,
                                                                                     const std::string& name)
        {
           calls::add_method(battle, name);
        })),
        changes_(*this, "call changes")
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      return nodes::column({
         fields::note(kNote),
         nodes::split(false, {
            lists_.beside(battle, [&](const std::string& name) { return list_form(battle, name); })
               .with({.key = "lists"}),
            methods_.beside(battle, [&](const std::string& name) { return method_form(battle, name); })
               .with({.key = "methods"}),
         }).with({.fills = true}),
      }).with({.fills = true});
   }

private:
   Node list_form(const BattleProject& battle, const std::string& name)
   {
      ContactRow row = calls::list_row(battle, name);
      auto set = [this, name](const char* key)
      {
         return [this, name, key](const auto& value)
         {
            edit(message("Contact list ", key), [&] { calls::set_list(project(), name, key, json::Value(value)); });
         };
      };
      return nodes::column({
         nodes::label(name, TextStyle::Heading),
         nodes::text("Label", row.label, set(kLabel)),
         nodes::row({nodes::number("Holds", row.capacity, 1, CallCompiler::kMaxCapacity, set(calls::kCapacity))}),
         fields::expression("Accepts", row.accepts, set(calls::kAccepts))
            .with({.tip = "Empty: every creature. E.g. alike < 2. Reads " + words_tip()}),
         fields::group("Events (scripts)", {fields::row(mapped(CallCompiler::events(), [&](const std::string& event)
         {
            std::string script = calls::script_of(battle, event);
            return fields::optional_choice(event_title(event), field_actions::script_names(battle),
                                           script.empty() ? std::nullopt : std::optional(script),
                                           [this, event](const std::optional<std::string>& chosen)
            {
               edit(message("Calls ", event, " script"), [&] { calls::set_script(project(), event, chosen); });
            });
         }))}),
      });
   }

   Node method_form(const BattleProject& battle, const std::string& name)
   {
      OrderedMap<json::Value> row = calls::method_row(battle, name);
      bool is_incoming = row.at(calls::kDirection).is(CallCompiler::kIncoming);
      bool arrives = row.at(calls::kArrives).is_truthy();
      auto set = [this, name](const std::string& key)
      {
         return [this, name, key](const auto& value)
         {
            edit("Call method " + key, [&] { calls::set_method(project(), name, key, json::Value(value)); });
         };
      };
      auto text_at = [&](const char* key) { return fields::shown(row.at(key)); };
      auto odds = [&](const char* label_key, const char* odds_key)
      {
         const int64_t* value = row.at(label_key).integer();
         return nodes::number(value_texts().at(label_key).label, value != nullptr ? *value : 1, 1, battles::kU16Max,
                              set(label_key)).with({.enabled = !row.at(odds_key).is("")});
      };
      auto value = [&](const char* key)
      {
         const ValueTexts& texts = value_texts().at(key);
         return fields::expression(texts.label, row.at(key), set(key))
            .with({.tip = message(texts.hint, ". Reads ", words_tip())});
      };
      std::optional<Node> check;

      if (is_incoming)
      {
         check = fields::choice("Check (step effect)", step_effects::list().names(battle), text_at(calls::kCheck),
                                set(calls::kCheck));
      }

      std::vector<Node> parts = {
         nodes::label(name, TextStyle::Heading),
         nodes::text("Label", text_at(kLabel), set(kLabel)),
         fields::row({
            fields::choice("Contact list", calls::names(battle, calls::kLists), text_at(calls::kList),
                           set(calls::kList)),
            fields::choice("Direction", CallCompiler::directions(), text_at(calls::kDirection),
                           set(calls::kDirection)),
            check,
         }),
         value(calls::kRequires),
         value(calls::kOdds),
         nodes::row({odds(calls::kOutOf, calls::kOdds)}),
      };

      if (!is_incoming)
      {
         parts.push_back(value(calls::kFee));
      }

      parts.push_back(nodes::check("An answered contact sets out and arrives", arrives, set(calls::kArrives)));

      if (arrives)
      {
         parts.push_back(value(calls::kAfter));
         parts.push_back(value(calls::kArriveOdds));
         parts.push_back(nodes::row({odds(calls::kArriveOutOf, calls::kArriveOdds)}));
      }

      parts.push_back(value(calls::kRest));
      parts.push_back(changes_of(battle, name, arrives));
      parts.push_back(preview(battle, name));
      return nodes::column(parts);
   }

   Node changes_of(const BattleProject& battle, const std::string& name, bool arrives)
   {
      std::vector<CallChangeRow> rows = calls::changes(battle, name);
      std::vector<std::string> moments = arrives ? CallCompiler::moments()
                                                 : without(CallCompiler::moments(), arrival_moments());
      std::vector<std::string> roles = nurseries::role_choices(battle);
      RowActions actions;
      actions.commit = [this, name](int row, int column, const std::string& text)
      {
         if (column == kValueColumn)
         {
            edit("Call change value", [&] { calls::set_change(project(), name, row, text); });
         }
      };
      actions.add = [this, name, moments, roles] { add_change(name, moments, roles); };
      actions.full = roles.empty() ? std::optional<std::string>("the record has no custom role of one element")
                                   : std::nullopt;
      actions.remove = [this, name](int row)
      {
         edit("Remove call change", [&] { calls::remove_change(project(), name, row); });
      };
      return nodes::column({
         nodes::label("What a call writes into the contact's record"),
         changes_.node({{.title = "When"}, {.title = "Role"}, {.title = "New value", .is_text = true}},
                       mapped(rows, [](const CallChangeRow& one)
         {
            return Cells{{one.moment}, {one.role}, fixed(one.value, false, words_tip())};
         }), actions),
      });
   }

   void add_change(const std::string& name, const std::vector<std::string>& moments,
                   const std::vector<std::string>& roles)
   {
      static constexpr const char* kTitle = "Add call change";
      ask_one(kTitle, "When", moments, [this, name, roles](const std::string& moment)
      {
         ask_one(kTitle, "Role", roles, [this, name, moment](const std::string& role)
         {
            ask_value(kTitle, "New value", message("callee.", role, " + 1"),
                      [this, name, moment, role](const std::string& value)
            {
               edit(kTitle, [&] { calls::add_change(project(), name, moment, role, value); });
            });
         });
      });
   }

   Node preview(const BattleProject& battle, const std::string& name)
   {
      std::vector<std::string> all = names(battle.battle().data(), battle_kinds::kSpecies);

      if (!species_ || !contains(all, *species_))
      {
         species_ = all.empty() ? std::nullopt : std::optional(all.front());
      }

      return nodes::column({
         fields::row({
            fields::choice("A call to", all, species_, [this](const std::string& chosen)
            {
               species_ = chosen;
               refresh();
            }),
            nodes::number("Level", level_, 1, ruleset_limits::kByteMax, keeps(level_)),
         }),
         nodes::label(species_ ? preview_text(battle, name, *species_, level_) : "").with({.key = "call"}),
      });
   }

   EntryPart lists_;
   EntryPart methods_;
   RowPart changes_;
   std::optional<std::string> species_;
   int64_t level_ = kPreviewLevel;
};

} // namespace

std::unique_ptr<BattlePanel> calls_panel(BattlePage& page)
{
   return std::make_unique<CallsPanel>(page);
}

} // namespace jasper::battle_edits::views
