/// @file
/// See menu_preview.h.
#include "assets/menus/menu_preview.h"

#include <algorithm>
#include <climits>

#include "assets/boxes/box_style.h"
#include "assets/boxes/box_styles.h"
#include "assets/menus/menu_keys.h"
#include "assets/menus/menu_run.h"
#include "compilers/assets/asset_input.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr const char* kPreview = "menu_preview";

/// A setting and what it is.
struct Meaning
{
   const char* name;
   const char* text;
};

const std::vector<Meaning> kMeanings = {
   {"kind", "one of KINDS"},
   {"items", "a list of option texts (text:KEY: a table's text)"},
   {"columns", "grid columns (2 or more)"},
   {"option_width", "grid pixels per column (0: fitted)"},
   {"shown", "list rows shown"},
   {"cursor", "the first option under the cursor"},
   {"cancel", "a cancel key answers (true / false)"},
   {"script", "the keys (parse_script())"},
   {"repeat", "[start, every] frames of the pad's repeat"},
   {"fit", "the window fitted to the options"},
   {"x", "the window's column (cells)"},
   {"y", "its row"},
};

bool is_right(const std::string& name, const json::Value& value)
{
   constexpr size_t kRepeats = 2;

   if (name == "kind")
   {
      return value.text() != nullptr &&
             std::ranges::find(MenuPreview::kKinds, *value.text()) != MenuPreview::kKinds.end();
   }

   if (name == "items")
   {
      return value.array() != nullptr &&
             std::ranges::all_of(*value.array(), [](const json::Value& item) { return item.text() != nullptr; });
   }

   if (name == "cancel" || name == "fit")
   {
      return value.flag() != nullptr;
   }

   if (name == "script")
   {
      return value.text() != nullptr;
   }

   if (name == "repeat")
   {
      auto pair = asset_input::numbers(value, 0, INT_MAX);
      return pair && pair->size() == kRepeats;
   }

   return asset_input::is_number(value, 0, INT_MAX);
}

std::optional<int64_t> place(const json::Object& given, const char* key)
{
   const int64_t* number = given.get(key).integer();
   return number != nullptr ? std::optional(*number) : std::nullopt;
}

} // namespace

MenuPreview MenuPreview::of(const json::Object& style)
{
   constexpr int kDefaultColumns = 2;
   constexpr int kDefaultShown = 4;
   constexpr int kDefaultStart = 40;
   constexpr int kDefaultEvery = 5;
   static const json::Object kNone;
   static const std::vector<std::string> kNewItems = {"First", "Second", "Third", "Fourth", "Fifth", "Sixth",
                                                      "Seventh"};

   const json::Object* editor = style.child(box_style::kEditor);
   const json::Object* found = editor != nullptr ? editor->child(kPreview) : nullptr;
   const json::Object& given = found != nullptr ? *found : kNone;
   auto number = [&](const char* key, int missing) { return static_cast<int>(given.integer(key, missing)); };

   MenuPreview preview = {
      given.text_or("kind", kColumn), kNewItems, number("columns", kDefaultColumns), number("option_width", 0),
      number("shown", kDefaultShown), number("cursor", 0), true, given.text_or("script", "down down a"),
      kDefaultStart, kDefaultEvery, false, place(given, "x"), place(given, "y"),
   };

   if (const json::Array* items = given.array("items"))
   {
      preview.items.clear();
      std::ranges::transform(*items, std::back_inserter(preview.items), json::words);
   }

   if (const json::Array* pair = given.array("repeat"))
   {
      size_t at = 0;

      for (int* frames : {&preview.repeat_start, &preview.repeat_every})
      {
         const int64_t* said = at < pair->size() ? (*pair)[at].integer() : nullptr;
         *frames = said != nullptr ? static_cast<int>(*said) : *frames;
         at++;
      }
   }

   const bool* cancel = given.get("cancel").flag();
   const bool* fit = given.get("fit").flag();
   int64_t cells = static_cast<int64_t>(box_style::window(style, "width")) * box_style::window(style, "height");
   preview.can_cancel = cancel == nullptr || *cancel;
   preview.is_fitted = fit != nullptr ? *fit : cells <= 1;
   return preview;
}

void MenuPreview::set(Document& manifest, const std::string& key, const std::string& name, const json::Value& value)
{
   auto meaning = std::ranges::find_if(kMeanings, [&](const Meaning& known) { return name == known.name; });

   if (meaning == kMeanings.end())
   {
      std::vector<std::string> names;
      std::ranges::transform(kMeanings, std::back_inserter(names), &Meaning::name);
      throw DocumentError(message("a menu preview has no setting ", json::repr(name), " (", join(names, ", "), ")"));
   }

   if (!value.is_null() && !is_right(name, value))
   {
      throw DocumentError(message("menu preview ", name, " is ", meaning->text));
   }

   if (name == "script" && !value.is_null())
   {
      menu_keys::parse(*value.text(), MenuRun::kMostFrames);
   }

   json::Object& preview = box_styles::edit(manifest, key).child_or_new(box_style::kEditor).child_or_new(kPreview);

   if (value.is_null())
   {
      preview.remove(name);
   }
   else
   {
      preview.set(name, value);
   }
}

} // namespace jasper
