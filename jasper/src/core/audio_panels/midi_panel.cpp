/// @file
/// See midi_panel.h.
#include "audio_panels/midi_panel.h"

#include <algorithm>
#include <limits>
#include <utility>

#include "audio/audio_entries.h"
#include "audio/playback/listening.h"
#include "battle_panels/fields.h"
#include "collections.h"
#include "compilers/audio/audio_rules.h"
#include "errors.h"
#include "files.h"
#include "text.h"

namespace jasper
{

using namespace audio;
namespace fields = battle_edits::views::fields;

namespace
{

/// @name The tabs
///@{
constexpr const char* kReport = "report";
constexpr const char* kCommands = "commands";
constexpr const char* kTimeline = "timeline";
///@}

constexpr const char* kNoEntry = "(no song table entry)";
constexpr const char* kSets = "instruments";
constexpr size_t kVolumeDigits = 3;
constexpr int kHighestVolume = std::numeric_limits<uint8_t>::max();

} // namespace

MidiPanel::MidiPanel(AudioPage& page) :
   AudioPanel(page, "midi", "MIDI import"),
   bar_({.name = "midi", .render = [this] { preview(); },
         .tick = [this](std::optional<double> seconds) { advance(seconds); }}),
   tab_(kReport)
{
   adopt(bar_);
   adopt(roll_);
}

const RenderBar& MidiPanel::bar() const
{
   return bar_;
}

const std::string& MidiPanel::message() const
{
   return message_;
}

void MidiPanel::manifest_opened()
{
   AudioPanel::manifest_opened();
   has_options_ = false;
}

Node MidiPanel::content()
{
   std::vector<std::string> sets = audio_entries::keys(document(), kSets);
   instruments_ = kept_or_first(sets, instruments_);

   // The set can change with the manifest; what was typed stays otherwise.
   if (!has_options_ || written_for_ != instruments_)
   {
      write_options();
   }

   std::vector<TabsNode::Tab> tabs = {{kReport, "Report"}, {kCommands, "Commands"}, {kTimeline, "Timeline"}};
   return nodes::column({
      nodes::row({nodes::text("MIDI", path_, keeps(path_)).with({.tip = "A MIDI file (format 0 or 1)", .fills = true}),
                  nodes::button("Browse\u2026", [this] { browse(); })}),
      option_fields(sets),
      fields::row({nodes::check("Exact gate (-E)", is_exact_, option(is_exact_)),
                   nodes::check("Compress (patterns, running status)", is_compressed_, option(is_compressed_))}),
      nodes::text("Options", options_, keeps(options_))
         .with({.tip = "One conversion config line: -V volume, -G instrument set, -P priority, -R reverb, -X 48 clocks "
                       "per beat, -E exact gate times, -N no compression"}),
      import_fields(),
      nodes::row({nodes::button("Convert", [this] { convert(); }).with({.tip = "Convert and report (nothing changes)"}),
                  nodes::button("Import", [this] { import(); }).with({.tip = "Add the song to the manifest"}),
                  nodes::label(message_).with({.key = "midi status", .tip = message_, .fills = true})}),
      nodes::embedded(bar_).with({.key = "bar"}),
      nodes::tabs(std::move(tabs), tab_, shown_view(), keeps(tab_)).with({.fills = true}),
   }).with({.fills = true});
}

Node MidiPanel::option_fields(const std::vector<std::string>& sets)
{
   return fields::row({
      nodes::text("Name", name_, keeps(name_)).with({.tip = "The song's name", .width = kNameWidth}),
      nodes::choice("Instruments", sets, instruments_.value_or(""), option(instruments_)),
      nodes::number("Volume", volume_, 0, kHighestVolume, option(volume_)),
      nodes::number("Priority", priority_, 0, rules::kMaxPriority, option(priority_)),
      fields::optional_number("Reverb", reverb_, {.least = 0, .most = rules::kMaxReverb},
                              [this](const std::optional<int64_t>& value)
      {
         reverb_ = value ? std::optional(static_cast<int>(*value)) : std::nullopt;
         write_options();
         refresh();
      }),
      nodes::choice_at("Clocks per beat", {to_text(midi::kClocksPerBeat),
                                           to_text(midi::kClocksPerBeat * midi::kFineFactor)}, clocks_,
                       option(clocks_)),
   });
}

Node MidiPanel::import_fields()
{
   std::vector<std::string> targets = {kNoEntry};
   append(targets, players());
   player_ = player_ < count_of(targets) ? player_ : 0;
   return fields::row({
      nodes::choice("Form", {forms::kMidi, forms::kCompiled}, form_, keeps(form_))
         .with({.tip = "midi: the MIDI file and its options (the build converts it); compiled: the converted bytes"}),
      nodes::choice_at("Add to", targets, player_, keeps(player_)),
      nodes::text("Sound", sound_name_, keeps(sound_name_)).with({.tip = "Optional sound:NAME", .width = kNameWidth}),
      nodes::check("Replace a song of that name", replaces_, keeps(replaces_)),
   });
}

Node MidiPanel::shown_view()
{
   return tab_ == kCommands ? report("commands", song_ ? MidiReport::listing(*song_) : "")
        : tab_ == kTimeline ? nodes::embedded(roll_).with({.key = "roll", .fills = true})
        : report("report", report_);
}

void MidiPanel::write_options()
{
   has_options_ = true;
   written_for_ = instruments_;
   std::string volume = to_text(volume_);
   std::vector<std::string> words = {"-V" + std::string(kVolumeDigits - std::min(volume.size(), kVolumeDigits), '0') +
                                     volume};

   if (instruments_)
   {
      words.push_back("-G" + instruments_->substr(instruments_->find(':') + 1));
   }

   words.push_back(jasper::message("-P", priority_));

   if (reverb_)
   {
      words.push_back(jasper::message("-R", *reverb_));
   }

   for (const auto& [is_on, word] : {std::pair{clocks_ == 1, "-X"}, {is_exact_, "-E"}, {!is_compressed_, "-N"}})
   {
      if (is_on)
      {
         words.emplace_back(word);
      }
   }

   options_ = join(words, " ");
}

void MidiPanel::browse()
{
   Panel::open_file({"Import a MIDI file", {"mid", "midi"}}, [this](const std::filesystem::path& found)
   {
      path_ = found.string();

      if (trimmed(name_).empty())
      {
         name_ = found.stem().string();
      }

      refresh();
   });
}

void MidiPanel::show_song(std::optional<midi::MidiSong> song, const std::string& report, const std::string& message)
{
   song_ = std::move(song);
   view_of_song_ = song_ ? std::optional(SongView(song_->song)) : std::nullopt;
   report_ = report;
   message_ = message;
   roll_.show(view_of_song_);
   refresh();
}

bool MidiPanel::convert()
{
   std::filesystem::path path = trimmed(path_);
   std::string name = trimmed(name_);

   if (path.empty())
   {
      message_ = "Choose a MIDI file first";
      refresh();
      return false;
   }

   try
   {
      midi::MidiOptions chosen = songs::options(options_);
      midi::MidiSong made = songs::convert_midi(read_file(path), chosen, name.empty() ? path.stem().string() : name);
      std::vector<std::string> lines = MidiReport::of(made).lines();
      std::string first = lines.front();
      append(lines, std::vector<std::string>{"", "options: " + chosen.text()});
      show_song(std::move(made), join(lines, "\n"), first);
      return true;
   }
   catch (const StudioError& e)
   {
      show_song(std::nullopt, e.what(), e.what());
      return false;
   }
}

void MidiPanel::preview()
{
   if (!song_ && !convert())
   {
      return;
   }

   const std::string& set = song_->options.instruments;

   if (!contains(audio_entries::keys(document(), kSets), set))
   {
      bar_.tell_below(set + " is not in the manifest: choose its instrument set");
      return;
   }

   try_render(bar_, [&]
   {
      std::vector<std::string> known = players();
      PreviewSound sound = {.song = "song:" + song_->name, .player = known.empty() ? "" : known.front(),
                            .code = song_->song, .instruments = set, .priority = song_->options.priority};

      if (player_ > 0 && player_ <= count_of(known))
      {
         sound.player = at(known, player_ - 1);
      }

      bar_.start(*sound.song, [made = PreviewManifest::of(document(), {sound}), options = bar_.options()]
      {
         return listening::play(made, options);
      });
   });
}

void MidiPanel::advance(std::optional<double> seconds)
{
   int frame = seconds && bar_.last() != nullptr
                  ? bar_.last()->frame_at(*seconds) - (SongView::kFirstRenderFrame - 1) : 0;
   roll_.mark(frame >= 1 && view_of_song_ ? std::optional<int64_t>(view_of_song_->tick_at(frame)) : std::nullopt);
}

void MidiPanel::import()
{
   std::string path = trimmed(path_);
   std::string name = trimmed(name_);

   if (path.empty() || name.empty())
   {
      message_ = "Choose a MIDI file and a name first";
      refresh();
      return;
   }

   try_change([&]
   {
      std::string sound = trimmed(sound_name_);
      MidiImport wanted = {.name = name, .options = options_, .form = form_, .replace = replaces_};
      wanted.player = player_ > 0 ? std::optional(at(players(), player_ - 1)) : std::nullopt;
      wanted.sound = sound.empty() ? std::nullopt : std::optional(sound);
      ImportedSong added = songs::import_midi(document(), path, wanted);
      message_ =
         jasper::message("Added ", audio_entries::full_key(name, "song"), " (", form_, " form)",
                         added.sound ? jasper::message(" as sound ", *added.sound, " on ", *wanted.player) : "");
   });
}

} // namespace jasper
