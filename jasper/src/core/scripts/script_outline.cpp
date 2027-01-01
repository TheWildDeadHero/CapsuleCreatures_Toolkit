/// @file
/// See script_outline.h.
#include "scripts/script_outline.h"

#include <algorithm>
#include <tuple>

#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr std::string_view kArrow = "->";

/// A trigger in short: its kind, its condition as the source has it, and its script.
std::string shown_trigger(const ScriptNode& entry, const std::vector<std::string>& lines)
{
   std::string kind = entry.text_or("kind", "");
   int64_t number = entry.integer("line", 0);
   std::string condition;

   if (!entry.get("cond").is_null() && number > 0 && static_cast<size_t>(number) <= lines.size())
   {
      const std::string& line = lines[static_cast<size_t>(number) - 1];
      size_t start = line.find(kind);
      size_t end = start != std::string::npos ? line.find(kArrow, start + kind.size()) : start;

      if (end != std::string::npos)
      {
         start += kind.size();
         condition = " " + trimmed(line.substr(start, end - start));
      }
   }

   return message(kind, condition, " ", kArrow, " ", entry.text_or("script", ""));
}

std::string shown_variable(const std::string&, const ScriptNode& node)
{
   std::string range = node.get("lo").is_null() ? ""
                                                : message(" ", json::words(node.get("lo")), "..",
                                                          json::words(node.get("hi")));
   return message(node.text_or("type", ""), " ", node.text_or("lifetime", ""), range);
}

std::string shown_native(const std::string&, const ScriptNode& node)
{
   return message("(", join(node.texts("params"), ", "), ")", node.get("returns").is_truthy() ? " -> value" : "",
                  node.get("waits").is_truthy() ? " waits" : "");
}

/// How many entries a list of a node has.
size_t count_of(const ScriptNode& node, const char* key)
{
   const json::Array* list = node.array(key);
   return list != nullptr ? list->size() : 0;
}

} // namespace

ScriptOutline::ScriptOutline(const ScriptCompiler& made, const Texts& sources)
{
   add(Kind::Script, made.scripts(), [](const std::string&, const ScriptNode&) { return ""; });
   add(Kind::Flag, made.flags(),
       [](const std::string&, const ScriptNode& node) { return node.text_or("lifetime", ""); });
   add(Kind::Variable, made.variables(), shown_variable);
   add(Kind::Constant, made.constants(), [](const std::string&, const ScriptNode& node)
   {
      return json::words(node.get("value"));
   });
   add(Kind::Native, made.natives(), shown_native);
   add(Kind::Map, made.maps(), [&](const std::string&, const ScriptNode& node)
   {
      auto source = sources.find(node.text_or("file", ""));
      std::vector<std::string> lines = split(source != sources.end() ? source->second : "", '\n');
      std::vector<std::string> triggers;

      for (const json::Object* entry : node.objects("entries"))
      {
         triggers.push_back(shown_trigger(*entry, lines));
      }

      return join(triggers, ", ");
   });
   add(Kind::Movement, made.movements(), [](const std::string&, const ScriptNode& node)
   {
      return message(count_of(node, "steps"), " steps");
   });
   add(Kind::Mart, made.marts(), [](const std::string&, const ScriptNode& node)
   {
      return message(count_of(node, "items"), " items");
   });

   std::vector<std::string> steps = made.route_steps().names();
   add(Kind::Step, made.route_steps(), [&](const std::string& name, const ScriptNode&)
   {
      return message("id ", index_of(steps, name));
   });
}

void ScriptOutline::add(Kind kind, const ScriptCompiler::Declarations& found, const Detail& detail)
{
   std::vector<Item>& items = items_[static_cast<size_t>(kind)];

   for (const auto& [name, node] : found)
   {
      items.push_back({name, node.text_or("file", ""), static_cast<int>(node.integer("line", 0)), detail(name, node)});
   }

   // Equal places keep the order they were declared in.
   std::ranges::stable_sort(items, [](const Item& a, const Item& b)
   {
      return std::tie(a.file, a.line) < std::tie(b.file, b.line);
   });
}

const std::vector<ScriptOutline::Item>& ScriptOutline::items(Kind kind) const
{
   return items_[static_cast<size_t>(kind)];
}

std::vector<std::string> ScriptOutline::names(Kind kind) const
{
   std::vector<std::string> names;
   std::ranges::transform(items(kind), std::back_inserter(names), &Item::name);
   return names;
}

std::optional<std::pair<ScriptOutline::Kind, ScriptOutline::Item>> ScriptOutline::find(const std::string& name) const
{
   for (size_t kind = 0; kind < items_.size(); kind++)
   {
      auto found = std::ranges::find(items_[kind], name, &Item::name);

      if (found != items_[kind].end())
      {
         return std::pair(static_cast<Kind>(kind), *found);
      }
   }

   return std::nullopt;
}

} // namespace jasper
