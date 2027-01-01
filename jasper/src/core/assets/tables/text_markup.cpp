/// @file
/// See text_markup.h.
#include "assets/tables/text_markup.h"

#include <algorithm>
#include <map>
#include <regex>

#include "errors.h"
#include "files.h"
#include "game_text/text_format.h"
#include "text.h"

namespace jasper
{

namespace
{

/// @name What stands before a term's and a named character's name
///@{
constexpr const char* kTermSign = "@";
constexpr const char* kGlyphSign = "#";
///@}

/// What the controls of one code do; the engine's header lists only the others.
const std::map<std::string, std::string> kSimpleDescriptions = {
   {"prompt", "wait for a button, then go on"},
   {"page", "wait for a button, then a new page"},
};

/// What the engine's header says of each control, by code.
std::map<int, std::string> read_descriptions(const std::filesystem::path& engine)
{
   constexpr const char* kHeader = "include/capsule/text/encode.h";
   constexpr const char* kListStart = "enum class Control";
   constexpr const char* kListEnd = "};";
   constexpr int kHexadecimal = 16;
   constexpr size_t kTextGroup = 2;
   static const std::regex kLine(R"(^\s*\w+,\s*///<\s*([0-9A-Fa-f]{2})\b[^:]*:\s*(.*?)\s*$)");
   std::map<int, std::string> found;
   std::vector<std::string> lines;

   try
   {
      lines = lines_of(read_text_file(engine / kHeader));
   }
   catch (const FileError&)
   {
      return found;
   }

   auto start = std::ranges::find_if(lines, [](const std::string& line)
   {
      return line.find(kListStart) != std::string::npos;
   });

   for (auto line = start; line != lines.end() && !trimmed(*line).starts_with(kListEnd); ++line)
   {
      std::smatch match;

      if (std::regex_match(*line, match, kLine))
      {
         std::string text = match.str(kTextGroup);
         text.erase(text.find_last_not_of('.') + 1);
         found[static_cast<int>(whole_number(match.str(1), kHexadecimal).value_or(0))] = text;
      }
   }

   return found;
}

std::vector<MarkupControl> read_controls(const std::filesystem::path& engine)
{
   std::vector<MarkupControl> controls;
   std::map<int, std::string> descriptions = read_descriptions(engine);

   for (const auto& [name, code] : text_format::simple_controls())
   {
      controls.push_back({name, code, {}, kSimpleDescriptions.at(name)});
   }

   auto others = static_cast<ptrdiff_t>(controls.size());

   for (const auto& [name, control] : text_format::control_codes())
   {
      controls.push_back({name, control.code, control.widths, descriptions[control.code]});
   }

   std::ranges::sort(controls.begin(), controls.begin() + others, {}, &MarkupControl::code);
   std::ranges::sort(controls.begin() + others, controls.end(), {}, &MarkupControl::code);
   return controls;
}

std::vector<std::string> with_sign(const char* sign, std::vector<std::string> names)
{
   std::ranges::for_each(names, [&](std::string& name) { name.insert(0, sign); });
   return names;
}

/// The names of placeholders in the order the game declares them, which their arguments follow.
std::vector<std::string> in_order(const text_format::Arguments& placeholders)
{
   std::vector<std::string> names;
   std::ranges::transform(placeholders, std::back_inserter(names), [](const auto& entry) { return entry.first; });
   std::ranges::sort(names, {}, [&](const std::string& name) { return placeholders.at(name); });
   return names;
}

} // namespace

std::string MarkupControl::markup() const
{
   std::vector<std::string> zeros(widths.size(), "0");
   return zeros.empty() ? "{" + name + "}" : message("{", name, ":", join(zeros, ","), "}");
}

TextNames::TextNames(const GameWriting& writing, const std::filesystem::path& engine) :
   controls_(read_controls(engine))
{
   if (const FieldText* field = writing.field())
   {
      fields_ = in_order(field->placeholders);
      terms_ = with_sign(kTermSign, field->terms.keys());
   }

   std::vector<std::string> glyphs;
   std::ranges::transform(writing.page().named_glyphs(), std::back_inserter(glyphs),
                          [](const auto& glyph) { return glyph.first; });
   glyphs_ = with_sign(kGlyphSign, std::move(glyphs));

   references_.insert(fields_.begin(), fields_.end());
   references_.insert(terms_.begin(), terms_.end());
   commands_.insert(glyphs_.begin(), glyphs_.end());
   std::ranges::transform(controls_, std::inserter(commands_, commands_.end()), &MarkupControl::name);
}

const std::vector<MarkupControl>& TextNames::controls() const
{
   return controls_;
}

std::vector<std::string> TextNames::names() const
{
   std::vector<std::string> all;
   std::ranges::transform(controls_, std::back_inserter(all), &MarkupControl::name);

   for (const std::vector<std::string>* more : {&fields_, &terms_, &glyphs_})
   {
      all.insert(all.end(), more->begin(), more->end());
   }

   return all;
}

std::vector<CodeNode::Span> TextNames::spans(const std::string& text) const
{
   std::vector<CodeNode::Span> found;

   for (size_t start = text.find('{'); start != std::string::npos; start = text.find('{', start + 1))
   {
      size_t end = text.find_first_of("{}", start + 1);

      if (end == std::string::npos || text[end] == '{')
      {
         continue;
      }

      std::string inner = text.substr(start + 1, end - start - 1);
      std::string name = split_once(inner, ':').first;
      CodeNode::SpanKind kind = references_.contains(inner) || references_.contains(name)
                                   ? CodeNode::SpanKind::Reference
                                : commands_.contains(name) || commands_.contains(inner) ? CodeNode::SpanKind::Keyword
                                                                                        : CodeNode::SpanKind::Error;
      found.push_back({start, end + 1 - start, kind});
   }

   return found;
}

std::optional<std::string> TextNames::help(const std::string& name) const
{
   auto control = std::ranges::find(controls_, split_once(name, ':').first, &MarkupControl::name);
   return control != controls_.end() ? std::optional(control->description) : std::nullopt;
}

std::vector<MenuEntry> TextNames::menu(const std::function<void(const std::string&)>& insert) const
{
   auto entry_for = [&](const std::string& shown, const std::string& markup)
   {
      return MenuEntry{shown, [insert, markup] { insert(markup); }};
   };

   MenuEntry controls = {"Controls", {}};

   for (const MarkupControl& control : controls_)
   {
      std::vector<std::string> widths;
      std::ranges::transform(control.widths, std::back_inserter(widths), [](int w) { return message(w, " B"); });
      std::string sizes = widths.empty() ? "" : message("  (", join(widths, ", "), ")");
      controls.entries.push_back(entry_for(message(control.markup(), "    ", control.description, sizes),
                                           control.markup()));
   }

   std::vector<MenuEntry> entries = {std::move(controls)};
   const std::pair<const char*, const std::vector<std::string>*> lists[] = {
      {"Placeholders", &fields_}, {"Terms", &terms_}, {"Named glyphs", &glyphs_}};

   for (const auto& [title, names] : lists)
   {
      MenuEntry list = {title, {}};
      std::ranges::transform(*names, std::back_inserter(list.entries), [&](const std::string& name)
      {
         return entry_for("{" + name + "}", "{" + name + "}");
      });
      entries.push_back(std::move(list));
   }

   std::erase_if(entries, [](const MenuEntry& entry) { return entry.entries.empty(); });
   return entries;
}

} // namespace jasper
