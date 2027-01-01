/// @file
/// See song_panel.h.
#include "audio_panels/song_panel.h"

#include <algorithm>
#include <limits>

#include "audio/audio_entries.h"
#include "audio/playback/listening.h"
#include "audio/songs.h"
#include "audio_panels/audio_pictures.h"
#include "battle_panels/fields.h"
#include "collections.h"
#include "compilers/audio/song_decoder.h"
#include "compilers/audio/song_format.h"
#include "errors.h"
#include "files.h"
#include "text.h"

namespace jasper
{

using namespace audio;
namespace fields = battle_edits::views::fields;

namespace
{

/// @name The tabs below the tracks
///@{
constexpr const char* kTimeline = "timeline";
constexpr const char* kCommands = "commands";
constexpr const char* kTempo = "tempo";
constexpr const char* kState = "state";
constexpr const char* kOutput = "output";
///@}

constexpr const char* kTextForm = "cseq";
constexpr int kMuteColumn = 4;
constexpr float kTracksHeight = 7;
constexpr int kWaveParts = 800;
constexpr int kTrackStrength = 150;
constexpr int kSecondDecimals = 2;

std::string end_of(const TrackView& track)
{
   return track.error ? *track.error : track.end_tick ? message("end ", *track.end_tick)
        : track.loop_tick ? message("loops at ", *track.loop_tick) : "runs on";
}

std::string seconds_of(int frame)
{
   return fixed(SongView::seconds(frame), kSecondDecimals);
}

} // namespace

SongPanel::SongPanel(AudioPage& page) :
   AudioPanel(page, "songs", "Songs"),
   lanes_("Render to see the player state over time"),
   wave_("Render to see the output"),
   bar_({.name = "song", .render = [this] { render(); },
         .tick = [this](std::optional<double> seconds) { advance(seconds); }}),
   tab_(kTimeline)
{
   roll_.on_pick = [this](int64_t tick) { pick_tick(tick); };
   lanes_.on_pick = [this](int place) { show_frame(place); };
   adopt(bar_);
   adopt(roll_);
   adopt(lanes_);
   adopt(wave_);
}

const RenderBar& SongPanel::bar() const
{
   return bar_;
}

std::vector<std::string> SongPanel::listed() const
{
   std::string wanted = lowered(trimmed(filter_));
   return kept(audio_entries::keys(document(), "song"),
               [&](const std::string& key) { return lowered(key).find(wanted) != std::string::npos; });
}

std::optional<std::string> SongPanel::current() const
{
   return kept_or_first(listed(), chosen_);
}

void SongPanel::select(const std::string& key)
{
   if (!contains(listed(), key))
   {
      filter_.clear();
   }

   chosen_ = key;
   refresh();
}

void SongPanel::manifest_opened()
{
   AudioPanel::manifest_opened();
   chosen_.reset();
   forget_song();
}

std::set<int> SongPanel::silent() const
{
   return silent_tracks(song_ ? count_of(song_->tracks()) : 0, solo_, muted_);
}

void SongPanel::forget_song()
{
   made_for_.reset();
   song_.reset();
   error_.clear();
   player_.reset();
   muted_.clear();
   solo_.clear();
   show_heard(nullptr);
   wave_.show({});
   command_track_ = 0;
}

void SongPanel::read_song(const std::optional<std::string>& key)
{
   if (!key)
   {
      forget_song();
      roll_.show(std::nullopt);
      return;
   }

   std::pair<std::string, int> wanted = {*key, document().revision()};

   if (made_for_ == wanted)
   {
      return;
   }

   if (!made_for_ || made_for_->first != *key)
   {
      forget_song();
   }

   made_for_ = wanted;

   try
   {
      song_ = SongView::of(document(), *key);
      error_.clear();
   }
   catch (const StudioError& e)
   {
      song_.reset();
      error_ = e.what();
   }

   command_track_ = std::min(command_track_, song_ ? count_of(song_->tracks()) : 0);
   roll_.show(song_);
   roll_.mute(silent());
}

Node SongPanel::content()
{
   std::optional<std::string> key = current();
   read_song(key);
   std::vector<TabsNode::Tab> tabs = {{kTimeline, "Timeline"}, {kCommands, "Commands"}, {kTempo, "Tempo"},
                                      {kState, "Player state"}, {kOutput, "Output"}};
   return nodes::split(true, {
      nodes::column({
         nodes::text("Filter", filter_, keeps(filter_)).with({.key = "filter"}),
         names("songs", listed(), key, [this](const std::string& name) { select(name); }),
         nodes::button("Export text form\u2026", [this] { export_text(); })
            .with({.tip = "Write the song's .cseq text form", .enabled = song_.has_value()}),
      }).with({.width = kListWidth}),
      nodes::column({
         header(key),
         nodes::label(description(key), song_ || !key ? TextStyle::Normal : TextStyle::Error).with({.key = "info"}),
         track_table(),
         nodes::embedded(bar_).with({.key = "bar"}),
         nodes::tabs(std::move(tabs), tab_, shown_view(), keeps(tab_)).with({.fills = true}),
      }).with({.fills = true}),
   }).with({.fills = true});
}

Node SongPanel::header(const std::optional<std::string>& key)
{
   static const json::Object kNothing;
   const json::Object& entry = key ? audio_entries::entry(document(), *key) : kNothing;
   auto set = [this, key, &entry](const char* name)
   {
      return [this, key, name, now = entry.get(name)](const json::Value& value)
      {
         put(now, value, [&] { songs::set_field(document(), *key, name, value); });
      };
   };
   json::Value reverb = entry.get("reverb");
   return fields::row({
      nodes::choice("Instruments", audio_entries::keys(document(), "instruments"), entry.text_or("instruments", ""),
                    set("instruments")),
      nodes::number("Priority", entry.integer("priority", 0), 0, rules::kMaxPriority, set("priority")),
      fields::optional_number("Reverb", reverb.whole(), {.least = 0, .most = rules::kMaxReverb,
                                                         .usual = "left as it is"},
                              [set = set("reverb")](const std::optional<int64_t>& value)
      {
         set(value ? json::Value(*value) : json::Value());
      }),
      nodes::choice("Play on", players(), player_of(key).value_or(""), [this](const std::string& name)
      {
         player_ = name;
         refresh();
      }).with({.tip = "The player the preview plays the song on (its track count and order)"}),
   }).with({.enabled = key.has_value()});
}

std::optional<std::string> SongPanel::player_of(const std::optional<std::string>& key) const
{
   std::vector<std::string> known = players();

   if (player_ && contains(known, *player_))
   {
      return player_;
   }

   return !key || known.empty() ? std::nullopt : std::optional(PreviewSound::of_song(document(), *key).player);
}

std::string SongPanel::description(const std::optional<std::string>& key) const
{
   if (!song_)
   {
      return error_.empty() ? "No song" : error_;
   }

   const json::Object& entry = audio_entries::entry(document(), *key);
   std::string form = "?";

   for (const char* field : {"midi", "asm", "data"})
   {
      form = entry.contains(field) ? field : form;
   }

   std::optional<int> last = song_->end_frame();
   std::string end = last ? message("ends on frame ", *last, " (", seconds_of(*last), " s)")
                          : "loops (plays until stopped)";
   return message(count_of(song_->tracks()), " tracks, ", song_->song().data.size(), " bytes (", form, " form), ",
                  song_->length(), " ticks, ", end, "; ", count_of(song_->tempo()), " tempo changes");
}

Node SongPanel::track_table()
{
   TableNode table;
   table.columns = {{.title = "Track"}, {.title = "Notes"}, {.title = "Programs"}, {.title = "End"},
                    {.title = "Mute"}, {.title = "Solo"}};

   for (const TrackView& track : song_ ? song_->tracks() : std::vector<TrackView>())
   {
      Rgb color = audio_pictures::faint(audio_pictures::of_track(track.index), kTrackStrength);
      std::string programs = names_joined(track.programs, [](int program) { return to_text(program); });
      table.rows.push_back({{.text = message("Track ", track.index), .back = color},
                            {.text = to_text(count_of(track.notes))}, {.text = programs.empty() ? "-" : programs},
                            {.text = end_of(track)}, {.text = "", .ticked = muted_.contains(track.index)},
                            {.text = "", .ticked = solo_.contains(track.index)}});
   }

   table.tick = [this](int row, int column, bool is_on)
   {
      std::set<int>& tracks = column == kMuteColumn ? muted_ : solo_;
      is_on ? tracks.insert(row).second : tracks.erase(row) > 0;
      roll_.mute(silent());
      refresh();

      if (bar_.last() != nullptr)
      {
         say("Render again to hear the change");
      }
   };
   return Node{std::move(table)}.with({.key = "tracks", .height = kTracksHeight});
}

Node SongPanel::shown_view()
{
   return tab_ == kCommands ? command_view()
        : tab_ == kTempo ? tempo_table()
        : tab_ == kState ? state_view()
        : tab_ == kOutput ? nodes::embedded(wave_).with({.key = "wave", .fills = true})
        : nodes::embedded(roll_).with({.key = "roll", .fills = true});
}

Node SongPanel::command_view()
{
   std::vector<std::string> choices = {"All tracks (text form)"};
   std::string text;

   if (song_)
   {
      for (const TrackView& track : song_->tracks())
      {
         choices.push_back(message("Track ", track.index, " (commands with ticks)"));
      }

      text = command_track_ == 0 ? disassemble(song_->song().data, song_->song().tracks)
                                 : join(song_->listing(command_track_ - 1), "\n");
   }

   return nodes::column({nodes::choice_at("", std::move(choices), command_track_, keeps(command_track_))
                            .with({.key = "command track"}),
                         report("commands", text)}).with({.fills = true});
}

Node SongPanel::tempo_table() const
{
   std::vector<std::vector<std::string>> rows;

   for (const TempoChange& change : song_ ? song_->tempo() : std::vector<TempoChange>())
   {
      int frame = song_->frame_of(change.tick);
      rows.push_back({to_text(change.tick), to_text(frame), seconds_of(frame), to_text(change.track),
                      to_text(change.tempo)});
   }

   return table("tempo", {"Tick", "Frame", "Seconds", "Track", "TEMPO"}, rows);
}

Node SongPanel::state_view()
{
   std::vector<ChannelState> channels;
   std::string label = "Click a frame";

   if (frame_ && heard_ != nullptr && *frame_ < count_of(heard_->frames))
   {
      const SoundFrame& now = at(heard_->frames, *frame_);
      channels = kept(now.channels, [](const ChannelState& channel) { return channel.track != 0; });
      label = message("Frame ", now.frame, ": ", std::ranges::count_if(channels, &ChannelState::is_on),
                      " channels sounding, ", heard_->tracks_running(*frame_), " tracks running");
   }

   return nodes::split(false, {
      nodes::embedded(lanes_).with({.key = "lanes", .fills = true}),
      nodes::column({nodes::label(label).with({.key = "frame"}), channel_table(channels)}).with({.fills = true}),
   }).with({.fills = true});
}

Node SongPanel::channel_table(const std::vector<ChannelState>& channels) const
{
   constexpr int kStatusDigits = 2;
   std::vector<std::string> names = players();
   std::vector<std::vector<std::string>> rows = mapped(channels, [&](const ChannelState& channel)
   {
      const TrackPlace& place = at(heard_->owners, channel.track - 1);
      return std::vector<std::string>
      {
         to_text(channel.index), place.player < count_of(names) ? at(names, place.player) : "clip",
         to_text(place.track), song_format::key_name(channel.key), to_text(channel.velocity),
         to_text(channel.priority), to_text(channel.level),
         message(channel.is_on() ? "on" : "idle", " (", hex_text(channel.status, kStatusDigits), ")"),
      };
   });
   return table("channels", {"Channel", "Player", "Track", "Key", "Velocity", "Priority", "Envelope", "Status"}, rows);
}

void SongPanel::export_text()
{
   std::optional<std::string> key = current();

   if (!song_ || !key)
   {
      return;
   }

   std::string name = key->substr(key->find(':') + 1) + "." + kTextForm;
   save_file({.title = "Export text form", .extensions = {kTextForm}, .name = name},
             [this, text = disassemble(song_->song().data, song_->song().tracks)](const std::filesystem::path& path)
   {
      try_change([&] { write_text_file(path, text); });
      say("Wrote " + path.string());
   });
}

void SongPanel::render()
{
   std::optional<std::string> key = current();

   if (!key)
   {
      return;
   }

   try_render(bar_, [&]
   {
      PreviewSound sound = PreviewSound::of_song(document(), *key, player_of(key), silent());
      bar_.start(*key, [preview = PreviewManifest::of(document(), {sound}), options = bar_.options()]
      {
         return listening::play(preview, options);
      }, [this, key]
      {
         // Another song may be shown by now.
         if (current() == key)
         {
            show_render();
         }
      });
   });
}

void SongPanel::show_render()
{
   std::vector<int> levels;

   for (const auto& [low, high] : bar_.last()->peaks(kWaveParts))
   {
      levels.push_back(low);
      levels.push_back(high);
   }

   wave_.show(std::move(levels), std::numeric_limits<int16_t>::max());
   show_heard(bar_.last());
   refresh();
}

void SongPanel::show_heard(std::shared_ptr<const SoundRender> given)
{
   int player = given != nullptr ? index_of(players(), player_of(current()).value_or("")) : 0;
   heard_ = std::move(given);
   frame_.reset();
   lanes_.show(heard_, std::max(player, 0));
}

void SongPanel::advance(std::optional<double> seconds)
{
   if (!seconds || heard_ == nullptr || !song_)
   {
      roll_.mark(std::nullopt);
      wave_.mark(std::nullopt);
      return;
   }

   int now = heard_->frame_at(*seconds);
   int song_frame = now - (SongView::kFirstRenderFrame - 1);
   roll_.mark(song_frame >= 1 ? std::optional<int64_t>(song_->tick_at(song_frame)) : std::nullopt);
   wave_.mark(*seconds / heard_->seconds());
   lanes_.mark(now - 1);
}

void SongPanel::pick_tick(int64_t tick)
{
   roll_.mark(tick);

   if (song_ && heard_ != nullptr)
   {
      // The place of a frame is one less than its number.
      int place = song_->frame_of(tick) + (SongView::kFirstRenderFrame - 1) - 1;
      show_frame(std::min(place, count_of(heard_->frames) - 1));
   }
}

void SongPanel::show_frame(int place)
{
   frame_ = place;
   lanes_.mark(place);
   refresh();
}

} // namespace jasper
