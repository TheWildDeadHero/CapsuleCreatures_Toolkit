/// @file
/// See sound_panel.h.
#include "audio_panels/sound_panel.h"

#include <algorithm>

#include "audio/audio_entries.h"
#include "audio/playback/listening.h"
#include "audio/voice_fields.h"
#include "battle_panels/fields.h"
#include "collections.h"
#include "compilers/audio/audio_rules.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

using namespace audio;
namespace fields = battle_edits::views::fields;

namespace
{

/// @name The tabs
///@{
constexpr const char* kTable = "table";
constexpr const char* kPair = "pair";
constexpr const char* kClips = "clips";
///@}

/// The columns of the players' table.
enum PlayerColumn
{
   kNameColumn,
   kTracksColumn,
   kCheckColumn,
};

constexpr const char* kEmptySong = "(none: the empty song)";
constexpr int kLongestDelay = 600;
constexpr int kMostFrames = 3600;
constexpr float kClipFieldsWidth = 30;
constexpr float kPlayersWidth = 48;

} // namespace

SoundPanel::SoundPanel(AudioPage& page) :
   AudioPanel(page, "sounds", "Sound effects"),
   chart_("Preview two sounds"),
   bar_({.name = "sound", .action = "Play sound", .plays_at_once = true, .render = [this] { play_sound(); },
         .extra = [this]
         {
            return nodes::check("Whole saved table", plays_saved_, keeps(plays_saved_))
               .with({.tip = "Play from the table as saved and as the game's build compiles it (every number), instead "
                             "of the editor's current data"});
         }}),
   clip_bar_({.name = "clip", .action = "Play clip", .plays_at_once = true, .render = [this] { play_clip(); }}),
   pair_bar_({.name = "sounds", .action = "Preview", .has_options = false, .render = [this] { play_pair(); }}),
   tab_(kTable)
{
   adopt(bar_);
   adopt(clip_bar_);
   adopt(pair_bar_);
   adopt(chart_);
}

const RenderBar& SoundPanel::bar() const
{
   return bar_;
}

const RenderBar& SoundPanel::clip_bar() const
{
   return clip_bar_;
}

const RenderBar& SoundPanel::pair_bar() const
{
   return pair_bar_;
}

void SoundPanel::manifest_opened()
{
   AudioPanel::manifest_opened();
   chart_.show(std::shared_ptr<const SoundPair>());
   outcome_.clear();
   entry_of_.reset();
   select(0);
}

void SoundPanel::select(int number)
{
   chosen_ = number;
   first_ = number;
   refresh();
}

Node SoundPanel::content()
{
   std::vector<TabsNode::Tab> tabs = {{kTable, "Song table and players"}, {kPair, "Two sounds at once"},
                                      {kClips, "Clips"}};
   return nodes::tabs(std::move(tabs), tab_, shown_view(), [this](const std::string& tab)
   {
      stop();
      tab_ = tab;
      refresh();
   }).with({.fills = true});
}

Node SoundPanel::shown_view()
{
   return tab_ == kPair ? pair_view() : tab_ == kClips ? clip_view() : table_view();
}

// -- the table --------------------------------------------------------------------------------------------------------

Node SoundPanel::table_view()
{
   std::vector<SoundRow> rows = sound_table::sounds(document());
   chosen_ = std::clamp(chosen_, 0, std::max(count_of(rows) - 1, 0));
   read_entry(rows);
   return nodes::split(true, {
      nodes::group("Song table (double-click a sound to play it on its player)",
                   nodes::column({sound_table_view(rows), entry_fields(rows),
                                  nodes::embedded(bar_).with({.key = "bar"})}).with({.fills = true}))
         .with({.fills = true}),
      nodes::group("Players and mixer", player_view(rows)).with({.width = kPlayersWidth}),
   }).with({.fills = true});
}

Node SoundPanel::sound_table_view(const std::vector<SoundRow>& rows)
{
   Node shown = nodes::table({"Sound", "Song", "Player", "Name", "Priority", "Start check"},
                             mapped(rows, [](const SoundRow& row)
   {
      return std::vector<std::string>{to_text(row.number), row.song.value_or("(none)"), row.player,
                                      row.name.value_or(""), to_text(row.priority), row.start_check ? "yes" : "no"};
   }));
   TableNode& table = std::get<TableNode>(shown.kind);
   table.selected = rows.empty() ? -1 : chosen_;
   table.select = [this](int row)
   {
      if (row >= 0 && row != chosen_)
      {
         select(row);
      }
   };
   table.activate = [this](int row)
   {
      select(row);
      play_sound();
   };
   return shown.with({.key = "sounds", .fills = true});
}

Node SoundPanel::entry_fields(const std::vector<SoundRow>& rows)
{
   std::vector<std::string> songs = {kEmptySong};
   append(songs, audio_entries::keys(document(), "song"));
   bool has_sounds = !rows.empty();
   return fields::row({
      fields::choice("Song", songs, song_.value_or(kEmptySong), [this](const std::string& key)
      {
         song_ = key == kEmptySong ? std::nullopt : std::optional(key);
         refresh();
      }),
      fields::choice("Player", players(), player_, keeps(player_)),
      nodes::text("Name", name_, keeps(name_)).with({.tip = "Optional sound:NAME", .width = kNameWidth}),
      nodes::button("Apply", [this] { apply(); }).with({.tip = "Write the entry", .enabled = has_sounds}),
      nodes::button("Add sound", [this] { add_sound(); })
         .with({.tip = "Append an entry with this song and player"}),
      nodes::button("Remove last", [this]
      {
         try_change([&] { sound_table::remove(document(), sound_table::count(document()) - 1); });
      }).with({.enabled = has_sounds}),
   });
}

void SoundPanel::read_entry(const std::vector<SoundRow>& rows)
{
   std::pair<int, int> wanted = {chosen_, document().revision()};

   if (rows.empty())
   {
      player_ = kept_or_first(players(), player_).value_or("");
   }
   else if (entry_of_ != wanted)
   {
      const SoundRow& row = at(rows, chosen_);
      song_ = row.song;
      player_ = row.player;
      name_ = row.name.value_or("");
   }

   entry_of_ = wanted;
}

MaybeName SoundPanel::typed_name() const
{
   std::string name = trimmed(name_);
   return name.empty() ? std::nullopt : std::optional(name);
}

void SoundPanel::apply()
{
   try_change([&] { sound_table::set(document(), chosen_, song_, player_, typed_name()); });
}

void SoundPanel::add_sound()
{
   try_change([&] { select(sound_table::add(document(), song_, player_, typed_name())); });
}

Node SoundPanel::player_view(const std::vector<SoundRow>& rows)
{
   TableNode table;
   table.columns = {{.title = "Player", .is_text = true}, {.title = "Tracks", .is_text = true},
                    {.title = "Start check"}, {.title = "Sounds"}};
   std::vector<const json::Object*> known = sound_table::players(document());

   for (int i = 0; i < count_of(known); i++)
   {
      const json::Object& player = *at(known, i);
      table.rows.push_back({{.text = json::words(player.get("name"))}, {.text = json::words(player.get("tracks"))},
                            {.text = "", .ticked = player.get("start_check").is_truthy()},
                            {.text = to_text(std::ranges::count(rows, i, &SoundRow::player_index))}});
   }

   table.commit = [this](int row, int column, const std::string& text)
   {
      if (column == kNameColumn)
      {
         change_player(row, {.name = trimmed(text)});
      }
      else if (std::optional<int64_t> tracks = fields::typed(text))
      {
         change_player(row, {.tracks = static_cast<int>(*tracks)});
      }
      else
      {
         refresh();
      }
   };
   table.tick = [this](int row, int, bool is_on) { change_player(row, {.start_check = is_on}); };
   return nodes::column({
      Node{std::move(table)}.with({.key = "players", .fills = true}),
      nodes::row({nodes::text("New player", new_player_, keeps(new_player_)).with({.key = "new player"}),
                  nodes::button("Add player", [this] { add_player(); })}),
      nodes::label(message(sound_table::track_total(document()), " tracks of ", rules::kMaxAllTracks,
                           " with the clip players' ", rules::kClipTracks, "; players run in this order"))
         .with({.key = "track total"}),
      mixer_view(),
   }).with({.fills = true});
}

void SoundPanel::change_player(int row, const PlayerChange& change)
{
   try_change([&] { sound_table::set_player(document(), row, change); });
}

void SoundPanel::add_player()
{
   std::string name = trimmed(new_player_);

   if (name.empty())
   {
      say("Type the new player's name first");
      return;
   }

   try_change([&]
   {
      sound_table::add_player(document(), name, 1, false);
      new_player_.clear();
   });
}

Node SoundPanel::mixer_view()
{
   static const json::Object kNothing;
   const json::Object* given = document().data().child("mixer");
   const json::Object& mixer = given != nullptr ? *given : kNothing;
   auto set = [&](const char* name)
   {
      return [this, name, now = mixer.get(name)](const json::Value& value)
      {
         put(now, value, [&] { sound_table::set_mixer(document(), name, value); });
      };
   };
   std::vector<std::string> rates = mapped(rules::kRates, [](int rate) { return to_text(rate); });
   return nodes::column({
      fields::choice("Rate (Hz)", rates, to_text(mixer.integer("rate", rules::kDefaultRate)),
                     [set = set("rate")](const std::string& rate)
      {
         if (std::optional<int64_t> number = fields::typed(rate))
         {
            set(*number);
         }
      }),
      nodes::number("Sampled channels", mixer.integer("channels", rules::kDefaultChannels), 1, rules::kMaxChannels,
                    set("channels")),
      nodes::number("Master volume", mixer.integer("master_volume", rules::kDefaultMasterVolume), 0,
                    rules::kMaxMasterVolume, set("master_volume")),
      fields::choice("Output at start", {"stereo", "mono"}, mixer.text_or("output", "stereo"), set("output")),
   });
}

void SoundPanel::play_sound()
{
   if (chosen_ >= sound_table::count(document()))
   {
      return;
   }

   std::string what = message("sound ", chosen_);

   try_render(bar_, [&]
   {
      if (plays_saved_)
      {
         bar_.start(what, [path = document().path(), number = chosen_, options = bar_.options()]
         {
            return listening::saved(path, number, options);
         });
         return;
      }

      PreviewManifest preview = PreviewManifest::of(document(), {PreviewSound::of_sound(document(), chosen_)});
      bar_.start(what, [preview = std::move(preview), options = bar_.options()]
      {
         return listening::play(preview, options);
      });
   });
}

// -- clips ------------------------------------------------------------------------------------------------------------

Node SoundPanel::clip_view()
{
   std::vector<ListEntry> entries;

   if (const json::Array* clips = document().data().array("clips"))
   {
      for (const json::Object* one : clips->objects())
      {
         int number = count_of(entries);
         std::string how = one->contains("reverse_of") ? "reverse of " + json::words(one->get("reverse_of"))
                                                       : voice_fields::summary(one->child("voice"));
         entries.push_back({.id = to_text(number), .text = message(number, ": ", one->text_or("key", ""), "  ", how)});
      }
   }

   clip_ = std::clamp(clip_, 0, std::max(count_of(entries) - 1, 0));
   std::string chosen = entries.empty() ? "" : to_text(clip_);
   std::vector<Node> values = mapped(ClipField::all(), [this](const ClipField& field)
   {
      return nodes::number(field.name, clip_values_.*field.member, field.lowest, field.highest,
                           keeps(clip_values_.*field.member));
   });
   return nodes::column({
      nodes::group("Clips", nodes::row({
         nodes::list(std::move(entries), chosen, [this](const std::string& id)
         {
            clip_ = static_cast<int>(fields::typed(id).value_or(0));
            refresh();
         }).with({.key = "clips", .fills = true}),
         nodes::scroll(nodes::column(std::move(values))).with({.width = kClipFieldsWidth}),
      }).with({.fills = true})).with({.fills = true}),
      nodes::embedded(clip_bar_).with({.key = "clip bar"}),
   }).with({.fills = true});
}

void SoundPanel::play_clip()
{
   const json::Array* clips = document().data().array("clips");

   if (clips == nullptr || clip_ >= count_of(clips->objects()))
   {
      return;
   }

   std::string key = at(clips->objects(), clip_)->text_or("key", "");
   try_render(clip_bar_, [&]
   {
      clip_bar_.start(message("clip ", clip_), [preview = PreviewManifest::of_clip(document(), clip_),
                                                what = message("clip ", clip_, " (", key, ")"), values = clip_values_,
                                                options = clip_bar_.options()]
      {
         return listening::clip(preview, what, values, options);
      });
   });
}

// -- two sounds -------------------------------------------------------------------------------------------------------

int SoundPanel::last_sound() const
{
   return std::max(sound_table::count(document()) - 1, 0);
}

Node SoundPanel::pair_view()
{
   int last = last_sound();
   return nodes::group("Priority and channel stealing: two sounds at once", nodes::column({
      fields::row({nodes::number("First sound", std::min(first_, last), 0, last, keeps(first_)),
                   nodes::number("then", std::min(second_, last), 0, last, keeps(second_)),
                   nodes::number("after (frames)", delay_, 0, kLongestDelay, keeps(delay_)),
                   nodes::number("run (frames)", frames_, 1, kMostFrames, keeps(frames_))}),
      nodes::embedded(pair_bar_).with({.key = "pair bar"}),
      nodes::split(false, {nodes::embedded(chart_).with({.key = "chart", .fills = true}),
                           report("outcome", outcome_)}).with({.fills = true}),
   }).with({.fills = true})).with({.fills = true});
}

void SoundPanel::play_pair()
{
   int last = last_sound();
   ForBoth<int> numbers = {std::min(first_, last), std::min(second_, last)};

   try
   {
      // The two sounds come back from the other thread through this.
      auto heard = std::make_shared<std::shared_ptr<const SoundPair>>();
      pair_bar_.start("two sounds", [heard, preview = SoundPair::preview_of(document(), numbers.first, numbers.second),
                                     numbers, delay = delay_, frames = frames_]
      {
         *heard = std::make_shared<const SoundPair>(listening::pair(preview, numbers, delay, frames));
         return (*heard)->render();
      }, [this, heard] { show_pair(*heard); });
   }
   catch (const StudioError& e)
   {
      outcome_ = e.what();
      refresh();
   }
}

void SoundPanel::show_pair(std::shared_ptr<const SoundPair> heard)
{
   const ForBoth<int>& numbers = heard->numbers();
   std::vector<SoundRow> rows = sound_table::sounds(document());
   std::vector<std::string> lines;

   for (const auto& [name, number] : {std::pair{"first", numbers.first}, {"second", numbers.second}})
   {
      if (number < count_of(rows))
      {
         const SoundRow& row = at(rows, number);
         lines.push_back(message(name, ": sound ", number, " = ", row.song.value_or("None"), " on ",
                                 row.player, " (priority ", row.priority, ")"));
      }
   }

   lines.emplace_back();
   append(lines, heard->lines());
   outcome_ = join(lines, "\n");
   pair_bar_.tell_below(message(heard->thefts().size(), " channels taken; the mix is ready to play"));
   chart_.show(std::move(heard));
   refresh();
}

} // namespace jasper
