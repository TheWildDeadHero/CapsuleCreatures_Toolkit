using System.Numerics;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Effects;

/// <summary>A value of a point's function.</summary>
internal abstract record PureValue;

/// <summary>A number.</summary>
internal sealed record PureNumber(BigInteger number) : PureValue;

/// <summary>A local.</summary>
internal sealed record PureLocal(string name) : PureValue;

/// <summary>The value the function is given and changes.</summary>
internal sealed record PureGiven : PureValue;

/// <summary>Something that is read from the battle.</summary>
/// <param name="asks">Whether it is a "has".</param>
/// <param name="index">The ref's number, or the number of the kind of "has".</param>
/// <param name="subject">Who it is about.</param>
/// <param name="argument">Its argument.</param>
internal sealed record PureRead(bool asks, int index, int subject, int argument) : PureValue;

/// <summary>An operator with its values.</summary>
internal sealed record PureOperation(string op, IReadOnlyList<PureValue> values) : PureValue;

/// <summary>A call of a function.</summary>
internal sealed record PureCall(string name, IReadOnlyList<PureValue> values) : PureValue;

/// <summary>A statement of a point's function.</summary>
internal abstract record PureStatement;

/// <summary>Sets a local, and declares it the first time.</summary>
internal sealed record PureSet(string name, PureValue value, bool declares) : PureStatement;

/// <summary>Chooses between two bodies.</summary>
internal sealed record PureIf(PureValue condition, IReadOnlyList<PureStatement> then,
                              IReadOnlyList<PureStatement> other) : PureStatement;

/// <summary>Changes the given value.</summary>
internal sealed record PureModify(int mode, PureValue value) : PureStatement;

/// <summary>Ends the function.</summary>
internal sealed record PureReturn : PureStatement;

/// <summary>A point's function.</summary>
/// <param name="when">When it runs, or null for always.</param>
/// <param name="body">What it does.</param>
internal sealed record PureHandler(PureValue? when, IReadOnlyList<PureStatement> body)
{
   /// <summary>Whether the function reads a ref.</summary>
   /// <param name="index">The ref's number.</param>
   public bool reads(int index) => reads(when, index) || body.Any(statement => reads(statement, index));

   private static bool reads(PureStatement statement, int index)
   {
      return statement switch
      {
         PureSet set => reads(set.value, index), PureModify modify => reads(modify.value, index),
         PureIf choice => reads(choice.condition, index) ||
            choice.then.Concat(choice.other).Any(one => reads(one, index)),
         _ => false,
      };
   }

   private static bool reads(PureValue? value, int index)
   {
      return value switch
      {
         PureRead read => !read.asks && read.index == index,
         PureOperation operation => operation.values.Any(one => reads(one, index)),
         PureCall call => call.values.Any(one => reads(one, index)), _ => false,
      };
   }

   /// <summary>Reads something from a battle: whether it is a "has", its index, its subject and its argument.</summary>
   public delegate long Reader(bool asks, int index, int subject, int argument);

   /// <summary>What the function makes of a value.</summary>
   public long run(long value, Reader read)
   {
      PureRun run = new(read) { value = value };

      if (when is null || run.of(when) != 0)
      {
         run.body(body);
      }

      return run.value;
   }
}

/// <summary>A run of a point's function.</summary>
internal sealed class PureRun(PureHandler.Reader read)
{
   private readonly Dictionary<string, long> locals = [];

   /// <summary>The value so far.</summary>
   public long value { get; set; }

   /// <summary>Runs statements; says whether the function ended.</summary>
   public bool body(IReadOnlyList<PureStatement> statements)
   {
      foreach (PureStatement statement in statements)
      {
         switch (statement)
         {
            case PureSet set:
               locals[set.name] = of(set.value);
               break;

            case PureIf choice:
               if (body(of(choice.condition) != 0 ? choice.then : choice.other))
               {
                  return true;
               }

               break;

            case PureModify change:
               long by = of(change.value);
               value = change.mode switch
               {
                  0 => EffectNumbers.multiply_q8(value, by),
                  1 => EffectNumbers.saturated((BigInteger)value + by),
                  _ => by,
               };
               break;

            case PureReturn:
               return true;
         }
      }

      return false;
   }

   /// <summary>Computes a value.</summary>
   public long of(PureValue node)
   {
      return node switch
      {
         PureNumber number => (long)BigInteger.Max(long.MinValue, BigInteger.Min(long.MaxValue, number.number)),
         PureLocal local => locals[local.name],
         PureGiven => value,
         PureRead { asks: true } has => read(true, has.index, has.subject, has.argument) != 0 ? 1 : 0,
         PureRead get => EffectNumbers.saturated(read(false, get.index, get.subject, get.argument)),
         PureOperation operation => compute(operation),
         PureCall call => compute(call.name, call.values.Select(of).ToList()),
         _ => throw new InvalidOperationException(node.ToString()),
      };
   }

   private long compute(PureOperation node)
   {
      long first = of(node.values[0]);
      return node.op switch
      {
         "and" => first != 0 && of(node.values[1]) != 0 ? 1 : 0,
         "or" => first != 0 || of(node.values[1]) != 0 ? 1 : 0,
         "not" => first == 0 ? 1 : 0,
         "neg" => EffectNumbers.saturated(-(BigInteger)first),
         _ => EffectNumbers.apply(node.op, first, of(node.values[1])),
      };
   }

   private static long compute(string name, List<long> given)
   {
      return name switch
      {
         "min" => given.Min(), "max" => given.Max(),
         "clamp" => Math.Max(given[1], Math.Min(given[2], given[0])),
         "abs" => EffectNumbers.saturated(BigInteger.Abs(given[0])),
         "scale" => EffectNumbers.multiply_q8(given[0], given[1]),
         _ => given[1 + (int)Math.Max(0, Math.Min(given.Count - 2, given[0]))],
      };
   }
}

/// <summary>Turns a point's handler into a function.</summary>
/// <param name="compiler">Knows the names and takes the mistakes.</param>
internal sealed class PureBuilder(EffectCompiler compiler)
{
   private static readonly PureValue zero = new PureNumber(0);
   private readonly List<HashSet<string>> blocks = [[]];

   /// <summary>The function of a handler.</summary>
   public PureHandler handler(JsonObject node)
   {
      return new PureHandler(node.ContainsKey("when") ? value(node["when"]) : null, body(node.array("body")));
   }

   private bool knows(string name) => blocks.Any(block => block.Contains(name));

   private List<PureStatement> body(JsonArray? nodes)
   {
      blocks.Add([]);
      List<PureStatement> found = (nodes ?? []).objects().Select(statement).OfType<PureStatement>().ToList();
      blocks.RemoveAt(blocks.Count - 1);
      return found;
   }

   private PureStatement? statement(JsonObject node)
   {
      string? kind = node.text("stmt");

      switch (kind)
      {
         case "let":
            return let(node, node.text("name")!);

         case "assign":
            return assign(node, node.child("target")!.text("name"));

         case "if":
            return new PureIf(value(node["cond"]), body(node.array("then")), body(node.array("else")));

         case "modify":
            int mode = Math.Max(0, Battles.Checks.position(EffectActions.MODIFY_MODES, node["mode"]));
            return new PureModify(mode, node.text("mode") == "by" && EffectNumbers.of(node["value"]) is BigInteger times
                                     ? new PureNumber(times * EffectLimits.Q8_ONE)
                                     : value(node["value"]));

         case "return":
            return new PureReturn();

         case "comment":
            return null;

         default:
            compiler.error("pure", node, ("what", $"`{kind}`"));
            return null;
      }
   }

   private PureSet let(JsonObject node, string name)
   {
      if (knows(name))
      {
         compiler.error("redeclared", node, ("name", name));
      }

      PureValue first = value(node["value"]);
      blocks[^1].Add(name);
      return new PureSet(name, first, true);
   }

   private PureSet? assign(JsonObject node, string? name)
   {
      if (name is null)
      {
         compiler.error("pure", node, ("what", "writing a ref"));
         return null;
      }

      if (!knows(name))
      {
         compiler.error("undeclared", node, ("name", name));
         return null;
      }

      PureValue given = value(node["value"]);
      string op = node.text("op")!;
      return new PureSet(name, op == "=" ? given : new PureOperation(op[..1], [new PureLocal(name), given]), false);
   }

   private PureValue value(object? node, string? expected = null)
   {
      if (EffectNumbers.of(node) is BigInteger number)
      {
         return new PureNumber(EffectNumbers.saturated(number));
      }

      if (node is not JsonObject tree)
      {
         compiler.error("syntax", null, ("text", $"not an expression: {JsonText.repr(node)}"));
         return zero;
      }

      if (tree.text("dec") is string decimals)
      {
         return new PureNumber(EffectNumbers.decimal_q8(decimals));
      }

      if (tree.text("name") is string name)
      {
         return knows(name) ? new PureLocal(name) : new PureNumber(compiler.name_value(tree, expected).id ?? 0);
      }

      return tree.text("subject") is string who ? read("battler", who)
         : tree.text("ref") is string reference ? of_ref(tree, reference)
         : tree.text("call") is string call ? of_call(tree, call, tree.array("args")!, expected)
         : operation(tree, tree.text("op")!, tree.array("args")!);
   }

   private static PureRead read(string name, string who)
   {
      int subject = Battles.Checks.position(EffectRefs.BATTLERS, who);
      return subject >= 0
         ? new PureRead(false, Battles.Checks.position(EffectRefs.REFS, name), subject, 0)
         : throw new ManifestError($"{JsonText.repr(who)} is not in list");
   }

   private PureValue of_ref(JsonObject node, string name)
   {
      if (name == "value")
      {
         return new PureGiven();
      }

      string head = name.Split('.')[0];

      if (name.Contains('.') && head is not ("move" or "field" or "side") && !EffectRefs.BATTLERS.Contains(head))
      {
         return refused("point-subject", node, "name", head);
      }

      if (node.text("of") is string of && !EffectRefs.BATTLERS.Contains(of))
      {
         return refused("point-subject", node, "name", of);
      }

      return compiler.resolve(node) switch
      {
         null => zero,
         { form: RefForm.Has } has => new PureRead(true, has.first, has.subject, has.second),
         { form: RefForm.Role } => refused("pure", node, "what", "record roles"),
         { form: RefForm.ItemQuery } =>
            refused("pure", node, "what", $"{EffectRefs.TRANSFORMS_WITH}() (transformation rules)"),
         ResolvedRef get => new PureRead(false, Battles.Checks.position(EffectRefs.REFS, get.spec.name), get.subject,
                                         get.first),
      };
   }

   private PureValue refused(string code, JsonObject node, string field, string what)
   {
      compiler.error(code, node, (field, what));
      return zero;
   }

   private PureValue of_call(JsonObject node, string name, JsonArray arguments, string? expected)
   {
      if (!compiler.check_call(node, name, arguments.Count))
      {
         return zero;
      }

      if (EffectActions.DRAWING.Contains(name))
      {
         return refused("pure", node, "what", $"{name}() (it draws)");
      }

      if (name is not ("is_foe" or "is_ally"))
      {
         return new PureCall(name, arguments.Select(one => value(one, expected)).ToList());
      }

      List<PureValue> sides = [];

      foreach (object? one in arguments)
      {
         if ((one as JsonObject)?.text("subject") is not string who)
         {
            return refused("point-subject", node, "name", EffectFormatter.format_expression(one));
         }

         sides.Add(read("side", who));
      }

      return new PureOperation(name == "is_foe" ? "!=" : "==", sides);
   }

   private PureOperation operation(JsonObject node, string op, JsonArray arguments)
   {
      if (op is "not" or "neg")
      {
         return new PureOperation(op, [value(arguments[0])]);
      }

      PureValue left = value(arguments[0], arguments.Count > 1 ? compiler.static_kind(arguments[1]) : null);
      PureValue right = value(arguments[1], compiler.static_kind(arguments[0]));
      compiler.range_of(node);
      return new PureOperation(op, [left, right]);
   }
}
