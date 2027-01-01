/// @file
/// See sample_panel.h.
#include "audio_panels/sample_panel.h"

#include <algorithm>
#include <cmath>
#include <limits>

#include "audio/audio_entries.h"
#include "audio/playback/listening.h"
#include "battle_panels/fields.h"
#include "collections.h"
#include "compilers/audio/song_format.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

using namespace audio;
namespace fields = battle_edits::views::fields;

namespace
{

constexpr const char* kSample = "sample";
constexpr double kPitchScale = 1024;
constexpr int kShownUsers = 4;
constexpr int kFarthestLookahead = 8;
constexpr double kWidestTune = 1200;
constexpr float kWaveHeight = 10;
constexpr int kTuneDecimals = 1;
constexpr int kTuneSteps = 10;
constexpr int kLargest = std::numeric_limits<int32_t>::max();

std::string rate(double pitch)
{
   return message(fixed(pitch / kPitchScale, 1), " Hz at key ", rules::kDefaultKey);
}

} // namespace

WavOptions SamplePanel::Import::options() const
{
   WavOptions chosen = {.format = format, .lookahead = lookahead, .pad = pads};

   if (uses_loop)
   {
      chosen.loop_start = loop_start;
   }

   if (uses_length)
   {
      chosen.length = length;
   }

   if (uses_key)
   {
      chosen.key = key;
   }

   if (uses_tune)
   {
      chosen.tune_cents = tune;
   }

   return chosen;
}

SamplePanel::SamplePanel(AudioPage& page) :
   AudioPanel(page, "samples", "Samples"),
   bar_({.name = kSample, .action = "Render note", .render = [this] { play(); }})
{
   adopt(bar_);
   adopt(wave_);
}

const RenderBar& SamplePanel::bar() const
{
   return bar_;
}

const std::string& SamplePanel::message() const
{
   return message_;
}

std::optional<std::string> SamplePanel::current() const
{
   return kept_or_first(audio_entries::keys(document(), kSample), chosen_);
}

void SamplePanel::select(const std::string& sample)
{
   chosen_ = sample;
   drawn_for_.reset();
   refresh();
}

void SamplePanel::manifest_opened()
{
   AudioPanel::manifest_opened();
   drawn_for_.reset();
}

Node SamplePanel::content()
{
   static const json::Object kNothing;
   std::optional<std::string> sample = current();
   const json::Object& entry = sample ? audio_entries::entry(document(), *sample) : kNothing;
   draw(sample, entry);
   return nodes::split(true, {
      nodes::column({nodes::label("Samples", TextStyle::Heading),
                     names("samples", audio_entries::keys(document(), kSample), sample,
                           [this](const std::string& name) { select(name); })}).with({.width = kListWidth}),
      nodes::scroll(nodes::column({
         nodes::label(description(sample, entry)).with({.key = "info"}),
         entry_fields(sample, entry),
         nodes::embedded(wave_).with({.key = "wave", .height = kWaveHeight}),
         nodes::embedded(bar_).with({.key = "bar"}),
         nodes::group("Import a WAV", import_form()),
      })).with({.fills = true}),
   }).with({.fills = true});
}

Node SamplePanel::entry_fields(const std::optional<std::string>& sample, const json::Object& entry)
{
   auto set = [&](const char* name)
   {
      return [this, sample, name, now = entry.get(name)](const json::Value& value)
      {
         put(now, value, [&] { samples::set_field(document(), *sample, name, value); });
      };
   };
   bool has_sample = sample.has_value();
   return fields::row({
      nodes::number("Pitch", entry.integer("pitch", 0), 0, kLargest, set("pitch"))
         .with({.tip = "The playback rate in Hz x 1024 at key 60 (the base key)", .enabled = has_sample}),
      nodes::check("Loop", entry.get("loop").is_truthy(), set("loop")).with({.enabled = has_sample}),
      nodes::number("Loop start", entry.integer("loop_start", 0), 0, kLargest, set("loop_start"))
         .with({.enabled = has_sample}),
      nodes::number("Length", std::max<int64_t>(entry.integer("length", 1), 1), 1, kLargest, set("length"))
         .with({.key = "length", .enabled = has_sample}),
      nodes::number("Play key", play_key_, 0, song_format::kMaxKey, keeps(play_key_))
         .with({.tip = "The key Play plays (60: the sample's own rate)"}),
   });
}

std::string SamplePanel::description(const std::optional<std::string>& sample, const json::Object& entry) const
{
   if (!sample)
   {
      return "No sample";
   }

   std::vector<std::string> users = audio_entries::references(document(), *sample);
   std::string file = entry.text_or("data", "");
   std::string shown;

   if (!users.empty())
   {
      std::vector<std::string> some(users.begin(), users.begin() + std::min(kShownUsers, count_of(users)));
      shown = jasper::message(" (", join(some, ", "), "...)");
   }

   return jasper::message(*sample, ": ", entry.text_or("format", rules::kPlain), ", ",
                          rate(static_cast<double>(entry.integer("pitch", 0))), ", ",
                          json::words(entry.get("length")), " samples, data ", file,
                          document().pending_files().contains(file) ? " (imported, saved with the manifest)" : "",
                          "; used by ", count_of(users), " voices", shown);
}

void SamplePanel::draw(const std::optional<std::string>& sample, const json::Object& entry)
{
   if (!sample)
   {
      // A converted file stays in sight.
      if (drawn_for_)
      {
         drawn_for_.reset();
         wave_.show({});
      }

      return;
   }

   std::pair<std::string, int> wanted = {*sample, document().revision()};

   if (drawn_for_ == wanted)
   {
      return;
   }

   drawn_for_ = wanted;

   try
   {
      std::optional<int> loop;

      if (entry.get("loop").is_truthy())
      {
         loop = static_cast<int>(entry.integer("loop_start", 0));
      }

      wave_.show(samples::levels(document(), *sample), WavePicture::kSamplePeak, loop);
   }
   catch (const StudioError& e)
   {
      wave_.say_when_empty(e.what());
      wave_.show({});
   }
}

void SamplePanel::play()
{
   constexpr int kFull = std::numeric_limits<uint8_t>::max();
   std::optional<std::string> sample = current();

   if (!sample)
   {
      return;
   }

   json::Object voice = {{"kind", kSample}, {"sample", *sample}, {"key", rules::kDefaultKey}, {"attack", kFull},
                         {"decay", 0}, {"sustain", kFull}, {"release", 0}};
   try_render(bar_, [&]
   {
      PreviewNote note = PreviewNote::of(document(), voice, play_key_, PreviewSound::kNoteTicks);
      bar_.start(*sample, [preview = PreviewManifest::of_note(document(), note), options = bar_.options()]
      {
         return listening::play(preview, options);
      });
   });
}

// -- the import -------------------------------------------------------------------------------------------------------

Node SamplePanel::import_form()
{
   Node tune = nodes::text("", fixed(import_.tune, kTuneDecimals), [this](const std::string& text)
   {
      change([&]
      {
         // Another text changes nothing.
         if (std::optional<double> cents = written_decimal(trimmed(text)))
         {
            double rounded = std::round(*cents * kTuneSteps) / kTuneSteps;
            import_.tune = std::clamp(rounded, -kWidestTune, kWidestTune);
         }
      });
   }).with({.key = "import tune", .tip = "Cents: hundredths of a key"});
   return nodes::column({
      nodes::row({nodes::text("WAV", import_.path, keeps(import_.path))
                     .with({.tip = "A WAV file (PCM 8/16/24/32-bit or float, mono)", .fills = true}),
                  nodes::button("Browse\u2026", [this] { browse(); })}),
      fields::row({nodes::text("Name", import_.name, keeps(import_.name))
                      .with({.key = "import name", .width = kNameWidth}),
                   nodes::choice("Format", {rules::kPlain, rules::kCompressed}, import_.format,
                                 keeps(import_.format)),
                   nodes::number("Lookahead", import_.lookahead, 1, kFarthestLookahead, keeps(import_.lookahead)),
                   nodes::check("Whole DPCM blocks", import_.pads, keeps(import_.pads)),
                   nodes::check("Replace a sample of that name", import_.replaces, keeps(import_.replaces))}),
      fields::row({nodes::check("Loop from", import_.uses_loop, keeps(import_.uses_loop)),
                   nodes::number("", import_.loop_start, 0, kLargest, keeps(import_.loop_start))
                      .with({.key = "import loop"}),
                   nodes::check("Length", import_.uses_length, keeps(import_.uses_length))
                      .with({.key = "use length"}),
                   nodes::number("", import_.length, 1, kLargest, keeps(import_.length))
                      .with({.key = "import length"}),
                   nodes::check("Base key", import_.uses_key, keeps(import_.uses_key)),
                   nodes::number("", import_.key, 0, song_format::kMaxKey, keeps(import_.key))
                      .with({.key = "import key"}),
                   nodes::check("Tune", import_.uses_tune, keeps(import_.uses_tune)), tune}),
      nodes::row({nodes::button("Convert", [this] { convert(); })
                     .with({.tip = "Convert the WAV and show it (nothing changes)"}),
                  nodes::button("Import", [this] { import(); }).with({.tip = "Add the sample to the manifest"}),
                  nodes::label(message_).with({.key = "import status", .tip = message_, .fills = true})}),
   });
}

void SamplePanel::tell_import(const std::string& text)
{
   message_ = text;
   refresh();
}

void SamplePanel::browse()
{
   Panel::open_file({"Import a WAV", {"wav"}}, [this](const std::filesystem::path& found)
   {
      import_.path = found.string();

      if (trimmed(import_.name).empty())
      {
         import_.name = found.stem().string();
      }

      refresh();
   });
}

void SamplePanel::convert()
{
   std::string path = trimmed(import_.path);

   if (path.empty())
   {
      tell_import("Choose a WAV first");
      return;
   }

   try
   {
      ConvertedSample made = samples::convert_wav(path, import_.options());
      std::optional<int> loop = made.loop ? std::optional(static_cast<int>(made.loop_start)) : std::nullopt;
      wave_.show(samples::levels(made), WavePicture::kSamplePeak, loop);
      tell_import(jasper::message(made.format, ", ", rate(made.pitch), ", ", made.length, " samples, ",
                                  made.data.size(), " data bytes, ",
                                  made.loop ? jasper::message("loop from ", made.loop_start) : "one-shot"));
   }
   catch (const StudioError& e)
   {
      tell_import(e.what());
   }
}

void SamplePanel::import()
{
   std::string path = trimmed(import_.path);
   std::string name = trimmed(import_.name);

   if (path.empty() || name.empty())
   {
      tell_import("Choose a WAV and a name first");
      return;
   }

   try_change([&]
   {
      samples::import_wav(document(), path, name, import_.options(), import_.replaces);
      std::string added = audio_entries::full_key(name, kSample);
      select(added);
      message_ = jasper::message("Added ", added, " (its data is written when the manifest is saved)");
   });
}

} // namespace jasper
