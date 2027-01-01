using System.Text;
using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Scripts;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Scripts;

/// <summary>Declaring and renaming what the scripts name.</summary>
public sealed partial class ScriptProject
{
   /// <summary>Tokens from a statement's first word to the name it takes, and from "{" back to "script".</summary>
   private const int NAME_AHEAD = 2;

   private const string SCRIPT = "script";

   /// <summary>The kinds of names the battle data uses.</summary>
   private static readonly string[] followed_kinds = [SCRIPT, "flag", "var"];

   /// <summary>Adds a flag or variable at the end of a source.</summary>
   /// <param name="source">The source.</param>
   /// <param name="wanted">What to declare.</param>
   /// <returns>The line added.</returns>
   /// <exception cref="DocumentError">The name or a value does not fit.</exception>
   public string declare(string source, ScriptDeclaration wanted)
   {
      if (!sources.Contains(source))
      {
         throw new DocumentError($"{source} is not a source");
      }

      string shown = JsonText.repr(wanted.name);

      if (!is_free_word(wanted.name))
      {
         throw new DocumentError($"{shown} is not a valid name (letters, digits, _; not a keyword)");
      }

      if (!lifetimes.Contains(wanted.lifetime))
      {
         throw new DocumentError($"lifetime must be one of {string.Join(", ", lifetimes)}");
      }

      if (check().find(wanted.name) is not null)
      {
         throw new DocumentError($"{shown} is declared already");
      }

      if (wanted.is_variable && !types.Contains(wanted.type))
      {
         throw new DocumentError($"type must be one of {string.Join(", ", types)}");
      }

      string range = wanted.range is (long lowest, long highest) ? $" {lowest}..{highest}" : "";
      string line = wanted.is_variable ? $"var {wanted.name} : {wanted.type} {wanted.lifetime}{range};"
         : wanted.lifetime == lifetimes[0] ? $"flag {wanted.name};" : $"flag {wanted.name} : {wanted.lifetime};";
      string text = text_of(source);
      set_text(source, $"{text}{(text.Length > 0 && !text.EndsWith('\n') ? "\n" : "")}{line}\n",
               $"Declare {wanted.name}");
      return line;
   }

   /// <summary>Renames a declaration everywhere, also in the battle data that names it.</summary>
   /// <param name="old_name">Its name.</param>
   /// <param name="new_name">The new one.</param>
   /// <returns>How many places changed.</returns>
   /// <exception cref="DocumentError">One of the names does not fit, or a source has a syntax error.</exception>
   public int rename(string old_name, string new_name)
   {
      if (!is_free_word(new_name))
      {
         throw new DocumentError($"{JsonText.repr(new_name)} is not a valid name");
      }

      ScriptCheck now = check();

      if (now.find(old_name) is not ScriptName { kind: not "map" } found)
      {
         throw new DocumentError(
            $"{JsonText.repr(old_name)} is not a declared script, flag, variable, constant or native");
      }

      if (now.find(new_name) is not null)
      {
         throw new DocumentError($"{JsonText.repr(new_name)} is declared already");
      }

      int count = 0;
      EditGroup.run($"Rename {old_name}", () =>
      {
         count = replace($"Rename {old_name}", tokens => uses_of(tokens, old_name).Select(i => (tokens[i], new_name)));

         count += follow_in_battle(found.kind, old_name, new_name).Count;
      });
      return count;
   }

   /// <summary>
   /// Renames what belongs to other data (a field action, an item) in the statements that take such a name, and names
   /// the compiler derives from it.
   /// </summary>
   /// <param name="where">The statements.</param>
   /// <param name="old_name">The name.</param>
   /// <param name="new_name">The new one.</param>
   /// <param name="derived">Names made of the old one, with the new ones.</param>
   /// <returns>How many places changed.</returns>
   public int rename_in_statements(StatementName where, string old_name, string new_name,
                                   IReadOnlyList<(string old_name, string new_name)>? derived = null)
   {
      return replace($"Rename {old_name}", tokens =>
         names_in(tokens, where).Where(token => token.text == old_name).Select(token => (token, new_name))
                                .Concat((derived ?? []).SelectMany(pair => uses_of(tokens, pair.old_name).Select(
                                                                      i => (tokens[i], pair.new_name)))));
   }

   /// <summary>The names other data gives the statements of a game's scripts, renamed in the open documents.</summary>
   /// <param name="path">The scripts manifest.</param>
   /// <param name="workspace">The open documents.</param>
   /// <param name="where">The statements.</param>
   /// <param name="old_name">The name.</param>
   /// <param name="new_name">The new one.</param>
   /// <param name="derived">Names made of the old one, with the new ones.</param>
   /// <returns>What changed.</returns>
   internal static ScriptFollowing follow(string path, Workspace workspace, StatementName where, string old_name,
                                          string new_name,
                                          IReadOnlyList<(string old_name, string new_name)>? derived = null)
   {
      ScriptProject project;

      try
      {
         project = open(path, workspace);
      }
      catch (DocumentError)
      {
         return new ScriptFollowing([], []);
      }

      try
      {
         Dictionary<string, string> before = project.known_texts();
         project.rename_in_statements(where, old_name, new_name, derived);
         List<string> changed = project.sources.Where(source => before.TryGetValue(source, out string? text) &&
                                                                text != project.text_of(source)).Distinct().ToList();
         return new ScriptFollowing(
            changed.Select(source => $"{source} ({changed_lines(before[source], project.text_of(source))})").ToList(),
            changed.Select(source => project.document_of(source)!).ToList());
      }
      finally
      {
         project.close();
      }
   }

   /// <summary>Lets the battle data that names a script, flag or variable follow its new name.</summary>
   /// <returns>The places changed.</returns>
   private List<string> follow_in_battle(string kind, string old_name, string new_name)
   {
      if (!followed_kinds.Contains(kind) || manifest.data.text("battle") is not string relative ||
          Path.Combine(folder, relative) is var path && !File.Exists(path))
      {
         return [];
      }

      object holder = new();

      try
      {
         BattleProject battle = BattleProject.open(path, workspace, holder);
         List<string> found = [];

         if (follow(null).Count > 0)
         {
            battle.structure.edit($"Follow the scripts' rename of {old_name}", () => found = follow(new_name));
            workspace.adopt(battle.structure, owner);
            followers[battle.structure.path] = battle.structure;
         }

         return found;

         List<string> follow(string? name)
         {
            JsonObject data = battle.merged();
            return kind == SCRIPT ? StructureWords.follow_script(data, old_name, name)
               : StructureWords.follow_game_name(data, kind, old_name, name);
         }
      }
      catch (DocumentError)
      {
         return [];   // The Battle page reports data that cannot be opened.
      }
      finally
      {
         workspace.release(holder);
      }
   }

   private static int changed_lines(string before, string after)
   {
      return before.Split('\n').Zip(after.Split('\n')).Count(pair => pair.First != pair.Second);
   }

   private static bool is_free_word(string name)
   {
      return ScriptContext.is_name(name) && !ScriptVmTable.of_engine().keywords.Contains(name);
   }

   private int replace(string label, Func<IReadOnlyList<ScriptToken>, IEnumerable<(ScriptToken, string)>> find)
   {
      Dictionary<string, string> changed = [];
      int count = 0;

      foreach ((string source, string text) in known_texts())
      {
         List<ScriptToken> tokens;

         try
         {
            tokens = new ScriptLexer(text, source, ScriptVmTable.of_engine().keywords).tokens();
         }
         catch (ScriptError e)
         {
            throw new DocumentError($"fix the syntax error first: {e.full_text}");
         }

         StringBuilder made = new();
         int last = 0;

         foreach ((ScriptToken token, string name) in find(tokens).OrderBy(change => change.Item1.start))
         {
            made.Append(text, last, token.start - last).Append(name);
            last = token.start + token.text.Length;
            count++;
         }

         if (last > 0)
         {
            changed[source] = made.Append(text, last, text.Length - last).ToString();
         }
      }

      EditGroup.run(label, () =>
      {
         foreach ((string source, string text) in changed)
         {
            set_text(source, text, label);
         }
      });
      return count;
   }

   private static IEnumerable<ScriptToken> names_in(IReadOnlyList<ScriptToken> tokens, StatementName where)
   {
      for (int i = 0; i + NAME_AHEAD < tokens.Count; i++)
      {
         if (tokens[i].kind != TokenKind.Name || tokens[i].text != where.word ||
             !where.kinds.Contains(tokens[i + 1].text))
         {
            continue;
         }

         int place = i + NAME_AHEAD;

         if (where.mark is not null)
         {
            while (place < tokens.Count - 1 && tokens[place].text != ";" &&
                   !(tokens[place].kind == TokenKind.Name && tokens[place].text == where.mark))
            {
               place++;
            }

            place = place < tokens.Count - 1 && tokens[place].text != ";" ? place + 1 : -1;
         }

         if (place >= 0)
         {
            yield return tokens[place];
         }
      }
   }

   /// <summary>The tokens that name a declaration: no labels, maps, game variants and parameters.</summary>
   private static List<int> uses_of(IReadOnlyList<ScriptToken> tokens, string name)
   {
      List<int> found = [];
      int depth = 0;
      int? body = null;
      bool is_list_of_others = false;

      for (int i = 0; i < tokens.Count; i++)
      {
         ScriptToken token = tokens[i];
         string? before = i > 0 ? tokens[i - 1].text : null;
         string? keyword = i >= NAME_AHEAD ? tokens[i - NAME_AHEAD].text : null;

         if (token.kind == TokenKind.Symbol)
         {
            switch (token.text)
            {
               case "{":
                  body ??= keyword == "script" ? depth : null;
                  depth++;
                  break;

               case "}":
                  depth--;
                  body = depth == body ? null : body;
                  break;

               case "(" when before == "game" || body is null && keyword == "native":
                  is_list_of_others = true;
                  break;

               case ")":
                  is_list_of_others = false;
                  break;
            }

            continue;
         }

         bool is_label = i + 1 < tokens.Count && tokens[i + 1].text == ":" &&
                         before is (null or ";" or "{" or "}");

         if (token.kind == TokenKind.Name && token.text == name && !is_list_of_others &&
             before is not ("goto" or "map_scripts") && !is_label)
         {
            found.Add(i);
         }
      }

      return found;
   }
}
