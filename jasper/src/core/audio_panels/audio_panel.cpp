/// @file
/// See audio_panel.h.
#include "audio_panels/audio_panel.h"

#include <utility>

#include "audio/sound_table.h"
#include "collections.h"
#include "errors.h"
#include "json/json_text.h"
#include "pages/audio_page.h"

namespace jasper
{

AudioPanel::AudioPanel(AudioPage& page, std::string id, std::string title) :
   page_(page), id_(std::move(id)), title_(std::move(title))
{
}

const std::string& AudioPanel::id() const
{
   return id_;
}

const std::string& AudioPanel::title() const
{
   return title_;
}

Node AudioPanel::view()
{
   if (page_.document() == nullptr)
   {
      return nodes::column({});
   }

   try
   {
      return content();
   }
   catch (const StudioError& e)
   {
      // A manifest written by hand can hold something the panel can't show.
      return nodes::label(e.what(), TextStyle::Error);
   }
}

std::vector<Panel*> AudioPanel::inner_panels()
{
   return inner_;
}

void AudioPanel::manifest_opened()
{
   for (RenderBar* bar : bars_)
   {
      bar->forget();
   }
}

void AudioPanel::stop()
{
   for (RenderBar* bar : bars_)
   {
      bar->stop();
   }
}

Document& AudioPanel::document() const
{
   if (page_.document() == nullptr)
   {
      throw DocumentError("no audio manifest is open");
   }

   return *page_.document();
}

std::vector<std::string> AudioPanel::players() const
{
   return mapped(audio::sound_table::players(document()),
                 [](const json::Object* player) { return json::words(player->get("name")); });
}

void AudioPanel::adopt(Panel& panel)
{
   panel.on_change = [this] { refresh(); };
   panel.on_status = [this](const std::string& line) { say(line); };
   inner_.push_back(&panel);
}

void AudioPanel::adopt(RenderBar& bar)
{
   adopt(static_cast<Panel&>(bar));
   bars_.push_back(&bar);
}

void AudioPanel::put(const json::Value& now, const json::Value& value, const std::function<void()>& change) const
{
   if (now != value)
   {
      try_change(change);
   }
}

bool AudioPanel::try_change(const std::function<void()>& change) const
{
   return attempt(title_, change);
}

void AudioPanel::change(const std::function<void()>& set) const
{
   set();
   refresh();
}

void AudioPanel::try_render(RenderBar& bar, const std::function<void()>& start)
{
   try
   {
      start();
   }
   catch (const StudioError& e)
   {
      bar.tell_below(e.what());
   }
}

Node AudioPanel::names(const std::string& key, const std::vector<std::string>& found,
                       const std::optional<std::string>& selected, std::function<void(const std::string&)> select)
{
   std::vector<ListEntry> entries = mapped(found, [](const std::string& name)
   {
      return ListEntry{.id = name, .text = name};
   });
   return nodes::list(std::move(entries), selected.value_or(""), std::move(select)).with({.key = key, .fills = true});
}

std::optional<std::string> AudioPanel::kept_or_first(const std::vector<std::string>& known,
                                                     const std::optional<std::string>& chosen)
{
   return chosen && contains(known, *chosen) ? chosen : known.empty() ? std::nullopt : std::optional(known.front());
}

Node AudioPanel::report(const std::string& key, const std::string& text)
{
   CodeNode code;
   code.text = text;
   code.is_read_only = true;
   code.has_line_numbers = false;
   return Node{std::move(code)}.with({.key = key, .fills = true});
}

Node AudioPanel::table(const std::string& key, const std::vector<std::string>& titles,
                       const std::vector<std::vector<std::string>>& rows)
{
   return nodes::table(titles, rows).with({.key = key, .fills = true});
}

} // namespace jasper
