/// @file
/// See instrument_panel.h.
#include "audio_panels/instrument_panel.h"

#include <algorithm>
#include <array>
#include <limits>

#include "audio/audio_entries.h"
#include "audio/envelopes.h"
#include "audio/playback/listening.h"
#include "audio/voice_fields.h"
#include "battle_panels/fields.h"
#include "collections.h"
#include "compilers/audio/song_format.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

using namespace audio;
using audio_pictures::Keys;
namespace fields = battle_edits::views::fields;

namespace
{

/// @name The tabs, and the kinds of voices they are for
///@{
constexpr const char* kVoice = "voice";
constexpr const char* kSplit = "split";
constexpr const char* kDrums = "drums";
constexpr const char* kBanks = "banks";
///@}

constexpr const char* kNoVoice = "none";
constexpr const char* kSets = "instruments";
constexpr const char* kBank = "bank";
constexpr const char* kKeymap = "keymap";
constexpr int kLongestHeld = 600;
constexpr int kHighestEntry = std::numeric_limits<uint8_t>::max();
constexpr int kHighestOffset = std::numeric_limits<uint16_t>::max();
constexpr float kWindowWidth = 40;

std::string kind_of(const json::Object* voice)
{
   return voice != nullptr ? voice->text_or("kind", "") : "";
}

bool has_envelope(const json::Object& voice)
{
   std::string kind = kind_of(&voice);
   return kind != kNoVoice && kind != kSplit && kind != kDrums;
}

int voices_of(const json::Object& entry)
{
   const json::Array* voices = entry.array("voices");
   return voices != nullptr ? count_of(*voices) : 0;
}

/// Keys in words, such as C3-B3.
std::string range_name(int first, int last)
{
   return song_format::key_name(first) + "-" + song_format::key_name(last);
}

} // namespace

InstrumentPanel::InstrumentPanel(AudioPage& page) :
   AudioPanel(page, "instruments", "Instruments"),
   bar_({.name = "instrument", .action = "Play note", .plays_at_once = true, .render = [this] { play_note(); },
         .extra = [this]
         {
            return nodes::number("", play_key_, 0, song_format::kMaxKey, keeps(play_key_))
               .with({.key = "play key", .tip = "The key that is played"});
         }}),
   tab_(kVoice)
{
   adopt(bar_);
}

const RenderBar& InstrumentPanel::bar() const
{
   return bar_;
}

std::optional<std::string> InstrumentPanel::current_set() const
{
   return kept_or_first(audio_entries::keys(document(), kSets), chosen_set_);
}

void InstrumentPanel::select(const std::optional<std::string>& set, int index)
{
   chosen_set_ = set;
   chosen_index_ = index;
   window_offset_.reset();
   choose_keys(std::nullopt);
   refresh();
}

void InstrumentPanel::manifest_opened()
{
   AudioPanel::manifest_opened();
   select(std::nullopt, 0);
}

Node InstrumentPanel::content()
{
   std::optional<std::string> set = current_set();
   std::vector<WindowVoice> window = kept(window_of(set), [this](const WindowVoice& place)
   {
      return place.voice != nullptr || shows_padding_;
   });
   auto current = std::ranges::find(window, chosen_index_, &WindowVoice::index);

   if (current == window.end() && !window.empty())
   {
      current = window.begin();
      chosen_index_ = current->index;
   }

   std::vector<TabsNode::Tab> tabs = {{kVoice, "Voice"}, {kSplit, "Key split"}, {kDrums, "Drum set"},
                                      {kBanks, "Bank windows"}};
   Node shown = shown_view(set, current != window.end() ? &*current : nullptr);
   return nodes::split(true, {
      set_column(set),
      window_column(set, window),
      nodes::tabs(std::move(tabs), tab_, std::move(shown), keeps(tab_)).with({.fills = true}),
   }).with({.fills = true});
}

Node InstrumentPanel::shown_view(const std::optional<std::string>& set, const WindowVoice* place)
{
   const json::Object* voice = place != nullptr ? place->voice : nullptr;
   return tab_ == kSplit ? split_view(voice)
        : tab_ == kDrums ? drum_view(voice)
        : tab_ == kBanks ? bank_view(set)
        : voice_view(set, place);
}

std::vector<WindowVoice> InstrumentPanel::window_of(const std::optional<std::string>& set) const
{
   // A set can name a bank that is not there: the page's list of problems says so.
   return !set || missing_bank(*set) ? std::vector<WindowVoice>() : instruments::window(document(), *set);
}

std::optional<std::string> InstrumentPanel::missing_bank(const std::string& set) const
{
   const json::Object& entry = audio_entries::entry(document(), set);
   std::string bank = entry.text_or(kBank, "");
   return entry.contains("voices") || contains(audio_entries::keys(document(), kBank), bank)
             ? std::nullopt : std::optional(bank);
}

// -- the sets ---------------------------------------------------------------------------------------------------------

Node InstrumentPanel::set_column(const std::optional<std::string>& set)
{
   static const json::Object kNothing;
   const json::Object& entry = set ? audio_entries::entry(document(), *set) : kNothing;
   std::optional<std::string> bank;
   int64_t offset = entry.integer("offset", 0);
   std::string info = "No instrument set";

   if (const std::string* name = entry.text(kBank); name != nullptr && !entry.contains("voices"))
   {
      bank = *name;
   }

   if (set)
   {
      std::optional<std::string> missing = missing_bank(*set);
      info = missing ? message("no ", *missing, " in the manifest")
           : !bank ? message(voices_of(entry), " voices of its own")
           : message("Window of ", *bank, " (", voices_of(audio_entries::entry(document(), *bank)), " voices)");
   }

   int64_t shown_offset = window_offset_ ? *window_offset_ : bank ? offset : 0;
   return nodes::column({
      nodes::label("Instrument sets", TextStyle::Heading),
      names("sets", audio_entries::keys(document(), kSets), set,
            [this](const std::string& name) { select(name, chosen_index_); }),
      nodes::label(info).with({.key = "set info"}),
      nodes::number("Window at", shown_offset, 0, kHighestOffset, [this, set, offset](int64_t value)
      {
         window_offset_ = static_cast<int>(value);
         put(offset, value, [&] { instruments::set_window_offset(document(), *set, static_cast<int>(value)); });
      }).with({.tip = "The window's first voice in its bank", .enabled = bank.has_value()}),
      nodes::text("New name", new_name_, keeps(new_name_)).with({.key = "new name"}),
      nodes::button("Add set (own voices)", [this] { add_set(std::nullopt, 0); }),
      nodes::button("Add window of this bank", [this, bank, offset]
      {
         add_window(bank, window_offset_.value_or(static_cast<int>(offset)));
      }).with({.tip = "A new set reading the selected set's bank from the offset above"}),
      nodes::button("Add bank", [this] { add_bank(); }),
   }).with({.width = kListWidth});
}

void InstrumentPanel::add_window(const std::optional<std::string>& bank, int offset)
{
   std::vector<std::string> banks = audio_entries::keys(document(), kBank);

   if (!bank && banks.empty() && !trimmed(new_name_).empty())
   {
      say("There is no bank: add one first");
      return;
   }

   add_set(bank || banks.empty() ? bank : std::optional(banks.front()), offset);
}

void InstrumentPanel::add_set(const std::optional<std::string>& bank, int offset)
{
   std::string name = trimmed(new_name_);

   if (name.empty())
   {
      say("Type the new set's name first");
      return;
   }

   try_change([&]
   {
      std::string key = instruments::add_set(document(), name, bank, offset);
      new_name_.clear();
      select(key, 0);
   });
}

void InstrumentPanel::add_bank()
{
   std::string name = trimmed(new_name_);

   if (name.empty())
   {
      say("Type the new bank's name first");
      return;
   }

   try_change([&]
   {
      instruments::add_bank(document(), name);
      new_name_.clear();
   });
}

// -- the voices of a set ----------------------------------------------------------------------------------------------

Node InstrumentPanel::window_column(const std::optional<std::string>& set, const std::vector<WindowVoice>& window)
{
   TableNode table;
   table.columns = {{.title = "Program"}, {.title = "Kind"}, {.title = "Voice"}, {.title = "Also in"}};
   std::vector<int> indexes = mapped(window, &WindowVoice::index);

   for (const WindowVoice& place : window)
   {
      std::vector<std::string> shared;

      if (place.position >= 0)
      {
         shared = kept(instruments::sets_reading(document(), place.container, place.position),
                       [&](const std::string& key) { return key != set; });
      }

      std::string summary = voice_fields::summary(place.voice);
      std::string kind = place.voice == nullptr ? "-" : place.voice->text_or("kind", "?");
      table.rows.push_back({{.text = to_text(place.index)}, {.text = kind}, {.text = summary, .tip = summary},
                            {.text = join(shared, ", ")}});
   }

   table.selected = place_of_first(indexes, [this](int index) { return index == chosen_index_; });
   table.select = [this, set, indexes](int row)
   {
      if (row >= 0 && row < count_of(indexes) && at(indexes, row) != chosen_index_)
      {
         select(set, at(indexes, row));
      }
   };

   return nodes::column({
      Node{std::move(table)}.with({.key = "window", .fills = true}),
      nodes::check("Show entries past the bank (none voices)", shows_padding_, keeps(shows_padding_)),
      nodes::row({nodes::button("Append voice", [this] { append_voice(); })
                     .with({.tip = "Append a voice of this kind to the set's voices or its bank",
                            .enabled = set.has_value()}),
                  nodes::choice("", rules::voice_kinds(), new_kind_, keeps(new_kind_)).with({.key = "new kind"})}),
   }).with({.width = kWindowWidth});
}

void InstrumentPanel::append_voice()
{
   std::optional<std::string> set = current_set();

   if (!set)
   {
      return;
   }

   try_change([&]
   {
      const json::Object& entry = audio_entries::entry(document(), *set);
      std::string container = entry.contains("voices") ? *set : entry.text_or(kBank, "");
      instruments::append_voice(document(), container, voice_fields::create(document(), new_kind_));
   });
}

// -- the voice --------------------------------------------------------------------------------------------------------

Node InstrumentPanel::voice_view(const std::optional<std::string>& set, const WindowVoice* place)
{
   if (!set || place == nullptr || place->voice == nullptr)
   {
      std::string info = place == nullptr ? "No voice selected" : "No voice: past the bank's end (a none voice)";
      return nodes::scroll(nodes::column({nodes::label(info).with({.key = "voice info"}),
                                          nodes::embedded(bar_).with({.key = "bar"})})).with({.fills = true});
   }

   const json::Object& voice = *place->voice;
   std::string kind = kind_of(&voice);
   int index = place->index;
   std::vector<std::string> sharing = instruments::sets_reading(document(), place->container, place->position);
   std::vector<Node> shown = {
      nodes::label(message("Program ", index, " of ", *set, ": ", place->container, " voice ", place->position,
                           "; a change reaches ", join(sharing, ", "))).with({.key = "voice info"}),
      nodes::choice("Kind", rules::voice_kinds(), kind, [this, set, index, kind](const std::string& wanted)
      {
         put(kind, wanted, [&]
         {
            json::Object made = voice_fields::create(document(), wanted, instruments::voice(document(), *set, index));
            instruments::set_voice(document(), *set, index, made);
         });
      }),
   };
   append(shown, mapped(voice_fields::of(kind),
                        [&](const VoiceField& wanted) { return field(*set, index, voice, wanted); }));
   EnvelopeCurve curve = has_envelope(voice) ? envelopes::of(voice, held_) : EnvelopeCurve{{}, 1};
   append(shown, std::vector<Node>
   {
      nodes::label("Envelope (level per frame; dashed: the note's end)"),
      audio_pictures::envelope(curve.levels, curve.highest, held_),
      nodes::number("Frames held", held_, 1, kLongestHeld, keeps(held_)),
      nodes::embedded(bar_).with({.key = "bar"}),
   });
   return nodes::scroll(nodes::column(std::move(shown))).with({.fills = true});
}

Node InstrumentPanel::field(const std::string& set, int index, const json::Object& voice, const VoiceField& wanted)
{
   json::Value now = voice.get(wanted.name);
   std::string label = replaced(wanted.name, "_", " ");
   auto commit = [this, set, index, now, name = wanted.name](const json::Value& value)
   {
      put(now, value, [&] { instruments::set_voice_field(document(), set, index, name, value); });
   };

   if (wanted.is_switch())
   {
      return nodes::check(label, now.is_truthy(), commit);
   }

   if (!wanted.names.empty())
   {
      const std::string* chosen = now.text();
      return fields::choice(label, audio_entries::keys(document(), wanted.names),
                            chosen != nullptr ? std::optional(*chosen) : std::nullopt, commit);
   }

   bool is_key = wanted.name == "key";
   std::string tip = is_key ? "The voice's base key (sampled: the key playing the sample at its rate; drums: the key "
                              "the drum plays at)" : "";
   return nodes::number(label, voice.integer(wanted.name, is_key ? rules::kDefaultKey : 0), 0, wanted.highest, commit)
      .with({.tip = tip});
}

void InstrumentPanel::play_note()
{
   std::optional<std::string> set = current_set();
   const json::Object* voice = set && !missing_bank(*set) ? instruments::voice(document(), *set, chosen_index_)
                                                          : nullptr;

   if (voice == nullptr || kind_of(voice) == kNoVoice)
   {
      bar_.tell_below("Select a voice that plays");
      return;
   }

   try_render(bar_, [&]
   {
      PreviewNote note = PreviewNote::of(document(), *voice, play_key_, held_);
      bar_.start(note.sound.label(), [preview = PreviewManifest::of_note(document(), note), options = bar_.options()]
      {
         return listening::play(preview, options);
      });
   });
}

// -- key splits -------------------------------------------------------------------------------------------------------

Node InstrumentPanel::split_view(const json::Object* voice)
{
   std::string keymap = kind_of(voice) == kSplit ? voice->text_or(kKeymap, "") : "";

   if (!contains(audio_entries::keys(document(), kKeymap), keymap))
   {
      return nodes::label("Select a split voice (a key split: a keymap picks a voice of a set per key)")
         .with({.key = "split info"});
   }

   const json::Object& map = audio_entries::entry(document(), keymap);
   std::vector<int> values;

   if (const json::Array* entries = map.array("entries"))
   {
      values = mapped(*entries, [](const json::Value& value)
      {
         return static_cast<int>(rules::whole(value).value_or(0));
      });
   }

   std::vector<SplitTarget> runs = instruments::split_targets(document(), *voice);
   std::vector<std::vector<std::string>> rows = mapped(runs, [](const SplitTarget& run)
   {
      return std::vector<std::string>{range_name(run.keys.first, run.keys.last), to_text(run.keys.value),
                                      voice_fields::summary(run.voice)};
   });
   std::vector<KeyRange> ranges = mapped(runs, &SplitTarget::keys);
   Node shown = nodes::table({"Keys", "Entry", "Plays"}, rows);
   TableNode& table = std::get<TableNode>(shown.kind);
   table.selected = place_of_first(ranges, [this](const KeyRange& run) { return keys_ == Keys{run.first, run.last}; });
   table.select = [this, ranges](int row)
   {
      if (row >= 0 && row < count_of(ranges) && keys_ != Keys{at(ranges, row).first, at(ranges, row).last})
      {
         const KeyRange& run = at(ranges, row);
         choose_keys(Keys{run.first, run.last}, static_cast<int>(run.value));
         refresh();
      }
   };

   std::string range = keys_ ? message("Keys ", range_name(keys_->first, keys_->last), " (", keys_->first, "-",
                                       keys_->last, ")")
                             : "Click a key; drag for a range";
   return nodes::column({
      nodes::label(message(keymap, " picks a voice of ", json::words(voice->get(kSets)),
                           " per key; it plays at the note's key")).with({.key = "split info"}),
      nodes::scroll(audio_pictures::keys(values, keys_, [this, values](int key, bool is_drag)
      {
         pick_key(key, is_drag, values);
      }).with({.key = "keys"})).with({.key = "key strip"}),
      nodes::label(range).with({.key = "range"}),
      nodes::row({nodes::number("Entry", entry_value_, 0, kHighestEntry, keeps(entry_value_)),
                  nodes::button("Set keys", [this, keymap] { set_keys(keymap); })
                     .with({.tip = "Give the selected keys this entry of the split's instrument set"})}),
      shown.with({.key = "split", .fills = true}),
   }).with({.fills = true});
}

void InstrumentPanel::choose_keys(const std::optional<Keys>& chosen, int value)
{
   keys_ = chosen;
   first_key_ = chosen ? chosen->first : 0;
   entry_value_ = value;
}

void InstrumentPanel::pick_key(int key, bool is_drag, const std::vector<int>& values)
{
   int start = is_drag && keys_ ? first_key_ : key;
   Keys chosen = {std::min(start, key), std::max(start, key)};

   if (keys_ != chosen)
   {
      choose_keys(chosen, chosen.first < count_of(values) ? at(values, chosen.first) : 0);
      first_key_ = start;
      refresh();
   }
}

void InstrumentPanel::set_keys(const std::string& keymap)
{
   if (!keys_)
   {
      say("Select keys on the strip first");
      return;
   }

   try_change([&]
   {
      instruments::set_keymap_range(document(), keymap, keys_->first, keys_->last, entry_value_);
   });
}

// -- drum sets and banks ----------------------------------------------------------------------------------------------

Node InstrumentPanel::drum_view(const json::Object* voice)
{
   std::string set = kind_of(voice) == kDrums ? voice->text_or(kSets, "") : "";

   if (!contains(audio_entries::keys(document(), kSets), set))
   {
      return nodes::label("Select a drum set voice (each key plays its own voice of the set, at that voice's key and "
                          "pan)").with({.key = "drum info"});
   }

   std::vector<WindowVoice> drums = kept(window_of(set), [](const WindowVoice& place)
   {
      return place.voice != nullptr && kind_of(place.voice) != kNoVoice;
   });
   Node shown = nodes::table({"Key", "Name", "Voice"}, mapped(drums, [](const WindowVoice& place)
   {
      return std::vector<std::string>{to_text(place.index), song_format::key_name(place.index),
                                      voice_fields::summary(place.voice)};
   }));
   std::get<TableNode>(shown.kind).activate = [this, set, indexes = mapped(drums, &WindowVoice::index)](int row)
   {
      shows_padding_ = true;
      tab_ = kVoice;
      select(set, at(indexes, row));
   };
   return nodes::column({
      nodes::label(message(set, ": ", count_of(drums), " keys play a voice (double-click one to edit it)"))
         .with({.key = "drum info"}),
      shown.with({.key = "drums", .fills = true}),
   }).with({.fills = true});
}

Node InstrumentPanel::bank_view(const std::optional<std::string>& set) const
{
   std::vector<BankWindows> banks = instruments::bank_windows(document());
   std::vector<std::string> lines;

   for (const BankWindows& bank : banks)
   {
      for (const Overlap& one : instruments::overlaps(bank))
      {
         lines.push_back(message(bank.key, ": ", one.first, " and ", one.second, " share ", one.shared,
                                 " voices (a program past one set's voices reads the other's)"));
      }
   }

   return nodes::split(false, {
      nodes::scroll(audio_pictures::banks(banks, set.value_or(""))).with({.fills = true}),
      report("overlaps", lines.empty() ? "No windows overlap" : join(lines, "\n")),
   }).with({.fills = true});
}

} // namespace jasper
