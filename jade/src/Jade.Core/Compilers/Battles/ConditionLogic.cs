using System.Numerics;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Battles;

/// <summary>Writes the logic the fields of statuses, weathers and conditions stand for, as effect source.</summary>
internal static class ConditionLogic
{
   private const string INDENT = "   ";
   private const string START = "start";
   private const string ALREADY = "already";
   private const string END = "end";
   private const string SKIP = ConditionCompiler.SKIP;
   private static readonly IReadOnlyList<string> condition_texts = [START, ALREADY, END];

   /// <summary>The logic of a status.</summary>
   public static string of(StatusInfo status)
   {
      StatusTemplate template = status.template;
      List<string> handlers = [];
      bool counts = template.turns.high != 0;

      if (template.immune.Count > 0)
      {
         handlers.Add($"on try_start when {type_test(template.immune)} {{ immune; }}");
      }

      if (counts)
      {
         handlers.Add($"on start {{ holder.status_counter = between({template.turns.low}, " +
                      $"{template.turns.high}); }}");
      }

      List<(string? condition, string body)> branches = before_move(template, counts);

      if (branches.Count > 0)
      {
         handlers.Add($"on before_move {{ {chain(branches)} }}");
      }

      if (template.thaw_type is not null)
      {
         handlers.Add($"on damaging_hit when move.type == {quoted(template.thaw_type)} {{ cure holder; }}");
      }

      if (template.residual != 0)
      {
         bool grows = template.escalation_cap != 0;
         string grow = grows
            ? $"holder.status_aux = min(holder.status_aux + 1, {template.escalation_cap}); "
            : "";
         string share = $"holder.max_hp * {template.residual}{(grows ? " * holder.status_aux" : "")}";
         handlers.Add($"on residual {{ {grow}text residual; damage_hp holder max(1, {share} >> 8); }}");
      }

      List<string> leaving = [];

      if (template.escalation_cap != 0)
      {
         leaving.Add("holder.status_aux = 0;");
      }

      if (template.cured_on_switch)
      {
         leaving.Add("cure holder quiet;");
      }

      if (leaving.Count > 0)
      {
         handlers.Add($"on switch_out {{ {string.Join(' ', leaving)} }}");
      }

      return owner("status", status.source_name, handlers);
   }

   /// <summary>The logic of a weather.</summary>
   public static string of(WeatherInfo weather)
   {
      if (weather.residual == 0)
      {
         return "";
      }

      string when = weather.immune.Count > 0 ? $" when not ({type_test(weather.immune)})" : "";
      return owner("weather", weather.source_name,
                   [$"on field_residual{when} {{ text hurts; damage_hp holder max(1, holder.max_hp * " +
                    $"{weather.residual} >> 8); }}"]);
   }

   /// <summary>The logic of a creature's condition.</summary>
   public static string of(VolatileInfo one)
   {
      string me = quoted(one.source_name);
      string counter = $"holder.counter({me})";
      List<string> handlers = chain_handlers(one, counter);
      List<string> start = [];

      if (one.rolled is (int low, int high))
      {
         start.Add($"if value > 0 {{ {counter} = value; }} else {{ {counter} = between({low}, {high}); }}");
      }

      if (one.texts.ContainsKey(START))
      {
         start.Add(show(one, START));
      }

      if (start.Count > 0)
      {
         handlers.Add($"on start {{ {string.Join(' ', start)} }}");
      }

      handlers.AddRange(new[] { ALREADY, END }.Where(one.texts.ContainsKey)
                           .Select(slot => $"on {slot} {{ {show(one, slot)} }}"));

      if (one.rolled is not null)
      {
         handlers.Add($"on {(one.counts_before_move ? "before_move" : "residual")} {{ if {counter} == 0 " +
                      $"{{ vol_off holder {me}; }} else {{ {counter} -= 1; }} }}");
      }

      if (one.skip is (int n, int m))
      {
         IEnumerable<string?> tests = [one.rolled is null ? null : $"holder.has({me})", odds_test((n, m))];
         string when = string.Join(" and ", tests.OfType<string>());
         handlers.Add($"on before_move{(when.Length > 0 ? " when " + when : "")} {{ {show(one, SKIP)} stop; }}");
      }

      return owner("volatile", one.source_name, handlers);
   }

   /// <summary>The logic of a condition that only shows texts.</summary>
   public static string of_texts(string kind, ConditionInfo one)
   {
      return owner(kind, one.source_name,
                   condition_texts.Where(one.texts.ContainsKey).Select(slot => $"on {slot} {{ {show(one, slot)} }}")
                      .ToList());
   }

   /// <summary>A name as effect source writes it.</summary>
   public static string quoted(string name) => JsonText.format_flat(name);

   private static List<string> chain_handlers(VolatileInfo one, string counter)
   {
      if (one.chain is not ChainInfo chain)
      {
         return [];
      }

      string table = string.Join(", ", Enumerable.Range(1, chain.cap).Select(k => BigInteger.Pow(chain.den, k)));
      string roll = $"let n = {counter}; if n > 0 and not chance(1, pick(n - 1, {table})) {{ {counter} = 0; fail; }} " +
         $"{counter} = min(n + 1, {chain.cap});";
      List<string> handlers = [$"on try_start {{ {roll} }}", $"on already {{ {roll} }}"];

      if (chain.kept_by is not null)
      {
         handlers.Add($"on before_move when not move.has({quoted(chain.kept_by)}) {{ {counter} = 0; }}");
      }

      return handlers;
   }

   private static List<(string?, string)> before_move(StatusTemplate template, bool counts)
   {
      List<(string?, string)> branches = [];

      if (template.thaw_flag is not null)
      {
         branches.Add(($"move.has({quoted(template.thaw_flag)})", "cure holder;"));
      }

      if (counts)
      {
         branches.Add((null, "if holder.status_counter > 0 { holder.status_counter -= 1; } " +
                             "if holder.status_counter == 0 { cure holder; } else { text skip; stop; }"));
         return branches;
      }

      foreach (((int n, int m), string body) in new[]
               { (template.cure, "cure holder;"), (template.skip, "text skip; stop;") })
      {
         if (n == 0)
         {
            continue;
         }

         branches.Add((odds_test((n, m)), body));

         // After a branch that is always taken, the next one never runs.
         if (n >= m)
         {
            break;
         }
      }

      return branches;
   }

   private static string chain(List<(string? condition, string body)> branches)
   {
      return string.Join(' ', branches.Select((branch, i) => branch.condition is null
         ? i == 0 ? branch.body : $"else {{ {branch.body} }}"
         : $"{(i == 0 ? "if" : "else if")} {branch.condition} {{ {branch.body} }}"));
   }

   private static string owner(string kind, string name, IReadOnlyCollection<string> handlers)
   {
      return handlers.Count == 0
         ? ""
         : $"{kind} {quoted(name)} {{\n{string.Join('\n', handlers.Select(handler => INDENT + handler))}\n}}\n";
   }

   private static string type_test(IEnumerable<string> types)
   {
      return string.Join(" or ", types.Select(type => $"holder.has_type({quoted(type)})"));
   }

   private static string? odds_test((int n, int m) odds) => odds.n >= odds.m ? null : $"chance({odds.n}, {odds.m})";

   private static string show(ConditionInfo one, string slot)
   {
      ConditionText text = one.texts[slot];
      return text.message is null ? $"text {quoted(slot)};" : $"say {quoted(text.message)} at holder;";
   }
}
