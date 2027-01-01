using Jade.Core.Compilers.Audio;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Audio;

/// <summary>A voice as an instrument set sees it.</summary>
/// <param name="index">Its number in the set.</param>
/// <param name="container">The bank or set that has it.</param>
/// <param name="position">Its place there, or -1 past the end.</param>
/// <param name="voice">It, or null past the end.</param>
public sealed record WindowVoice(int index, string container, int position, JsonObject? voice);

/// <summary>A bank and the sets that look at a part of it.</summary>
/// <param name="key">The bank.</param>
/// <param name="length">Its voices.</param>
/// <param name="windows">Each set and the voice it starts at, from the first.</param>
public sealed record BankWindows(string key, int length, IReadOnlyList<(string set, int offset)> windows);

/// <summary>
/// Instrument sets, voice banks and key maps. A set has voices of its own, or it is a window of 128 voices of a bank.
/// </summary>
public static class Instruments
{
   /// <summary>Voices a key map's bytes and drum keys may reach from a set's first.</summary>
   public const int WINDOW_READ = 256;

   private const string SET = "instruments";
   private const string BANK = "bank";
   private const string KEYMAP = "keymap";
   private const int SET_VOICES = AudioRules.SET_VOICES;

   /// <summary>The voices of a set.</summary>
   public static List<WindowVoice> window(Document document, string set, int count = SET_VOICES)
   {
      (string container, JsonArray voices, int offset) = voices_of(document, set);
      return [.. Enumerable.Range(0, count).Select(i => offset + i < voices.Count
         ? new WindowVoice(i, container, offset + i, voices[offset + i] as JsonObject)
         : new WindowVoice(i, container, -1, null))];
   }

   /// <summary>One voice of a set, or null.</summary>
   public static JsonObject? voice(Document document, string set, int index)
   {
      return window(document, set, index + 1)[index].voice;
   }

   /// <summary>The sets that have a voice of a bank or set in their window.</summary>
   public static List<string> sets_reading(Document document, string container, int position)
   {
      List<string> readers = [];

      foreach (JsonObject set in AudioEntries.entries(document, "instrument_sets"))
      {
         long offset = set.integer("offset", 0);
         bool is_own = set.text("key") == container && set.ContainsKey("voices");

         if (is_own || (set.text(BANK) == container && offset <= position && position < offset + SET_VOICES))
         {
            readers.Add(set.text("key")!);
         }
      }

      return readers;
   }

   /// <summary>What is wrong with a voice.</summary>
   public static List<string> problems(Document document, object? voice, string where = "voice")
   {
      List<string> found = [];
      new VoiceChecks(where, AudioKeys.of(document.data), found).check(voice);
      return found;
   }

   /// <summary>Puts a voice in a set's window; right behind the last voice it is added.</summary>
   public static void set_voice(Document document, string set, int index, JsonObject voice)
   {
      if (index is < 0 or >= SET_VOICES)
      {
         throw new DocumentError($"voice {index}: a set's window has {SET_VOICES} entries");
      }

      refuse_problems(document, voice, $"{set} voice {index}");
      (string container, JsonArray voices, int offset) = voices_of(document, set);
      int at = offset + index;

      if (at > voices.Count)
      {
         throw new DocumentError($"{set} voice {index}: past the end of {container} ({voices.Count} voices); add " +
                                 "voices first");
      }

      document.edit($"Voice {index} of {set}", () => put(live_voices(document, container), at, voice));
   }

   /// <summary>Sets a field of a voice, or takes it away (null).</summary>
   public static void set_voice_field(Document document, string set, int index, string name, object? value)
   {
      JsonObject changed = JsonValues.copy_object(
         voice(document, set, index) ?? throw new DocumentError($"{set} voice {index}: no voice there"));

      if (value is null)
      {
         changed.Remove(name);
      }
      else
      {
         changed[name] = value;
      }

      set_voice(document, set, index, changed);
   }

   /// <summary>Adds an instrument set: with its own voices, or a window of a bank.</summary>
   /// <returns>Its key.</returns>
   public static string add_set(Document document, string name, string? bank = null, int offset = 0)
   {
      string key = AudioEntries.new_key(document, name, SET);
      JsonObject set = bank is null
         ? new JsonObject { ["key"] = key, ["voices"] = new JsonArray() }
         : new JsonObject { ["key"] = key, ["bank"] = bank, ["offset"] = (long)offset };
      AudioEntries.edit(document, $"Add {key}", data => data.array_or_new("instrument_sets").Add(set));
      return key;
   }

   /// <summary>Adds a bank without voices.</summary>
   /// <returns>Its key.</returns>
   public static string add_bank(Document document, string name)
   {
      string key = AudioEntries.new_key(document, name, BANK);
      AudioEntries.edit(document, $"Add {key}", data => data.array_or_new("voice_banks").Add(
         new JsonObject { ["key"] = key, ["voices"] = new JsonArray() }));
      return key;
   }

   /// <summary>Adds a voice at the end of a bank, or of a set with its own voices.</summary>
   /// <returns>Its number.</returns>
   public static int append_voice(Document document, string container, JsonObject voice)
   {
      JsonObject entry = AudioEntries.entry(document, container);
      bool is_set = container.StartsWith(SET + ":", StringComparison.Ordinal);

      if (is_set && !entry.ContainsKey("voices"))
      {
         throw new DocumentError($"{container} is a window of {entry.text(BANK)}: append to the bank");
      }

      int index = entry.array("voices")?.Count ?? 0;

      if (is_set && index >= SET_VOICES)
      {
         throw new DocumentError($"{container} has {SET_VOICES} voices already");
      }

      refuse_problems(document, voice, $"{container} voice {index}");
      document.edit($"Add voice to {container}", () => put(live_voices(document, container), index, voice));
      return index;
   }

   /// <summary>Moves a set's window over its bank.</summary>
   public static void set_window_offset(Document document, string set, int offset)
   {
      if (!AudioEntries.entry(document, set).ContainsKey(BANK))
      {
         throw new DocumentError($"{set} has its own voices, not a window");
      }

      AudioEntries.edit(document, $"Window of {set}",
                        _ => AudioEntries.entry(document, set)["offset"] = (long)offset);
   }

   /// <summary>Every bank and its windows.</summary>
   public static List<BankWindows> bank_windows(Document document)
   {
      List<JsonObject> sets = [.. AudioEntries.entries(document, "instrument_sets")];
      return [.. AudioEntries.entries(document, "voice_banks").Select(bank =>
      {
         string key = bank.text("key") ?? "?";
         return new BankWindows(key, bank.array("voices")?.Count ?? 0,
            [.. sets.Where(s => s.text(BANK) == key).Select(s => (s.text("key")!, (int)s.integer("offset", 0)))
                    .OrderBy(w => w.Item2).ThenBy(w => w.Item1, Text.PythonText.order)]);
      })];
   }

   /// <summary>The windows that share voices, and how many.</summary>
   public static List<(string first, string second, int shared)> overlaps(BankWindows bank)
   {
      return [.. bank.windows.SelectMany((a, i) => bank.windows.Skip(i + 1).Select(b =>
                                            (a.set, b.set, SET_VOICES - Math.Abs(a.offset - b.offset))))
                     .Where(o => o.Item3 > 0)];
   }

   /// <summary>The runs of keys with the same entry of a key map.</summary>
   public static List<(int first, int last, long value)> keymap_ranges(JsonArray entries)
   {
      List<(int first, int last, long value)> ranges = [];

      foreach ((int key, object? entry) in entries.Index())
      {
         long value = entry as long? ?? 0;

         if (ranges.Count > 0 && ranges[^1].value == value)
         {
            ranges[^1] = ranges[^1] with { last = key };
         }
         else
         {
            ranges.Add((key, key, value));
         }
      }

      return ranges;
   }

   /// <summary>Adds a key map with the same entry for every key.</summary>
   /// <returns>Its key.</returns>
   public static string add_keymap(Document document, string name, int value = 0)
   {
      string key = AudioEntries.new_key(document, name, KEYMAP);
      AudioEntries.edit(document, $"Add {key}", data => data.array_or_new("keymaps").Add(
         new JsonObject { ["key"] = key, ["entries"] = JsonArray.repeat((long)value, AudioRules.KEYS) }));
      return key;
   }

   /// <summary>Sets the entry of some keys of a key map.</summary>
   public static void set_keymap_range(Document document, string key, int first, int last, int value)
   {
      if (first < 0 || first > last || last > SongFormat.MAX_KEY)
      {
         throw new DocumentError($"keys {first}-{last}: keys are 0-{SongFormat.MAX_KEY}, first <= last");
      }

      if (value is < 0 or > byte.MaxValue)
      {
         throw new DocumentError($"entry {value}: 0-{byte.MaxValue}");
      }

      _ = AudioEntries.entry(document, key);
      AudioEntries.edit(document, $"Keys {SongFormat.key_name(first)}-{SongFormat.key_name(last)} of {key}", _ =>
      {
         JsonArray entries = AudioEntries.entry(document, key).array_or_new("entries");

         for (int i = first; i <= last; i++)
         {
            entries[i] = (long)value;
         }
      });
   }

   /// <summary>The voices a split voice plays: keys, the key map's entry and the voice.</summary>
   public static List<(int first, int last, int value, JsonObject? voice)> split_targets(Document document,
                                                                                         JsonObject split)
   {
      JsonObject map = AudioEntries.entry(document, split.text("keymap") ?? "");
      List<WindowVoice> voices = window(document, split.text("instruments") ?? "", WINDOW_READ);
      return [.. keymap_ranges(map.array("entries") ?? [])
                    .Select(r => (r.first, r.last, (int)r.value, voices[(int)r.value & byte.MaxValue].voice))];
   }

   private static (string container, JsonArray voices, int offset) voices_of(Document document, string set)
   {
      JsonObject entry = AudioEntries.entry(document, set);

      if (entry.array("voices") is JsonArray own)
      {
         return (set, own, 0);
      }

      JsonObject bank = AudioEntries.entry(document, entry.text(BANK) ?? "");
      return (bank.text("key")!, bank.array("voices") ?? [], (int)entry.integer("offset", 0));
   }

   private static JsonArray live_voices(Document document, string container)
   {
      return AudioEntries.entry(document, container).array_or_new("voices");
   }

   private static void put(JsonArray voices, int at, JsonObject voice)
   {
      if (at == voices.Count)
      {
         voices.Add(JsonValues.copy(voice));
      }
      else
      {
         voices[at] = JsonValues.copy(voice);
      }
   }

   private static void refuse_problems(Document document, JsonObject voice, string where)
   {
      List<string> found = problems(document, voice, where);

      if (found.Count > 0)
      {
         throw new DocumentError(string.Join("; ", found));
      }
   }
}
