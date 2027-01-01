using Jade.Core.Audio.Editors;
using Jade.Core.Audio.Playback;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;
using Xunit;

namespace Jade.Core.Tests;

/// <summary>The Audio page's panels, used as a user does.</summary>
public sealed class AudioPanelTests : IDisposable
{
   private readonly TestAudio game = new();

   public void Dispose() => game.Dispose();

   private JsonObject data => game.page.document!.data;

   [Fact]
   public async Task songs_show_their_tracks_commands_and_tempo()
   {
      PagePanel panel = await game.open("audio_songs");
      Node view = panel.view();
      Assert.Equal(2, view.find<Table>("tracks").rows.Count);
      Assert.Equal("end 48", view.find<Table>("tracks").rows[0][3].text);
      Assert.Equal("loops at 24", view.find<Table>("tracks").rows[1][3].text);
      Assert.Contains("loops (plays until stopped)", view.find<Label>("info").text);
      view.all().OfType<Tabs>().Single().select("commands");
      Assert.Contains("NOTE 24 e4", panel.view().find<TextField>("commands").value.Replace("64", "e4"));
      panel.view().all().OfType<Tabs>().Single().select("tempo");
      Assert.Equal("75", panel.view().find<Table>("tempo").rows.Single()[4].text);
   }

   [Fact]
   public async Task a_song_filter_and_the_header_work()
   {
      PagePanel panel = await game.open("audio_songs");
      panel.view().find<TextField>("filter").commit("hit");
      Assert.Equal("song:HIT", Assert.Single(panel.view().find<EntryList>("songs").entries).id);
      Assert.Equal("sfx", chosen(panel.view().find<Choice>("Play on")));
      panel.view().find<NumberField>("Priority").commit(9);
      panel.view().find<NumberField>("Reverb").clear!();
      JsonObject song = data.array("songs")!.objects().Last();
      Assert.Equal(9L, song.get("priority"));
      Assert.Null(song.get("reverb"));
      Assert.Equal("reverb of song:HIT", game.page.undo_label);
   }

   [Fact]
   public async Task a_render_is_played_and_its_frames_are_shown()
   {
      SongPanel panel = (SongPanel)await game.open("audio_songs");
      panel.view();
      Assert.False(panel.bar.view().find<Button>("Play").enabled);
      press(panel.bar, "render");
      Assert.Equal("song:TUNE on music: 1800 frames, did not end, 13379 Hz", panel.bar.message);
      Assert.False(panel.bar.is_playing);
      press(panel.bar, "Play");
      Assert.Equal($"play {panel.bar.wav_path}", game.host.asked[^1]);
      Assert.Single(game.host.timers)();
      Assert.True(panel.bar.is_playing);
      panel.stop();
      Assert.Empty(game.host.timers);
      panel.view().all().OfType<Tabs>().Single().select("state");
      Canvas lanes = panel.view().find<Canvas>("lanes");
      lanes.paint();
      lanes.pointer!(new PointerInput(PointerPhase.Press, 52 + 2 * 4, 3, true, false, false, false));
      Assert.Equal("Frame 5: 1 channels sounding, 2 tracks running", panel.view().find<Label>("frame").text);
      Assert.Contains(panel.view().find<Table>("channels").rows, row => row[1].text == "music" && row[3].text == "c3");
   }

   [Fact]
   public async Task a_silent_song_has_no_sound_and_a_loud_one_has()
   {
      SongPanel panel = (SongPanel)await game.open("audio_songs");
      panel.view();
      press(panel.bar, "render");
      Assert.Contains(panel.bar.last!.samples, sample => sample != 0);
      panel.view().find<Table>("tracks").commit!(0, 4, "true");
      panel.view().find<Table>("tracks").commit!(1, 4, "true");
      Assert.Equal("Render again to hear the change", game.status);
      press(panel.bar, "render");
      Assert.Contains("tracks [0, 1] muted", panel.bar.message);
      Assert.DoesNotContain(panel.bar.last!.samples, sample => sample != 0);
   }

   [Fact]
   public void without_a_sound_device_the_playhead_runs()
   {
      List<double> times = [];
      RenderBar bar = new("silent-test", () => { }) { tick = times.Add, host = new DeafHost(game.host) };
      game.page.open(game.path("audio.json"));
      PreviewManifest preview = PreviewManifest.of(game.page.document!,
                                                   [PreviewSound.of_sound(game.page.document!, 1)]);
      bar.start("a sound", () => Listening.play(preview, new RenderOptions()));
      bar.play();
      Assert.Equal("Playhead without sound; there is no sound device", bar.message);
      Assert.Single(game.host.timers)();
      Assert.True(times.Single() >= 0);
      bar.stop();
      Assert.Equal(-1, times[^1]);
   }

   [Fact]
   public async Task a_wav_and_a_clip_and_a_saved_sound_are_made()
   {
      SoundPanel panel = (SoundPanel)await game.open("audio_sounds");
      panel.view().find<Choice>("Song").select(0);
      panel.view().press("Apply");
      press(panel.bar, "render");
      Assert.StartsWith("the empty song on music", panel.bar.message);
      Assert.True(panel.bar.is_playing);
      panel.bar.view().find<Check>("Whole saved table").set(true);
      press(panel.bar, "render");
      Assert.StartsWith("sound 0 (song:TUNE) on music, saved table", panel.bar.message);
      game.host.answer(game.path("out.wav"));
      press(panel.bar, "Save WAV as...");
      Assert.Equal(File.ReadAllBytes(panel.bar.wav_path), File.ReadAllBytes(game.path("out.wav")));
      panel.view().all().OfType<Tabs>().First().select("clips");
      panel.view().find<NumberField>("volume").commit(60);
      press(panel.clip_bar, "render");
      Assert.StartsWith("clip 0 (clip:CRY)", panel.clip_bar.message);
      Assert.Contains(panel.clip_bar.last!.samples, sample => sample != 0);
   }

   [Fact]
   public async Task a_set_without_its_bank_is_named()
   {
      InstrumentPanel panel = (InstrumentPanel)await game.open("audio_instruments");
      ((JsonObject)data.array("instrument_sets")![0]!)["bank"] = "bank:GONE";
      Assert.Equal("no bank:GONE in the manifest", panel.view().find<Label>("set info").text);
      Assert.Empty(panel.view().find<Table>("window").rows);
   }

   [Fact]
   public async Task muted_and_solo_tracks_are_silent()
   {
      SongPanel panel = (SongPanel)await game.open("audio_songs");
      panel.view().find<Table>("tracks").commit!(0, 5, "true");
      Assert.Equal([1], panel.silent);
      panel.view().find<Table>("tracks").commit!(0, 4, "true");
      Assert.Equal([0, 1], panel.silent);
      panel.view().find<Canvas>("notes").paint();
   }

   [Fact]
   public async Task a_voice_is_edited_for_every_set_that_reads_it()
   {
      InstrumentPanel panel = (InstrumentPanel)await game.open("audio_instruments");
      panel.select("instruments:LATE", 0);
      Assert.Contains("a change reaches instruments:MAIN, instruments:LATE",
                      panel.view().find<Label>("voice info").text);
      panel.view().find<NumberField>("duty").commit(1);
      JsonArray voices = data.array("voice_banks")!.objects().Single().array("voices")!;
      Assert.Equal(1L, ((JsonObject)voices[1]!).get("duty"));
      panel.view().find<Choice>("Kind").select(5);
      Assert.Equal("noise", ((JsonObject)voices_now()[1]!).text("kind"));
      panel.view().find<Canvas>("envelope").paint();
   }

   [Fact]
   public async Task keys_of_a_split_get_another_voice()
   {
      InstrumentPanel panel = (InstrumentPanel)await game.open("audio_instruments");
      panel.select("instruments:MAIN", 2);
      panel.view().all().OfType<Tabs>().Single().select("split");
      Canvas keys = panel.view().find<Canvas>("keys");
      keys.paint();
      keys.pointer!(new PointerInput(PointerPhase.Press, 7 * 10, 3, true, false, false, false));
      panel.view().find<Canvas>("keys")
           .pointer!(new PointerInput(PointerPhase.Press, 7 * 12, 3, true, false, true, false));
      Assert.StartsWith("Keys as-1-c0 (10-12)", panel.view().find<Label>("range").text);
      panel.view().find<NumberField>("Entry").commit(1);
      panel.view().press("Set keys");
      Assert.Equal(4, panel.view().find<Table>("split").rows.Count);
   }

   [Fact]
   public async Task sets_and_banks_are_added()
   {
      InstrumentPanel panel = (InstrumentPanel)await game.open("audio_instruments");
      panel.view().press("Add bank");
      Assert.Equal("Type the new bank's name first", game.status);
      panel.view().find<TextField>("new name").commit("NEW");
      panel.view().press("Add set (own voices)");
      Assert.Equal("instruments:NEW", panel.current_set);
      panel.view().press("Append voice");
      Assert.Single(data.array("instrument_sets")!.objects().Last().array("voices")!);
      panel.view().all().OfType<Tabs>().Single().select("banks");
      panel.view().find<Canvas>("banks").paint();
      Assert.Contains("share 127 voices", panel.view().find<TextField>("overlaps").value);
   }

   [Fact]
   public async Task a_drum_opens_as_a_voice()
   {
      InstrumentPanel panel = (InstrumentPanel)await game.open("audio_instruments");
      panel.select("instruments:MAIN", 3);
      panel.view().all().OfType<Tabs>().Single().select("drums");
      panel.view().find<Table>("drums").activate!(1, 0);
      Assert.StartsWith("Program 1 of instruments:MAIN", panel.view().find<Label>("voice info").text);
   }

   [Fact]
   public async Task a_wav_is_converted_and_imported()
   {
      PagePanel panel = await game.open("audio_samples");
      Assert.Contains("8000.0 Hz at key 60, 32 samples", panel.view().find<Label>("info").text);
      game.host.answer(game.wav("beep.wav", 50));
      panel.view().press("Browse...");
      panel.view().press("Convert");
      Assert.StartsWith("pcm8, 8000.0 Hz at key 60, 50 samples", panel.view().find<Label>("import status").text);
      panel.view().press("Import");
      Assert.Contains("(imported, saved with the manifest)", panel.view().find<Label>("info").text);
      panel.view().find<Canvas>("wave").paint();
      game.studio.save_all();
      Assert.True(File.Exists(game.path("samples/beep.bin")));
   }

   [Fact]
   public async Task a_midi_file_needs_a_name_and_options_follow_the_fields()
   {
      PagePanel panel = await game.open("audio_midi");
      panel.view().press("Import");
      Assert.Equal("Choose a MIDI file and a name first", panel.view().find<Label>("midi status").text);
      panel.view().find<NumberField>("Volume").commit(80);
      panel.view().find<Check>("Exact gate (-E)").set(true);
      Assert.Equal("-V080 -GMAIN -P0 -E", panel.view().find<TextField>("Options").value);
      File.WriteAllBytes(game.path("tune.mid"), [.. "MThd"u8, 0, 0, 0, 6, 0, 0, 0, 1, 0, 24, .. "MTrk"u8, 0, 0, 0, 15,
         0, 0xC0, 0, 0, 0x90, 60, 100, 24, 0x80, 60, 0, 0, 0xFF, 0x2F, 0]);
      game.host.answer(game.path("tune.mid"));
      panel.view().press("Browse...");
      panel.view().find<TextField>("Name").commit("NEW");
      panel.view().press("Convert");
      Assert.StartsWith("1 tracks", panel.view().find<Label>("midi status").text);
      panel.view().press("Import");
      Assert.Equal("Added song:NEW (midi form)", panel.view().find<Label>("midi status").text);
   }

   [Fact]
   public async Task the_sound_table_is_edited()
   {
      PagePanel panel = await game.open("audio_sounds");
      panel.view().find<Table>("sounds").select!(1, 0);
      Assert.Equal("sound:HIT", panel.view().find<TextField>("Name").value);
      panel.view().find<Choice>("Song").select(0);
      panel.view().find<TextField>("Name").commit("");
      panel.view().press("Apply");
      Assert.Equal("(none)", panel.view().find<Table>("sounds").rows[1][1].text);
      Assert.Equal("", panel.view().find<Table>("sounds").rows[1][3].text);
      panel.view().press("Add sound");
      Assert.Equal(3, panel.view().find<Table>("sounds").rows.Count);
      panel.view().find<Table>("players").commit!(1, 0, "effects");
      Assert.Equal("effects", panel.view().find<Table>("sounds").rows[2][2].text);
      panel.view().find<NumberField>("Sampled channels").commit(7);
      Assert.Equal(7L, data.child("mixer")!.get("channels"));
   }

   [Fact]
   public async Task two_sounds_share_the_channels()
   {
      SoundPanel panel = (SoundPanel)await game.open("audio_sounds");
      panel.view().all().OfType<Tabs>().First().select("pair");
      panel.view().find<NumberField>("then").commit(1);
      panel.view().find<NumberField>("after (frames)").commit(5);
      press(panel.pair_bar, "render");
      string outcome = panel.view().find<TextField>("outcome").value;
      Assert.Contains("first: sound 0 = song:TUNE on music (priority 0)\nsecond: sound 1 = song:HIT", outcome);
      Assert.Contains("sound 0 at frame 0, sound 1 at frame 5: started\nno channel was taken", outcome);
      panel.view().find<Canvas>("lanes").paint();
      Assert.Contains(panel.pair_bar.last!.samples, sample => sample != 0);
   }

   [Fact]
   public async Task the_page_checks_the_manifest_and_saves_it_elsewhere()
   {
      await game.open("audio_sounds");
      Assert.Empty(game.page.problems);
      Directory.CreateDirectory(game.path("other"));
      game.host.answer(game.path("other/audio.json"));
      game.page.menus.Single().entries.Single(e => e.label == "Save audio manifest as...").click!();
      Assert.Equal(game.path("other/audio.json"), game.page.document!.path);
      Assert.True(File.Exists(game.path("other/tune.cseq")));
      Assert.Empty(game.page.problems);
   }

   private JsonArray voices_now() => data.array("voice_banks")!.objects().Single().array("voices")!;

   private static void press(RenderBar bar, string button) => bar.view().find<Button>(button).click!();

   private static string chosen(Choice choice) => choice.options[choice.selected];
}
