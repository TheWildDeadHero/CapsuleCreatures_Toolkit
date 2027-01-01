/// @file
/// What the editor keeps to try a style's menu: its options and the keys pressed.
#pragma once

#include <array>
#include <optional>
#include <string>
#include <vector>

#include "documents/document.h"
#include "json/value.h"

namespace jasper
{

struct MenuPreview
{
   /// @name The kinds of menus
   ///@{
   static constexpr const char* kColumn = "column";
   static constexpr const char* kGrid = "grid";
   static constexpr const char* kList = "list";       ///< It scrolls.
   static constexpr const char* kYesNo = "yes_no";    ///< A question.
   static constexpr std::array<const char*, 4> kKinds = {kColumn, kGrid, kList, kYesNo};
   ///@}

   /// The options of a question without any.
   static constexpr std::array<const char*, 2> kAnswers = {"Yes", "No"};

   std::string kind;
   std::vector<std::string> items;   ///< The options' texts.
   int columns;                      ///< A grid's columns.
   int option_width;                 ///< Pixels per column of a grid; 0 fits them.
   int shown;                        ///< The rows of a list on show.
   int cursor;                       ///< The option under the cursor at first.
   bool can_cancel;                  ///< Whether a cancel key answers.
   std::string script;               ///< The keys pressed.
   int repeat_start;                 ///< Frames before the first repeat of a held key.
   int repeat_every;                 ///< Frames between repeats.
   bool is_fitted;                   ///< Whether the window takes the size of its options.
   std::optional<int64_t> x;         ///< The window's column, or nothing for the style's.
   std::optional<int64_t> y;         ///< The window's row, or nothing for the style's.

   /// Reads a style's.
   static MenuPreview of(const json::Object& style);

   /// Sets a setting of a style's; null leaves it out.
   static void set(Document& manifest, const std::string& key, const std::string& name, const json::Value& value);
};

} // namespace jasper
