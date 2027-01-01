/// @file
/// What can stand in braces in a game's texts: controls, placeholders, terms and named characters.
#pragma once

#include <filesystem>
#include <functional>
#include <optional>
#include <set>
#include <string>
#include <vector>

#include "assets/texts/game_writing.h"
#include "panels/node.h"

namespace jasper
{

/// A control code as it is written in a text.
struct MarkupControl
{
   std::string name;
   int code;                  ///< Its byte.
   std::vector<int> widths;   ///< The bytes of each argument.
   std::string description;   ///< What it does.

   /// The control with zeros as arguments.
   std::string markup() const;
};

class TextNames
{
public:
   /// Finds what a game has. The engine's header tells what each control does.
   TextNames(const GameWriting& writing, const std::filesystem::path& engine);

   /// Every control, those with a code of their own first.
   const std::vector<MarkupControl>& controls() const;

   /// Every name, as it stands in braces.
   std::vector<std::string> names() const;

   /// What to color in a text.
   std::vector<CodeNode::Span> spans(const std::string& text) const;

   /// What a name in braces means, or nothing.
   /// @param name  the name without its braces
   std::optional<std::string> help(const std::string& name) const;

   /// A menu of everything, to put into a text.
   std::vector<MenuEntry> menu(const std::function<void(const std::string&)>& insert) const;

private:
   std::vector<MarkupControl> controls_;
   std::vector<std::string> fields_;
   std::vector<std::string> terms_;    ///< With the sign in front.
   std::vector<std::string> glyphs_;   ///< With the sign in front.
   std::set<std::string> references_;
   std::set<std::string> commands_;
};

} // namespace jasper
