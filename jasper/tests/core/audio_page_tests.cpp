/// @file
/// Uses the Audio page as a person does, on a small manifest.
#include <algorithm>

#include "audio/audio_entries.h"
#include "audio/instruments.h"
#include "audio/sound_table.h"
#include "audio_panels/instrument_panel.h"
#include "audio_panels/midi_panel.h"
#include "audio_panels/sample_panel.h"
#include "audio_panels/song_panel.h"
#include "audio_panels/sound_panel.h"
#include "checks.h"
#include "errors.h"
#include "files.h"
#include "pages/audio_page.h"
#include "panels/silent_host.h"
#include "test_world.h"
#include "text.h"

using namespace jasper;
using namespace jasper::audio;

namespace
{

constexpr int kKeys = 128;
constexpr int kMiddle = 60;

constexpr std::string_view kManifest = R"({"schema": "capsule.audio/1",
 "mixer": {"rate": 13379, "channels": 2, "master_volume": 15, "dac_bits": 8, "output": "stereo"},
 "players": [{"name": "music", "tracks": 4, "start_check": false}, {"name": "sfx", "tracks": 2, "start_check": true}],
 "song_table": [{"song": "song:TUNE", "player": "music"},
                {"song": "song:HIT", "player": "sfx", "name": "sound:HIT"}],
 "samples": [{"key": "sample:TONE", "format": "pcm8", "pitch": 8192000, "loop": false, "loop_start": 0,
              "length": 32, "data": "tone.bin"}],
 "waves": [], "keymaps": [{"key": "keymap:HALF", "entries": [ENTRIES]}],
 "voice_banks": [{"key": "bank:ALL", "voices": [
    {"kind": "sample", "sample": "sample:TONE", "key": 60, "attack": 255, "decay": 0, "sustain": 255, "release": 0},
    {"kind": "square", "duty": 2, "length": 0, "key": 60, "attack": 0, "decay": 0, "sustain": 15, "release": 0},
    {"kind": "split", "instruments": "instruments:MAIN", "keymap": "keymap:HALF"},
    {"kind": "drums", "instruments": "instruments:MAIN"}]}],
 "instrument_sets": [{"key": "instruments:MAIN", "bank": "bank:ALL", "offset": 0},
                     {"key": "instruments:LATE", "bank": "bank:ALL", "offset": 1}],
 "songs": [
    {"key": "song:TUNE", "instruments": "instruments:MAIN", "priority": 0, "reverb": null, "asm": "tune.cseq"},
    {"key": "song:HIT", "instruments": "instruments:MAIN", "priority": 5, "reverb": 3, "asm": "hit.cseq"}],
 "clips": [{"key": "clip:CRY", "voice": {"kind": "sample", "sample": "sample:TONE", "key": 60, "attack": 255,
                                         "decay": 0, "sustain": 255, "release": 0}}]}
)";

constexpr std::string_view kTune = R"(TRACK
PROGRAM 0
VOLUME 100
TEMPO 75
NOTE 24 60 v100
WAIT 24
NOTE 24 64 v100
WAIT 24
END
TRACK
PROGRAM 1
VOLUME 100
@again:
NOTE 12 48 v90
WAIT 24
JUMP @again
)";

struct Open
{
   tests::TestWorld files;
   SilentHost host;
   AudioPage page;
   std::string status;

   Open()
   {
      std::vector<std::string> entries(kKeys, "1");
      std::fill_n(entries.begin(), kMiddle, "0");
      files.write("game/audio.json", replaced(std::string(kManifest), "ENTRIES", join(entries, ",")));
      files.write("game/tune.cseq", kTune);
      files.write("game/hit.cseq", "TRACK\nPROGRAM 0\nVOLUME 127\nNOTE 12 72 v127\nWAIT 12\nEND\n");
      files.write("game/tone.bin", std::string(16, 'd') + std::string(16, '\x9c'));
      files.write("sounds/note.txt", "");
      files.write("elsewhere/note.txt", "");
      page.set_host(&host);
      page.on_status = [this](const std::string& line) { status = line; };
      page.open(files.path("game/audio.json"));
   }

   Document& document() const
   {
      return *page.document();
   }

   /// A panel, brought to the front.
   template <typename T>
   T& panel(const std::string& id)
   {
      page.show_tab(id);

      for (Panel* one : page.inner_panels())
      {
         if (auto* found = dynamic_cast<T*>(one))
         {
            return *found;
         }
      }

      throw DocumentError("there is no panel " + id);
   }

   bool shows(const std::string& text)
   {
      return std::ranges::any_of(labels_of(page.view()), [&](const std::string& label)
      {
         return label.find(text) != std::string::npos;
      });
   }

   /// Writes a sound file of 8-bit samples.
   std::string wav(const std::string& name, int samples) const
   {
      constexpr char kLevel = '\xc8';
      constexpr int kHeaderRest = 36;
      std::string data = "RIFF" + number(kHeaderRest + samples) + "WAVEfmt " + number(16);
      data += std::string("\x01\x00\x01\x00", 4) + number(8000) + number(8000) + std::string("\x01\x00\x08\x00", 4);
      data += "data" + number(samples) + std::string(static_cast<size_t>(samples), kLevel);
      files.write(name, data);
      return files.path(name).string();
   }

   static std::string number(int value)
   {
      std::string bytes;

      for (int shift = 0; shift < 32; shift += 8)
      {
         bytes += static_cast<char>(value >> shift);
      }

      return bytes;
   }
};

} // namespace

TEST(audio_song_is_shown_rendered_and_followed)
{
   Open open;
   auto& panel = open.panel<SongPanel>(AudioPage::kSongs);
   CHECK(open.page.problems().empty());
   CHECK_EQUAL(panel.current().value_or(""), "song:TUNE");
   CHECK(open.shows("2 tracks"));
   CHECK(open.shows("loops (plays until stopped)"));
   CHECK_EQUAL(table_of(open.page.view(), "tracks").rows.size(), 2u);

   enter_number(open.page.view(), "Length (s)", 1);
   press(open.page.view(), "render");
   CHECK(panel.bar().last() != nullptr);
   CHECK(is_there(panel.bar().wav_path()));
   CHECK_EQUAL(panel.bar().message(), "song:TUNE on music: 60 frames, did not end, 13379 Hz");

   show_tab(open.page.view(), "state");
   picture_of(open.page.view(), "picture").on_event({PictureEvent::Kind::Press, 120, 1});
   CHECK(!table_of(open.page.view(), "channels").rows.empty());

   press(open.page.view(), "Play");
   CHECK(panel.bar().is_playing());
   CHECK(open.shows("Playhead without sound"));
   open.page.show_tab(AudioPage::kSamples);
   CHECK(!panel.bar().is_playing());
}

TEST(audio_song_fields_undo_and_text_form)
{
   Open open;
   open.panel<SongPanel>(AudioPage::kSongs).select("song:HIT");
   enter_number(open.page.view(), "Priority", 9);
   CHECK_EQUAL(audio_entries::entry(open.document(), "song:HIT").integer("priority", 0), 9);
   enter(open.page.view(), "Reverb", "");
   CHECK(audio_entries::entry(open.document(), "song:HIT").get("reverb").is_null());
   CHECK(open.page.dirty());
   open.page.undo();
   open.page.undo();
   CHECK_EQUAL(audio_entries::entry(open.document(), "song:HIT").integer("priority", 0), 5);

   enter(open.page.view(), "filter", "tu");
   CHECK_EQUAL(list_of(open.page.view(), "songs").entries.size(), 1u);
   open.host.answer(open.files.path("game/out.cseq").string());
   press(open.page.view(), "Export text form\u2026");
   CHECK(read_text_file(open.files.path("game/out.cseq")).find("TRACK") != std::string::npos);

   show_tab(open.page.view(), "commands");
   CHECK(code_of(open.page.view(), "commands").text.find("NOTE") != std::string::npos);
   show_tab(open.page.view(), "tempo");
   CHECK_EQUAL(table_of(open.page.view(), "tempo").rows.size(), 1u);
}

TEST(audio_instruments_are_edited)
{
   Open open;
   auto& panel = open.panel<InstrumentPanel>(AudioPage::kInstruments);
   CHECK_EQUAL(table_of(open.page.view(), "window").rows.size(), 4u);
   enter_number(open.page.view(), "release", 7);
   CHECK_EQUAL(instruments::voice(open.document(), "instruments:MAIN", 0)->integer("release", 0), 7);
   press(open.page.view(), "render");
   CHECK(panel.bar().last() != nullptr);

   table_of(open.page.view(), "window").select(2);
   show_tab(open.page.view(), "split");
   CHECK_EQUAL(table_of(open.page.view(), "split").rows.size(), 2u);
   PictureNode strip = picture_of(open.page.view(), "keys");
   int key_width = strip.image->w / kKeys;
   strip.on_event({PictureEvent::Kind::Press, 2 * key_width, 1});
   strip.on_event({PictureEvent::Kind::Drag, 4 * key_width, 1});
   CHECK(open.shows("(2-4)"));
   enter_number(open.page.view(), "Entry", 1);
   press(open.page.view(), "Set keys");
   CHECK_EQUAL(table_of(open.page.view(), "split").rows.size(), 4u);

   panel.select("instruments:MAIN", 3);
   show_tab(open.page.view(), "drums");
   CHECK_EQUAL(table_of(open.page.view(), "drums").rows.size(), 4u);
   show_tab(open.page.view(), "banks");
   CHECK(code_of(open.page.view(), "overlaps").text.find("share 127 voices") != std::string::npos);

   press(open.page.view(), "Add bank");
   CHECK_EQUAL(open.status, "Type the new bank's name first");
   enter(open.page.view(), "new name", "OWN");
   press(open.page.view(), "Add set (own voices)");
   CHECK_EQUAL(panel.current_set().value_or(""), "instruments:OWN");
}

TEST(audio_sample_is_imported)
{
   Open open;
   auto& panel = open.panel<SamplePanel>(AudioPage::kSamples);
   CHECK(open.shows("8000.0 Hz at key 60"));
   press(open.page.view(), "Convert");
   CHECK_EQUAL(panel.message(), "Choose a WAV first");

   open.host.answer(open.wav("sounds/BELL.wav", 64));
   press(open.page.view(), "Browse\u2026");
   press(open.page.view(), "Convert");
   CHECK(panel.message().find("64 samples") != std::string::npos);
   enter(open.page.view(), "import tune", "12.34");
   press(open.page.view(), "Import");
   CHECK_EQUAL(panel.current().value_or(""), "sample:BELL");
   CHECK(open.shows("imported, saved with the manifest"));
   press(open.page.view(), "render");
   CHECK(panel.bar().last() != nullptr);

   // A copy takes the unsaved file and the others with it.
   open.host.answer(open.files.path("elsewhere/copy.json").string());
   open.page.menus().front().entries.at(2).click();
   CHECK(is_there(open.files.path("elsewhere/tone.bin")));
   CHECK(is_there(open.files.path("elsewhere/tune.cseq")));
   CHECK_EQUAL(open.page.file()->filename().string(), "copy.json");
   CHECK(!open.page.dirty());
   CHECK(open.page.problems().empty());
}

TEST(audio_midi_is_imported_as_a_sound)
{
   constexpr std::string_view kMidi("MThd\0\0\0\6\0\0\0\1\0\x18MTrk\0\0\0\x0c\0\x90\x3c\x64\x18\x80\x3c\0\0\xff\x2f\0",
                                    34);
   Open open;
   auto& panel = open.panel<MidiPanel>(AudioPage::kMidi);
   open.files.write("sounds/JINGLE.mid", kMidi);
   press(open.page.view(), "Import");
   CHECK_EQUAL(panel.message(), "Choose a MIDI file and a name first");
   open.host.answer(open.files.path("sounds/JINGLE.mid").string());
   press(open.page.view(), "Browse\u2026");
   enter_number(open.page.view(), "Volume", 90);
   press(open.page.view(), "Convert");
   CHECK(code_of(open.page.view(), "report").text.find("-V090") != std::string::npos);
   press(open.page.view(), "render");
   CHECK(panel.bar().last() != nullptr);

   pick(open.page.view(), "Add to", "sfx");
   enter(open.page.view(), "Sound", "JINGLE");
   press(open.page.view(), "Import");
   CHECK_EQUAL(panel.message(), "Added song:JINGLE (midi form) as sound 2 on sfx");
   CHECK_EQUAL(sound_table::count(open.document()), 3);
}

TEST(audio_sounds_are_edited_and_played)
{
   Open open;
   auto& panel = open.panel<SoundPanel>(AudioPage::kSounds);
   panel.select(1);
   enter(open.page.view(), "Name", "BANG");
   press(open.page.view(), "Apply");
   CHECK_EQUAL(sound_table::sounds(open.document()).at(1).name.value_or(""), "sound:BANG");
   press(open.page.view(), "Add sound");
   CHECK_EQUAL(sound_table::count(open.document()), 3);
   press(open.page.view(), "Remove last");
   table_of(open.page.view(), "sounds").activate(1);
   CHECK(panel.bar().last() != nullptr);

   table_of(open.page.view(), "players").commit(0, 1, "5");
   CHECK(open.shows("11 tracks"));
   table_of(open.page.view(), "players").tick(0, 2, true);
   CHECK(table_of(open.page.view(), "players").rows.at(0).at(2).ticked == true);
   pick(open.page.view(), "Output at start", "mono");
   CHECK_EQUAL(open.document().data().child("mixer")->text_or("output", ""), "mono");

   show_tab(open.page.view(), "clips");
   enter_number(open.page.view(), "volume", 80);
   press(open.page.view(), "render");
   CHECK(panel.clip_bar().last() != nullptr);

   show_tab(open.page.view(), "pair");
   enter_number(open.page.view(), "First sound", 0);
   enter_number(open.page.view(), "then", 1);
   enter_number(open.page.view(), "run (frames)", 30);
   press(open.page.view(), "render");
   CHECK(code_of(open.page.view(), "outcome").text.find("first: sound 0 = song:TUNE on music") == 0);
   CHECK(open.shows("channels taken"));
}

TEST(audio_page_lists_problems_and_makes_files)
{
   Open open;
   open.document().edit("Break", [&] { open.document().edit_data().set("song_table", "none"); });
   CHECK(open.page.view().children().size() == 2);
   CHECK(!open.page.problems().empty());
   open.host.answer(SilentHost::Yes{});
   open.host.answer(open.files.path("game/fresh.json").string());
   open.page.menus().front().entries.front().click();
   CHECK_EQUAL(open.page.file()->filename().string(), "fresh.json");
   open.page.view();

   for (const char* tab : {AudioPage::kInstruments, AudioPage::kSamples, AudioPage::kMidi, AudioPage::kSounds})
   {
      open.page.show_tab(tab);
      CHECK(!labels_of(open.page.view()).empty());
   }

   open.page.close();
   CHECK(open.shows("This game has no audio yet"));
}
