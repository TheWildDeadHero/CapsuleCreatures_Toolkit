/// @file
/// See asset_panel.h.
#include "asset_panels/asset_panel.h"

#include "text.h"

namespace jasper
{

AssetPanel::AssetPanel(AssetSession& session) : session_(session)
{
}

void AssetPanel::documents_changed()
{
}

void AssetPanel::stop()
{
}

Document* AssetPanel::own_document()
{
   return nullptr;
}

std::vector<Panel*> AssetPanel::inner_panels()
{
   return inner_;
}

AssetSession& AssetPanel::session() const
{
   return session_;
}

Document& AssetPanel::manifest() const
{
   return session_.manifest();
}

bool AssetPanel::edit(const std::string& label, const std::function<void()>& change) const
{
   return edit_in(manifest(), label, change);
}

bool AssetPanel::edit_in(Document& document, const std::string& label, const std::function<void()>& change) const
{
   bool is_done = attempt(label, [&] { document.edit(label, change); });

   if (session_.on_edit)
   {
      session_.on_edit();
   }

   return is_done;
}

void AssetPanel::edit_typed(const std::string& label, const std::function<void()>& change) const
{
   attempt(label, [&] { manifest().edit_typed(label, change); });

   if (session_.on_edit)
   {
      session_.on_edit();
   }
}

void AssetPanel::ask_name(const std::string& title, const std::string& label, const std::string& start,
                          std::function<void(std::string)> then) const
{
   ask_text(title, label, start, [then = std::move(then)](const std::string& name)
   {
      if (!name.empty())
      {
         then(name);
      }
   });
}

void AssetPanel::adopt(Panel& panel)
{
   panel.on_change = [this] { refresh(); };
   panel.on_status = [this](const std::string& line) { say(line); };
   inner_.push_back(&panel);
}

ListEntry AssetPanel::entry_of(const std::string& key) const
{
   const AssetReport* report = session_.report_of(key);
   bool is_error = report != nullptr && report->error;
   return {.id = key, .text = key, .style = style_of(is_error), .tip = is_error ? *report->error : ""};
}

std::string AssetPanel::kept_choice(const std::vector<std::string>& keys, const std::string& chosen)
{
   return contains(keys, chosen) ? chosen : keys.empty() ? std::string() : keys.front();
}

Node AssetPanel::number_or_none(const std::string& label, std::optional<int64_t> value, int64_t least, int64_t most,
                                const std::string& tip, const std::string& left_out,
                                std::function<void(std::optional<int64_t>)> commit) const
{
   std::string range = message(least, " to ", most, "; empty: ", left_out);

   return nodes::text(label, value ? std::to_string(*value) : "",
                      [this, label, least, most, range, value, commit = std::move(commit)](const std::string& text)
   {
      std::optional<int64_t> number = written_number(trimmed(text));

      if (!trimmed(text).empty() && (!number || *number < least || *number > most))
      {
         refresh();
         say(message(label, ": ", range));
      }
      else if (number != value)
      {
         commit(number);
      }
   }).with({.tip = tip.empty() ? range : message(tip, " (", range, ")")});
}

TextStyle AssetPanel::style_of(bool is_error)
{
   return is_error ? TextStyle::Error : TextStyle::Normal;
}

size_t place_of(const std::string& id)
{
   constexpr int kDecimal = 10;
   return static_cast<size_t>(whole_number(id, kDecimal).value_or(0));
}

} // namespace jasper
