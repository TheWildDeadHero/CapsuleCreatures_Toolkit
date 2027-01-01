/// @file
/// See credits_panel.h.
#include "asset_panels/credits_panel.h"

#include <algorithm>

#include "assets/texts/page_text.h"
#include "assets/texts/screen_picture.h"
#include "files.h"
#include "text.h"
#include "unicode.h"

namespace jasper
{

namespace
{

constexpr int kZoom = 2;
constexpr float kListWidth = 34;
constexpr float kNamesHeight = 8;

/// The number of a page as the list shows it.
std::string number_text(size_t number)
{
   constexpr size_t kTwoDigits = 10;
   return message(number < kTwoDigits ? "0" : "", number);
}

} // namespace

CreditsPanel::CreditsPanel(AssetSession& session) : AssetPanel(session)
{
}

CreditsPanel::Pages CreditsPanel::pages() const
{
   return credits_text::pages_of(manifest(), prefix_);
}

void CreditsPanel::documents_changed()
{
   place_ = std::min(place_, std::max<size_t>(pages().size(), 1) - 1);
}

Node CreditsPanel::view()
{
   Pages all = pages();
   const credits_text::Page* shown = place_ < all.size() ? &all[place_] : nullptr;
   Node picture = shown == nullptr ? nodes::label("")
                     : nodes::picture(screen_picture::credits_page(session().page_font(), shown->heading, shown->names),
                                      kZoom).with({.key = "preview"});
   return nodes::split(true, {page_list(all).with({.width = kListWidth}), fields(shown).with({.fills = true}),
                              picture.with({.fills = true})}).with({.fills = true});
}

Node CreditsPanel::page_list(const Pages& all)
{
   std::vector<ListEntry> entries;
   bool has_pages = !all.empty();

   for (size_t i = 0; i < all.size(); i++)
   {
      const std::string& heading = all[i].heading;
      entries.push_back({message(i), message(number_text(i + 1), "  ", heading.empty() ? "(no heading)" : heading)});
   }

   return nodes::column({
      nodes::text("Key prefix", prefix_, [this](const std::string& text)
      {
         std::string given = capitals(trimmed(text));
         prefix_ = given.empty() ? credits_text::kPrefix : given;
         documents_changed();
         refresh();
      }),
      nodes::list(std::move(entries), message(place_), [this](const std::string& id)
      {
         place_ = place_of(id);
         refresh();
      }).with({.key = kPages, .fills = true}),
      nodes::row({
         nodes::button("Add page", [this, has_pages]
         {
            size_t at = has_pages ? place_ + 1 : 0;
            rearrange("Add credits page", [at](Pages& changed)
            {
               changed.insert(changed.begin() + static_cast<std::ptrdiff_t>(at), {"HEADING", "Name"});
            }, at);
         }),
         nodes::button("Remove", [this]
         {
            rearrange("Remove credits page", [this](Pages& changed)
            {
               changed.erase(changed.begin() + static_cast<std::ptrdiff_t>(place_));
            }, place_);
         }).with({.enabled = has_pages}),
         nodes::button("Up", [this] { move_page(-1); }).with({.enabled = has_pages}),
         nodes::button("Down", [this] { move_page(1); }).with({.enabled = has_pages}),
      }),
      nodes::row({
         nodes::button("Import .txt...", [this] { ask_import(); })
            .with({.tip = "Pages separated by blank lines; first line of each is the heading"}),
         nodes::button("Export .txt...", [this] { ask_export(); }),
      }),
   });
}

Node CreditsPanel::fields(const credits_text::Page* page)
{
   std::vector<std::string> messages;
   const CodePage& code_page = *session().page_font().page;

   auto add = [&](const std::string& part, const std::string& text, size_t rows)
   {
      for (const std::string& line : page_text::check(code_page, text, page_text::kScreenColumns, rows))
      {
         messages.push_back(message(part, ": ", line));
      }
   };

   if (page != nullptr)
   {
      add("heading", page->heading, 1);
      add("names", page->names, credits_text::kNamesRows);
   }

   bool is_error = std::ranges::any_of(messages, [](const std::string& line)
   {
      return line.find(page_text::kError) != std::string::npos;
   });
   std::string said = page == nullptr ? "No pages. Add one or import a text file."
                                      : messages.empty() ? "Fits." : join(messages, "\n");

   return nodes::column({
      nodes::text("Heading", page != nullptr ? page->heading : "", [this, at = place_](const std::string& text)
      {
         set_page(at, [&](credits_text::Page& changed) { changed.heading = text; });
      }).with({.key = message(kHeading, place_), .enabled = page != nullptr}),
      nodes::label("Names"),
      nodes::lines(page != nullptr ? page->names : "", [this, at = place_](const std::string& text)
      {
         set_page(at, [&](credits_text::Page& changed) { changed.names = text; });
      }).with({.key = message(kNames, place_), .enabled = page != nullptr, .height = kNamesHeight}),
      nodes::label(said, style_of(is_error)).with({.key = "checks"}),
      nodes::label("Page n is the text pair numbered n; the credits sequence decides how many pages it shows."),
   });
}

void CreditsPanel::set_page(size_t place, const std::function<void(credits_text::Page&)>& change)
{
   Pages all = pages();

   if (place < all.size())
   {
      credits_text::Page before = all[place];
      change(all[place]);

      if (all[place] != before)
      {
         edit_typed("Edit credits", [&] { credits_text::set_pages(manifest(), all, prefix_); });
      }
   }
}

void CreditsPanel::rearrange(const std::string& label, const std::function<void(Pages&)>& change, size_t next)
{
   Pages all = pages();
   change(all);

   if (edit(label, [&] { credits_text::set_pages(manifest(), all, prefix_); }))
   {
      place_ = next;
      documents_changed();
      refresh();
   }
}

void CreditsPanel::move_page(int delta)
{
   size_t next = place_ + static_cast<size_t>(delta);

   if (next < pages().size())
   {
      rearrange("Move credits page", [this, next](Pages& all) { std::swap(all[place_], all[next]); }, next);
   }
}

void CreditsPanel::ask_import()
{
   open_file({"Import credits", {"txt"}}, [this](const std::filesystem::path& file)
   {
      Pages read;

      if (attempt("Import credits", [&] { read = credits_text::parse(read_text_file(file)); }))
      {
         rearrange("Import credits", [&](Pages& all) { all = read; }, 0);
         say(message(read.size(), " pages imported"));
      }
   });
}

void CreditsPanel::ask_export()
{
   save_file({.title = "Export credits", .extensions = {"txt"}, .name = "credits.txt"},
             [this](const std::filesystem::path& file)
   {
      if (attempt("Export credits", [&] { write_text_file(file, credits_text::format(pages())); }))
      {
         say(message("Wrote ", file.string()));
      }
   });
}

} // namespace jasper
