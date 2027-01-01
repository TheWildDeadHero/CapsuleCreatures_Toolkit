/// @file
/// The Parameters tab: what every entry tells, and where the values are kept.
#include <map>

#include "bestiaries/bestiary_edits.h"
#include "bestiaries/bestiary_texts.h"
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
namespace words = bestiaries;

constexpr const char* kChoices = "choices";
constexpr const char* kFlagNames = "flags";

/// What a setting's field takes.
enum class Takes
{
   Storage,
   ItemKind,
   Number,
   Names,
   Value,   ///< One of the parameter's own.
};

struct Setting
{
   const char* key;
   const char* label;
   Takes takes;
};

constexpr Setting kSettings[] = {
   {words::kStorage, "Storage", Takes::Storage},
   {"bits", "Bits", Takes::Number},
   {"min", "Lowest", Takes::Number},
   {"max", "Highest / most characters", Takes::Number},
   {kChoices, "Choices (a, b)", Takes::Names},
   {kFlagNames, "Flags (a, b)", Takes::Names},
   {words::kOf, "Item kind", Takes::ItemKind},
   {"length", "Most items", Takes::Number},
   {words::kDefault, "Default", Takes::Value},
};

/// The kinds a list's items can have.
std::vector<std::string> kinds_in_lists()
{
   return kept(words::item_kinds(), [](const std::string& kind) { return kind != words::kText; });
}

/// What is typed about a parameter.
struct Typed
{
   std::string kind;
   bool drops_values = false;
   std::map<std::string, std::string> texts;   ///< By the setting's key.
};

Typed typed_from(const json::Object& parameter)
{
   Typed typed = {.kind = parameter.text_or(words::kKind, ""), .texts = {}};

   for (const Setting& setting : kSettings)
   {
      const json::Value& value = parameter.get(setting.key);

      if (value.is_null())
      {
         typed.texts[setting.key] = "";
      }
      else if (setting.takes == Takes::Value)
      {
         typed.texts[setting.key] = texts::format_value(parameter, value);
      }
      else
      {
         typed.texts[setting.key] =
            value.array() != nullptr ? join(value.array()->texts(), ", ") : json::words(value);
      }
   }

   return typed;
}

/// The settings as the manifest holds them; those left empty are null, which removes them.
json::Object settings_typed(const Typed& typed)
{
   std::vector<std::string> taken = edits::settings_of(typed.kind);
   json::Object given;

   for (const auto& [key, label, takes] : kSettings)
   {
      if (!contains(taken, key))
      {
         continue;
      }

      std::string text = trimmed(typed.texts.at(key));
      json::Value value;

      if (takes == Takes::Storage)
      {
         value = text == words::kSave ? json::Value(text) : json::Value();
      }
      else if (takes == Takes::ItemKind)
      {
         value = text.empty() ? kinds_in_lists().front() : text;
      }
      else if (!text.empty() && takes == Takes::Number)
      {
         std::optional<int64_t> number = written_number(text);

         if (!number)
         {
            throw DocumentError(message(key, ": a whole number, got ", json::repr(text)));
         }

         value = *number;
      }
      else if (!text.empty() && takes == Takes::Names)
      {
         value = json::Array::of(texts::parts_of(text));
      }
      else if (!text.empty())
      {
         value = texts::parse_value(json::Object{{words::kKind, typed.kind}, {words::kOf, given.get(words::kOf)}},
                                    text);
      }

      given.set(key, value);
   }

   return given;
}

/// What a new parameter needs before it compiles.
class NewParameterForm : public Panel
{
public:
   Node view() override
   {
      bool takes_choices = kind_ == words::kChoice;
      bool takes_flags = kind_ == words::kFlags;
      return nodes::column({
         nodes::text("Name", name_, [this](const std::string& text) { name_ = trimmed(text); }),
         nodes::choice("Kind", edits::parameter_kinds(), kind_, [this](const std::string& kind)
         {
            kind_ = kind;
            refresh();
         }),
         kind_ == words::kList ? std::optional(nodes::choice("Item kind", kinds_in_lists(), item_kind_,
                                                             [this](const std::string& kind) { item_kind_ = kind; }))
                               : std::nullopt,
         takes_choices || takes_flags
            ? std::optional(nodes::text(takes_flags ? "Flags (a, b)" : "Choices (a, b)", names_,
                                        [this](const std::string& text) { names_ = text; }).with({.key = "names"}))
            : std::nullopt,
      });
   }

   const std::string& name() const
   {
      return name_;
   }

   const std::string& kind() const
   {
      return kind_;
   }

   json::Object settings() const
   {
      json::Object made;

      if (kind_ == words::kList)
      {
         made.set(words::kOf, item_kind_);
      }
      else if (kind_ == words::kChoice || kind_ == words::kFlags)
      {
         made.set(kind_ == words::kChoice ? kChoices : kFlagNames, json::Array::of(texts::parts_of(names_)));
      }

      return made;
   }

private:
   std::string name_;
   std::string kind_ = edits::parameter_kinds().front();
   std::string item_kind_ = kinds_in_lists().front();
   std::string names_;
};

class ParametersTab : public BestiaryTab
{
public:
   explicit ParametersTab(BestiaryPanel& panel) : BestiaryTab(panel, "parameters", "Parameters")
   {
   }

   Node view(const Bestiary& bestiary) override
   {
      chosen_ = kept_choice(chosen_, names_in(bestiary.parameters()));
      NamedEdits named = {
         .word = "parameter", .rename = edits::rename_parameter, .remove = edits::remove_parameter,
         .move = edits::move_parameter, .rename_tip = "Every entry's value follows",
         .remove_tip = "With every entry's value of it",
      };
      std::vector<ListEntry> entries = mapped(bestiary.parameters(), [](const json::Object* parameter)
      {
         std::string name = parameter->text_or(words::kName, "");
         bool is_saved = parameter->get(words::kStorage).is(words::kSave);
         return ListEntry{name, message(name, ": ", parameter->text_or(words::kKind, ""), is_saved ? " (save)" : "")};
      });
      return panes(nodes::column({
                      nodes::label("Parameters (every entry has each)"),
                      list("parameters", std::move(entries), chosen_),
                      part_buttons(named, [this] { add(); }, "A new parameter", chosen_),
                   }),
                   chosen_.empty() ? nodes::column({}) : nodes::scroll(form(bestiary)));
   }

private:
   Typed& typed(const Bestiary& bestiary)
   {
      const json::Object& parameter = bestiary.parameter(chosen_);
      return draft_.of(json::format_flat(parameter), [&] { return typed_from(parameter); });
   }

   Node form(const Bestiary& bestiary)
   {
      Typed& now = typed(bestiary);
      std::vector<std::string> taken =
         contains(edits::parameter_kinds(), now.kind) ? edits::settings_of(now.kind) : std::vector<std::string>();
      std::vector<Node> items = {
         nodes::choice("Kind", edits::parameter_kinds(), now.kind, [this, &now](const std::string& kind)
         {
            now.kind = kind;
            panel().refresh();
         }),
      };

      for (const Setting& setting : kSettings)
      {
         if (contains(taken, setting.key))
         {
            items.push_back(field(now, setting));
         }
      }

      items.push_back(nodes::check("Drop every entry's value of it", now.drops_values,
                                   [&now](bool is_on) { now.drops_values = is_on; })
                         .with({.tip = "Without it a change the existing values do not fit is refused"}));
      items.push_back(nodes::row({nodes::button("Apply", [this] { apply(); })
                                     .with({.tip = "Change the parameter (checked by the compiler)"})}));
      return nodes::column(std::move(items));
   }

   static Node field(Typed& now, const Setting& setting)
   {
      const std::string& text = now.texts[setting.key];
      auto set = [&now, key = setting.key](const std::string& given) { now.texts[key] = given; };

      if (setting.takes == Takes::Storage || setting.takes == Takes::ItemKind)
      {
         std::vector<std::string> options = setting.takes == Takes::Storage ? words::storages() : kinds_in_lists();
         return nodes::choice(setting.label, options, text.empty() ? options.front() : text, set)
            .with({.key = setting.key});
      }

      return nodes::text(setting.label, text, set).with({.key = setting.key, .tip = "Empty: the default"});
   }

   void apply()
   {
      if (panel().current() == nullptr)
      {
         return;
      }

      Typed now = typed(*panel().current());
      bool is_done = change_chosen("Parameter " + chosen_, "parameter", chosen_,
                                   [&](Bestiary& bestiary, const std::string& name)
      {
         edits::set_parameter(bestiary, name, now.kind, settings_typed(now), now.drops_values);
      });

      if (is_done)
      {
         draft_.drop();
         panel().refresh();
      }
   }

   void add()
   {
      auto form = std::make_shared<NewParameterForm>();
      panel().ask_form("Add parameter", form, [this, form]
      {
         bool is_done = panel().change("Add parameter", [&](Bestiary& bestiary)
         {
            edits::add_parameter(bestiary, form->name(), form->kind(), form->settings());
         });

         if (is_done)
         {
            chosen_ = form->name();
            panel().refresh();
         }
      });
   }

   Draft<Typed> draft_;
   std::string chosen_;
};

} // namespace

std::unique_ptr<BestiaryTab> bestiary_tabs::parameters(BestiaryPanel& panel)
{
   return std::make_unique<ParametersTab>(panel);
}

} // namespace jasper
