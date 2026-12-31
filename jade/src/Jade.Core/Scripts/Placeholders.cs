using System.Text.RegularExpressions;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Scripts;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Projects;
using Jade.Core.Text;

namespace Jade.Core.Scripts;

/// <summary>A placeholder of the texts scripts show.</summary>
/// <param name="name">Its name, without braces.</param>
/// <param name="kind">What it is bound to, or null when the manifest's binding is broken.</param>
/// <param name="value">What of that kind.</param>
/// <param name="extra">The binding's other keys.</param>
/// <param name="cells">How many cells it prints at most, or null when the bindings do not compile.</param>
/// <param name="uses">How many texts use it.</param>
public sealed record PlaceholderRow(string name, string? kind, object? value, JsonObject extra, int? cells, int uses);

/// <summary>A fixed word of the texts.</summary>
/// <param name="concept">What it stands for.</param>
/// <param name="one">The word.</param>
/// <param name="many">Its plural, or null.</param>
/// <param name="bindings">The placeholders bound to it.</param>
/// <param name="uses">How many texts use it.</param>
public sealed record TermRow(string concept, string? one, string? many, IReadOnlyList<string> bindings, int uses);

/// <summary>The placeholders and terms of a scripts manifest, and their uses in the sources.</summary>
/// <param name="project">The scripts.</param>
public sealed partial class Placeholders(ScriptProject project)
{
   /// <summary>The kind that is a number: the length of a name's slot.</summary>
   public const string NAME_KIND = "name";

   private const string PLACEHOLDERS = "placeholders";
   private const string TERMS = "terms";
   private const string ONE = "one";
   private const string MANY = "many";
   private const string BATTLE = "battle";
   private const string EMPTY_NAME = "placeholder names can't be empty";

   private readonly Dictionary<string, (string text, List<(int start, int length)> places)> found_literals = [];

   /// <summary>What a placeholder can be bound to.</summary>
   public static IReadOnlyList<string> kinds => FieldTexts.KINDS;

   /// <summary>The most characters of a name's slot.</summary>
   public static int max_name_length => TextCodes.MAX_PLACEHOLDER_CODES;

   /// <summary>Whether the texts are markup.</summary>
   public bool is_declared => data.ContainsKey(PLACEHOLDERS);

   /// <summary>Why the bindings do not compile, or null.</summary>
   public string? problem => compile().problem;

   private JsonObject data => project.manifest.data;

   /// <summary>Whether these are the ones of some scripts.</summary>
   /// <param name="scripts">The scripts.</param>
   public bool belongs_to(ScriptProject scripts) => scripts == project;

   /// <summary>The other keys a binding of a kind takes.</summary>
   /// <param name="kind">The kind.</param>
   public static string? extra_key(string kind) => kind switch { "term" => "form", "record" => "slot", _ => null };

   // -- reading ---------------------------------------------------------------------------------------------------

   /// <summary>The placeholders, in the manifest's order.</summary>
   public List<PlaceholderRow> rows()
   {
      FieldTexts? texts = compile().texts;
      List<PlaceholderRow> found = [];

      foreach ((string name, object? given) in data.child(PLACEHOLDERS) ?? [])
      {
         JsonObject binding = given as JsonObject ?? [];
         string? kind = kinds.FirstOrDefault(binding.ContainsKey);
         JsonObject extra = [];

         foreach ((string key, object? value) in binding.Where(entry => entry.Key != kind))
         {
            extra[key] = value;
         }

         found.Add(new PlaceholderRow(name, kind, kind is null ? null : binding[kind], extra,
                                      texts?.bindings.GetValueOrDefault(name)?.width, uses(name).Count));
      }

      return found;
   }

   /// <summary>The terms, in the manifest's order.</summary>
   public List<TermRow> terms()
   {
      List<(string name, string concept)> bound = (data.child(PLACEHOLDERS) ?? [])
         .Select(entry => (entry.Key, (entry.Value as JsonObject)?.text("term")))
         .Where(entry => entry.Item2 is not null).Select(entry => (entry.Key, entry.Item2!)).ToList();
      return (data.child(TERMS) ?? []).Select(term => new TermRow(
         term.Key, term.Value as string ?? (term.Value as JsonObject)?.text(ONE),
         (term.Value as JsonObject)?.text(MANY),
         bound.Where(entry => entry.concept == term.Key).Select(entry => entry.name).ToList(),
         uses(term.Key, true).Count)).ToList();
   }

   /// <summary>Where the texts use a placeholder or a term.</summary>
   /// <param name="name">Its name.</param>
   /// <param name="is_term">Whether it is a term.</param>
   public List<string> uses(string name, bool is_term = false)
   {
      List<string> found = [];

      foreach (string source in project.sources)
      {
         string text = project.text_of(source);

         foreach ((int start, int length) in literals(source, text))
         {
            string literal = text.Substring(start, length);
            bool is_used = is_term ? term_markup().Matches(literal).Any(match => match.Groups[1].Value == name)
               : literal.Contains($"{{{name}}}", StringComparison.Ordinal);

            if (is_used)
            {
               found.Add($"{source} line {text.AsSpan(0, start).Count('\n') + 1}");
            }
         }
      }

      return found;
   }

   // -- placeholders ----------------------------------------------------------------------------------------------

   /// <summary>Makes the texts markup, or plain again.</summary>
   /// <param name="is_on">Whether they are markup.</param>
   /// <exception cref="DocumentError">There are placeholders.</exception>
   public void set_markup(bool is_on)
   {
      if (!is_on && data.child(PLACEHOLDERS) is { Count: > 0 })
      {
         throw new DocumentError("remove the placeholders first (field texts use markup while they exist)");
      }

      edit("Markup", () =>
      {
         if (is_on)
         {
            bindings();
         }
         else
         {
            data.Remove(PLACEHOLDERS);
         }
      });
   }

   /// <summary>Adds a placeholder.</summary>
   /// <param name="name">Its name.</param>
   /// <param name="kind">What it is bound to.</param>
   /// <param name="value">What of that kind.</param>
   /// <param name="extra">The binding's other key, if any.</param>
   /// <exception cref="DocumentError">The name or binding does not fit.</exception>
   public void add(string name, string kind, object? value, JsonObject? extra = null)
   {
      name = name.Trim();

      if (name.Length == 0)
      {
         throw new DocumentError(EMPTY_NAME);
      }

      if (data.child(PLACEHOLDERS)?.ContainsKey(name) == true)
      {
         throw new DocumentError($"there is already a placeholder {{{name}}}");
      }

      JsonObject binding = binding_of(kind, value, extra);
      edit_checked("Add placeholder", () => bindings()[name] = binding);
   }

   /// <summary>Changes what a placeholder is bound to.</summary>
   /// <param name="name">Its name.</param>
   /// <param name="kind">What it is bound to.</param>
   /// <param name="value">What of that kind.</param>
   /// <param name="extra">The binding's other key, if any.</param>
   /// <exception cref="DocumentError">The binding does not fit.</exception>
   public void bind(string name, string kind, object? value, JsonObject? extra = null)
   {
      check_exists(name);
      JsonObject binding = binding_of(kind, value, extra);
      edit_checked("Placeholder", () => bindings()[name] = binding);
   }

   /// <summary>Removes a placeholder no text uses.</summary>
   /// <param name="name">Its name.</param>
   /// <exception cref="DocumentError">A text uses it.</exception>
   public void remove(string name)
   {
      check_exists(name);
      List<string> used = uses(name);

      if (used.Count > 0)
      {
         throw new DocumentError($"{{{name}}} is still used: {string.Join(", ", used)}");
      }

      edit("Remove placeholder", () => bindings().Remove(name));
   }

   /// <summary>Moves a placeholder in the list, which is the order of their codes.</summary>
   /// <param name="name">Its name.</param>
   /// <param name="by">By how many places.</param>
   /// <returns>Whether it moved.</returns>
   public bool move(string name, int by)
   {
      check_exists(name);
      int from = data.child(PLACEHOLDERS)!.IndexOf(name);
      int to = from + by;

      if (to < 0 || to >= data.child(PLACEHOLDERS)!.Count)
      {
         return false;
      }

      edit("Move placeholder", () =>
      {
         object? binding = bindings()[name];
         bindings().RemoveAt(from);
         bindings().Insert(to, name, binding);
      });
      return true;
   }

   /// <summary>Renames a placeholder, also in the texts.</summary>
   /// <param name="old_name">Its name.</param>
   /// <param name="new_name">The new one.</param>
   /// <returns>How many texts changed.</returns>
   /// <exception cref="DocumentError">The name does not fit.</exception>
   public int rename(string old_name, string new_name)
   {
      check_exists(old_name);
      new_name = new_name.Trim();

      if (new_name.Length == 0)
      {
         throw new DocumentError(EMPTY_NAME);
      }

      if (data.child(PLACEHOLDERS)!.ContainsKey(new_name))
      {
         throw new DocumentError($"there is already a placeholder {{{new_name}}}");
      }

      int changed = 0;
      EditGroup.run("Rename placeholder", () => edit_checked("Rename placeholder", () =>
      {
         int place = bindings().IndexOf(old_name);
         object? binding = bindings()[old_name];
         bindings().RemoveAt(place);
         bindings().Insert(place, new_name, binding);
         changed = replace_in_texts($"{{{old_name}}}", $"{{{new_name}}}");
      }));
      return changed;
   }

   // -- terms -----------------------------------------------------------------------------------------------------

   /// <summary>Adds or changes a term.</summary>
   /// <param name="concept">What it stands for.</param>
   /// <param name="word">The word.</param>
   /// <param name="plural">Its plural, or null.</param>
   /// <exception cref="DocumentError">The term does not fit.</exception>
   public void set_term(string concept, string word, string? plural = null)
   {
      if (!concept_name().IsMatch(concept.Trim()))
      {
         throw new DocumentError($"a concept is a lower-case identifier, got {JsonText.repr(concept)}");
      }

      if (word.Length == 0)
      {
         throw new DocumentError("a term needs its word");
      }

      edit_checked("Term", () =>
      {
         if (data.child(TERMS) is null)
         {
            data[TERMS] = new JsonObject();
         }

         data.child(TERMS)![concept.Trim()] =
            plural is { Length: > 0 } ? new JsonObject { [ONE] = word, [MANY] = plural } : word;
      });
   }

   /// <summary>Removes a term nothing uses.</summary>
   /// <param name="concept">What it stands for.</param>
   /// <exception cref="DocumentError">Something uses it.</exception>
   public void remove_term(string concept)
   {
      string shown = JsonText.repr(concept);
      TermRow row = terms().FirstOrDefault(term => term.concept == concept) ??
                    throw new DocumentError($"no term {shown}");
      List<string> used = row.bindings.Select(name => $"placeholder {{{name}}}").Concat(uses(concept, true)).ToList();

      if (used.Count > 0)
      {
         throw new DocumentError($"term {shown} is still used: {string.Join(", ", used)}");
      }

      edit("Remove term", () =>
      {
         data.child(TERMS)!.Remove(concept);

         if (data.child(TERMS)!.Count == 0)
         {
            data.Remove(TERMS);
         }
      });
   }

   // -- helpers ---------------------------------------------------------------------------------------------------

   private void edit(string label, Action change) => project.manifest.edit(label, change);

   /// <summary>Runs an edit that may not break bindings that compile.</summary>
   private void edit_checked(string label, Action change)
   {
      bool was_right = problem is null;
      edit(label, () =>
      {
         change();

         if (was_right && problem is string reason)
         {
            throw new DocumentError(reason);
         }
      });
   }

   private (FieldTexts? texts, string? problem) compile()
   {
      try
      {
         RecordLayout layout = data.text(BATTLE) is string battle
            ? RecordLayout.of(BattleManifest.load(ManifestFiles.join(project.folder, battle))) : RecordLayout.engine;
         return (new FieldTexts(data, GameTexts.page_for(project.manifest.path), layout), null);
      }
      catch (ScriptError e)
      {
         return (null, e.full_text);
      }
      catch (Exception e) when (e is ManifestError or DocumentError or IOException)
      {
         return (null, e.Message);
      }
   }

   private JsonObject bindings()
   {
      if (data.child(PLACEHOLDERS) is null)
      {
         data[PLACEHOLDERS] = new JsonObject();
      }

      return data.child(PLACEHOLDERS)!;
   }

   private void check_exists(string name)
   {
      if (data.child(PLACEHOLDERS)?.ContainsKey(name) != true)
      {
         throw new DocumentError($"no placeholder {{{name}}}");
      }
   }

   private static JsonObject binding_of(string kind, object? value, JsonObject? extra)
   {
      if (!kinds.Contains(kind))
      {
         throw new DocumentError(
            $"a placeholder binds to one of {string.Join(", ", kinds)}, got {JsonText.repr(kind)}");
      }

      JsonObject binding = new() { [kind] = value };

      foreach ((string key, object? given) in extra ?? [])
      {
         if (key != extra_key(kind))
         {
            throw new DocumentError(
               $"a {kind} binding takes {extra_key(kind) ?? "no other keys"}, got {JsonText.repr(key)}");
         }

         if (given is not null)
         {
            binding[key] = given;
         }
      }

      return binding;
   }

   private int replace_in_texts(string old_text, string new_text)
   {
      int changed = 0;

      foreach (string source in project.sources.Where(name => project.document_of(name) is not null))
      {
         string text = project.text_of(source);
         string made = text;

         // From the last one on, so the places before it stay right.
         foreach ((int start, int length) in Enumerable.Reverse(literals(source, text)))
         {
            string literal = text.Substring(start, length);
            string replaced = literal.Replace(old_text, new_text);

            if (replaced != literal)
            {
               made = made.Remove(start, length).Insert(start, replaced);
               changed++;
            }
         }

         if (made != text)
         {
            project.set_text(source, made, "Rename placeholder");
         }
      }

      return changed;
   }

   /// <summary>The texts written in a source; none when it has a syntax error.</summary>
   private List<(int start, int length)> literals(string source, string text)
   {
      if (found_literals.TryGetValue(source, out var known) && known.text == text)
      {
         return known.places;
      }

      List<(int, int)> places = [];

      try
      {
         places.AddRange(new ScriptLexer(text, source, ScriptVmTable.of_engine().keywords).tokens()
                            .Where(token => token.kind == TokenKind.Text)
                            .Select(token => (token.start, literal().Match(text, token.start).Length)));
      }
      catch (ScriptError)
      {
         // The check of the scripts reports it.
      }

      found_literals[source] = (text, places);
      return places;
   }

   [GeneratedRegex(@"\G""(?:[^""\\\n]|\\.)*""")]
   private static partial Regex literal();

   /// <summary>A term in a text: {@concept} or {@concept:many}.</summary>
   [GeneratedRegex(@"\{@([a-z_][a-z0-9_]*)(?::[a-z]+)?\}")]
   private static partial Regex term_markup();

   [GeneratedRegex(@"^[a-z_][a-z0-9_]*\z")]
   private static partial Regex concept_name();
}
