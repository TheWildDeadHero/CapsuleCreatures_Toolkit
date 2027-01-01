/// @file
/// See placeholders_panel.h.
#include "pages/placeholders_panel.h"

#include <algorithm>

#include "json/json_text.h"
#include "pages/scripts_page.h"
#include "text.h"

namespace jasper
{

namespace
{

using placeholder_edits::Kind;

/// The columns of the placeholders that can be changed.
enum Column : int
{
   kName,
   kKind,
   kValue,
   kExtra,
};

/// The columns of the terms that can be changed.
enum TermColumn : int
{
   kWord = 1,
   kPlural,
};

std::string shown(const json::Value& value)
{
   return value.is_null() ? "" : json::words(value);
}

std::string shown(const json::Object& extra)
{
   std::vector<std::string> parts;

   for (const auto& [key, value] : extra)
   {
      parts.push_back(message(key, " ", shown(value)));
   }

   return join(parts, ", ");
}

/// What was typed as a value: a number where it is one.
json::Value value_of(const std::string& text)
{
   std::optional<int64_t> number = written_number(text);
   return number ? json::Value(*number) : json::Value(text);
}

/// The extra keys as typed: "slot 1", "form many", or only the value.
json::Object extra_of(const std::string& text, Kind kind)
{
   const char* usual = ScriptPlaceholders::extra_key(kind);
   json::Object extra;

   for (const std::string& part : split(text, ','))
   {
      std::string words = trimmed(part);
      size_t blank = words.find_last_of(' ');

      if (words.empty())
      {
         continue;
      }

      std::string key = blank != std::string::npos ? split_once(words, ' ').first : usual != nullptr ? usual : "";
      extra.set(key, value_of(words.substr(blank != std::string::npos ? blank + 1 : 0)));
   }

   return extra;
}

std::optional<Kind> kind_named(const std::string& name)
{
   auto found = std::ranges::find(ScriptPlaceholders::kKinds, name);
   return found != ScriptPlaceholders::kKinds.end()
             ? std::optional(static_cast<Kind>(found - ScriptPlaceholders::kKinds.begin()))
             : std::nullopt;
}

/// Where a row with a name is, or -1.
template <typename Row>
int place_of(const std::vector<Row>& rows, std::string Row::*name, const std::string& wanted)
{
   auto found = std::ranges::find(rows, wanted, name);
   return found != rows.end() ? static_cast<int>(found - rows.begin()) : -1;
}

} // namespace

PlaceholdersPanel::PlaceholdersPanel(ScriptsPage& page) : page_(page)
{
}

Node PlaceholdersPanel::view()
{
   if (page_.project() == nullptr)
   {
      return nodes::column({});
   }

   const ScriptProject& project = *page_.project();
   const ScriptSurroundings& surroundings = *page_.surroundings();
   std::vector<Row> rows = placeholder_edits::rows(project, surroundings);
   std::vector<TermRow> terms = placeholder_edits::term_rows(project, surroundings.language());
   std::optional<std::string> problem = placeholder_edits::problem(project, surroundings);
   std::string summary = message(rows.size(), " placeholder(s), ", terms.size(), " term(s)");

   return nodes::column({
      nodes::check("Field texts are markup ({name}, {prompt}, {@term})", placeholder_edits::has_markup(project),
                   [this](bool is_on)
      {
         page_.change("Markup", [&](ScriptProject& changed, const ScriptSurroundings&)
         {
            placeholder_edits::set_markup(changed, is_on);
         });
      }),
      placeholder_table(rows).with({.key = kPlaceholders, .fills = true}),
      placeholder_buttons(),
      nodes::label("Terms: fixed words for {@concept} and for placeholders bound to them"),
      term_table(terms).with({.key = kTerms, .fills = true}),
      term_buttons(),
      nodes::label(problem.value_or(summary), problem ? TextStyle::Error : TextStyle::Muted),
   });
}

// -- placeholders -----------------------------------------------------------------------------------------------------

Node PlaceholdersPanel::placeholder_buttons()
{
   bool has_picked = !picked_.empty();

   return nodes::row({
      nodes::button("Add...", [this] { add(); }).with({.tip = "Declare a placeholder for a name"}),
      nodes::button("Remove", [this] { remove(); })
         .with({.tip = "Remove the picked one; no text may use it", .enabled = has_picked}),
      nodes::button("Up", [this] { move(-1); }).with({.enabled = has_picked}),
      nodes::button("Down", [this] { move(1); }).with({.enabled = has_picked}),
   });
}

Node PlaceholdersPanel::placeholder_table(const std::vector<Row>& rows)
{
   std::vector<std::string> kinds(ScriptPlaceholders::kKinds.begin(), ScriptPlaceholders::kKinds.end());
   TableNode table = {.columns = {{.title = "Placeholder", .is_text = true}, {.title = "Bound to", .options = kinds},
                                  {.title = "Value", .is_text = true}, {.title = "Form / slot", .is_text = true},
                                  {.title = "Prints (cells)"}, {.title = "Uses"}},
                      .rows = {}, .select = {}, .activate = {}, .commit = {}};

   for (const Row& row : rows)
   {
      std::string kind = row.kind ? kinds[static_cast<size_t>(*row.kind)] : "";
      std::string cells = row.cells ? message(*row.cells) : "";
      table.rows.push_back({{row.name}, {kind}, {shown(row.value)}, {shown(row.extra)}, {cells}, {message(row.uses)}});
   }

   table.selected = place_of(rows, &Row::name, picked_);
   table.select = [this, rows](int row)
   {
      picked_ = row >= 0 ? rows.at(static_cast<size_t>(row)).name : "";
      refresh();
   };
   table.commit = [this, rows](int row, int column, const std::string& text)
   {
      commit(rows.at(static_cast<size_t>(row)), column, text);
   };
   return Node{std::move(table)};
}

void PlaceholdersPanel::commit(const Row& row, int column, const std::string& text)
{
   if (column == Column::kName)
   {
      bool is_renamed = text != row.name &&
                        page_.change("Rename placeholder", [&](ScriptProject& project,
                                                               const ScriptSurroundings& surroundings)
      {
         placeholder_edits::rename(project, row.name, text, surroundings);
      });

      picked_ = is_renamed ? trimmed(text) : picked_;
      refresh();
      return;
   }

   std::optional<Kind> kind = column == Column::kKind ? kind_named(text) : row.kind;

   if (!kind)
   {
      return;
   }

   std::string typed = trimmed(column == Column::kValue ? text : shown(row.value));
   json::Value value = *kind == Kind::Name ? value_of(typed) : json::Value(typed);

   // Another kind has other extra keys, so they go.
   json::Object extra = column == Column::kExtra  ? extra_of(text, *kind)
                        : column == Column::kKind ? json::Object()
                                                  : row.extra;

   page_.change("Placeholder", [&](ScriptProject& project, const ScriptSurroundings& surroundings)
   {
      placeholder_edits::bind(project, row.name, *kind, value, extra, surroundings);
   });
}

void PlaceholdersPanel::add()
{
   ask_text("Add placeholder", "Name (lower case):", "", [this](const std::string& name)
   {
      page_.change("Add placeholder", [&](ScriptProject& project, const ScriptSurroundings& surroundings)
      {
         placeholder_edits::add(project, name, surroundings);
      });
   });
}

void PlaceholdersPanel::remove()
{
   page_.change("Remove placeholder", [&](ScriptProject& project, const ScriptSurroundings& surroundings)
   {
      placeholder_edits::remove(project, picked_, surroundings.language());
      picked_.clear();
   });
}

void PlaceholdersPanel::move(int step)
{
   page_.change("Move placeholder", [&](ScriptProject& project, const ScriptSurroundings&)
   {
      placeholder_edits::move(project, picked_, step);
   });
}

// -- terms ------------------------------------------------------------------------------------------------------------

Node PlaceholdersPanel::term_buttons()
{
   return nodes::row({
      nodes::button("Add term...", [this] { add_term(); }),
      nodes::button("Remove term", [this] { remove_term(); })
         .with({.tip = "Remove the picked term; nothing may use it", .enabled = !picked_term_.empty()}),
   });
}

Node PlaceholdersPanel::term_table(const std::vector<TermRow>& rows)
{
   TableNode table = {.columns = {{.title = "Concept"}, {.title = "Word", .is_text = true},
                                  {.title = "Plural", .is_text = true}, {.title = "Bound by"}, {.title = "Uses"}},
                      .rows = {}, .select = {}, .activate = {}, .commit = {}};

   for (const TermRow& row : rows)
   {
      std::vector<std::string> bindings;

      for (const std::string& name : row.bindings)
      {
         bindings.push_back("{" + name + "}");
      }

      table.rows.push_back({{row.concept_name}, {row.word}, {row.plural}, {join(bindings, ", ")},
                            {message(row.uses)}});
   }

   table.selected = place_of(rows, &TermRow::concept_name, picked_term_);
   table.select = [this, rows](int row)
   {
      picked_term_ = row >= 0 ? rows.at(static_cast<size_t>(row)).concept_name : "";
      refresh();
   };
   table.commit = [this, rows](int index, int column, const std::string& text)
   {
      const TermRow& row = rows.at(static_cast<size_t>(index));
      set_term(row.concept_name, column == TermColumn::kWord ? text : row.word,
               trimmed(column == TermColumn::kPlural ? text : row.plural));
   };
   return Node{std::move(table)};
}

void PlaceholdersPanel::set_term(const std::string& concept_name, const std::string& word, const std::string& plural)
{
   page_.change("Term", [&](ScriptProject& project, const ScriptSurroundings& surroundings)
   {
      placeholder_edits::set_term(project, concept_name, word, plural, surroundings);
   });
}

void PlaceholdersPanel::add_term()
{
   ask_text("Add term", "Concept (lower case):", "", [this](const std::string& concept_name)
   {
      ask_text("Add term", message("Word for ", concept_name, ":"), "", [this, concept_name](const std::string& word)
      {
         set_term(concept_name, word, "");
      });
   });
}

void PlaceholdersPanel::remove_term()
{
   page_.change("Remove term", [&](ScriptProject& project, const ScriptSurroundings& surroundings)
   {
      placeholder_edits::remove_term(project, picked_term_, surroundings.language());
      picked_term_.clear();
   });
}

} // namespace jasper
