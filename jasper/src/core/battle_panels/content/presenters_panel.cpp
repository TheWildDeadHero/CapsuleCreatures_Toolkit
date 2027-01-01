/// @file
/// The Presenters panel: who stands beside the battlers, how they come in, and what they say.
#include <algorithm>
#include <cctype>
#include <cstdint>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/content/content_panels.h"
#include "battle_panels/content/presenter_stage.h"
#include "battle_panels/entry_panel.h"
#include "battle_panels/fields.h"
#include "battles/battle_entries.h"
#include "battles/battle_kinds.h"
#include "battles/content/party_edits.h"
#include "collections.h"
#include "compilers/battles/battle_texts.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/presenter_compiler.h"
#include "files.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

using battles::PresenterCompiler;

constexpr const char* kSprite = "sprite";
constexpr const char* kAt = "at";
constexpr const char* kReturns = "returns";
constexpr const char* kStyle = "style";
constexpr const char* kFrames = "frames";
constexpr const char* kFrom = "from";
constexpr const char* kWhen = "when";
constexpr const char* kSequence = PresenterCompiler::kSequence;
constexpr const char* kStay = PresenterCompiler::kStay;
constexpr const char* kSlide = "slide";
constexpr const char* kNoMotion = "none";
constexpr const char* kNoParty = "(party)";

std::optional<std::string> text_of(const json::Object& entry, const char* key)
{
   const std::string* text = entry.text(key);
   return text != nullptr ? std::optional(*text) : std::nullopt;
}

/// The names of the parties a presenter speaks for.
std::vector<std::string> parties_of(const BattleProject& battle, const std::string& presenter)
{
   std::vector<std::string> found;

   for (const json::Object* party : battle.battle().data().objects(battle_kinds::kParties))
   {
      if (contains(party->texts(party_edits::kPresenters), presenter))
      {
         found.push_back(party->text_or(kName, ""));
      }
   }

   return found;
}

class PresentersPanel : public EntryPanel
{
public:
   explicit PresentersPanel(BattlePage& page)
      : EntryPanel(page, "presenters", "Presenters", battle_kinds::kPresenters), stage_(*this)
   {
   }

   void stop() override
   {
      stage_.stop();
   }

protected:
   Node form(BattleProject& battle, const std::string& name, const json::Object& entry) override
   {
      auto [x, y] = pair_of(entry.get(kAt)).value_or(std::pair<int64_t, int64_t>(0, 0));
      std::vector<std::string> parties = parties_of(battle, name);
      std::string many = word("party", true);
      const bool* returns = entry.get(kReturns).flag();
      return nodes::column({
         fields::row({
            fields::optional_choice("Sprite", mapped(presenter_previews::sprite_sizes(battle),
                                                     [](const auto& one) { return one.first; }),
                                    text_of(entry, kSprite), [this](const std::optional<std::string>& sprite)
            {
               set(kSprite, sprite ? json::Value(*sprite) : json::Value());
            }),
            nodes::number("Offset from the stand: x", x, INT8_MIN, INT8_MAX,
                          [this, other = y](int64_t value) { put_at(value, other); }),
            nodes::number("y", y, INT8_MIN, INT8_MAX, [this, other = x](int64_t value) { put_at(other, value); }),
            nodes::check("comes back when its party is defeated or wins", returns != nullptr && *returns,
                         [this](bool is_on)
            {
               set(kReturns, is_on ? json::Value(true) : json::Value(), "Set returns");
            }),
         }),
         motion(entry, presenter_previews::kEnter, "Entrance"),
         motion(entry, presenter_previews::kExit, "Exit"),
         texts(battle, entry, parties),
         fields::note(parties.empty() ? message("No ", lowered(many), " show it yet (attach it on the ", many, " tab).")
                                      : message("Shown by: ", join(parties, ", "))),
         stage_.node(battle, name, entry),
      });
   }

private:
   void put_at(int64_t x, int64_t y)
   {
      set(kAt, x == 0 && y == 0 ? json::Value() : json::Value(json::Array{x, y}), "Set offset");
   }

   Node texts(const BattleProject& battle, const json::Object& entry, const std::vector<std::string>& parties)
   {
      std::vector<Node> parts;

      for (const std::string& key : PresenterCompiler::texts())
      {
         std::optional<std::string> now = text_of(entry, key.c_str());
         std::string title = key;
         title.front() = static_cast<char>(std::toupper(static_cast<unsigned char>(title.front())));
         parts.push_back(nodes::text(title, now.value_or(""), [this, key](const std::string& given)
         {
            set(key, given.empty() ? json::Value() : json::Value(given), message("Set ", key, " text"));
         }).with({.key = key + " text"}));

         if (!now)
         {
            continue;
         }

         try
         {
            battle.texts().term_text(*now, "text", {"party"});
            parts.push_back(fields::note("Reads: " + presenter_previews::text_of(
               battle, *now, parties.empty() ? kNoParty : parties.front())));
         }
         catch (const StudioError& error)
         {
            parts.push_back(nodes::label(error.what(), TextStyle::Error));
         }
      }

      return fields::group(message("Texts ({party}: the ", word("party"), "'s name; {@concept}: a term)"), parts);
   }

   Node motion(const json::Object& entry, const std::string& kind, const std::string& heading)
   {
      bool is_exit = kind == presenter_previews::kExit;
      const json::Object kNothing;
      const json::Object& now = entry.child(kind) != nullptr ? *entry.child(kind) : kNothing;
      std::string style = now.text_or(kStyle, PresenterCompiler::motions().front());
      std::vector<std::string> styles = kept(PresenterCompiler::motions(), [&](const std::string& one)
      {
         return is_exit || one != kStay;
      });
      auto put = [this, kind](const char* key)
      {
         return [this, kind, key](const json::Value& value) { set_motion(kind, key, value); };
      };
      auto choice = [&](const std::string& label, const std::vector<std::string>& names, const char* key)
      {
         return fields::choice(label, names, now.text_or(key, names.front()),
                               [give = put(key)](const std::string& name) { give(name); });
      };
      std::vector<Node> controls = {
         fields::choice("Style", styles, style, [give = put(kStyle)](const std::string& name) { give(name); }),
      };

      if (style != kNoMotion && style != kStay && style != kSequence)
      {
         controls.push_back(nodes::number("Frames", now.integer(kFrames, PresenterCompiler::kDefaultFrames), 1,
                                          battles::kU8Max, [give = put(kFrames)](int64_t count) { give(count); }));
      }

      if (style == kSlide)
      {
         controls.push_back(choice(is_exit ? "Slide to" : "Slide from", PresenterCompiler::edges(), kFrom));
      }

      if (is_exit && style != kStay)
      {
         controls.push_back(choice("Leaves", PresenterCompiler::exit_when(), kWhen));
      }

      if (style == kSequence)
      {
         controls.push_back(fields::text("Sequence", now.get(kSequence), [give = put(kSequence)](
                                                                            const std::optional<std::string>& file)
         {
            give(file ? json::Value(trimmed(*file)) : json::Value());
         }));
         controls.push_back(nodes::button("Choose", [this, kind] { choose_sequence(kind); })
                               .with({.key = "choose " + kind,
                                      .tip = "Pick a sequence file (capsule.sequence/1); it is stored relative to the "
                                             "battle data"}));
      }

      return fields::group(heading, {fields::row(controls).with({.key = kind})});
   }

   void choose_sequence(const std::string& kind)
   {
      std::filesystem::path folder = project().battle().path().parent_path();
      ask_file({.title = "Presenter sequence", .extensions = {"json"}, .folder = folder},
               [this, kind, folder](const std::filesystem::path& path)
      {
         set_motion(kind, kSequence, relative_path(path, folder));
      });
   }

   void set_motion(const std::string& kind, const std::string& key, const json::Value& value)
   {
      const json::Object* had = battle_entries::entry(project(), battle_kinds::kPresenters, shown_entry()).child(kind);
      json::Object now = had != nullptr ? *had : json::Object();
      put(now, key, value);
      std::string style = now.text_or(kStyle, "");
      bool is_still = style == kNoMotion || style == kStay;

      // What another style needed goes.
      std::vector<std::pair<const char*, bool>> unused = {
         {kFrames, is_still},
         {kFrom, style != kSlide},
         {kSequence, style != kSequence},
         {kWhen, style == kStay},
      };

      for (const auto& [part, is_unused] : unused)
      {
         if (is_unused)
         {
            now.remove(part);
         }
      }

      set(kind, now.empty() ? json::Value() : json::Value(now),
          kind == presenter_previews::kEnter ? "Set entrance" : "Set exit");
   }

   PresenterStage stage_;
};

} // namespace

std::unique_ptr<BattlePanel> presenters_panel(BattlePage& page)
{
   return std::make_unique<PresentersPanel>(page);
}

} // namespace jasper::battle_edits::views
