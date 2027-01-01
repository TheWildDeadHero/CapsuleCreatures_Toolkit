using Jade.Core.Compilers.Battles;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Extensions;

/// <summary>Checks the steps an alias runs.</summary>
internal static class VmSteps
{
   private const string BATTLE = "battle";
   private const string COMPARE = "compare";
   private const string TARGET = "target";
   private const string REF = "ref";
   private const string ALU = "alu";
   private const string WHEN = "when";

   private static readonly string[] both = [BATTLE, "anim"];
   private static readonly string[] ref_parameters = [REF, "flag", "a", "b", "dest", "src"];
   private static readonly string[] compares = ["equal", "not_equal", "greater", "less", "common_bits",
                                                "no_common_bits"];
   private static readonly string[] alus = ["set", "add", "sub", "or", "bic"];
   private static readonly string[] whens = ["equal", "not_equal"];
   private static readonly long[] widths = [1, 2, 4];

   // What an operand can be in a step; the other types can't be used there.
   private static readonly Dictionary<string, string> argument_types = new()
   {
      ["u8"] = "U8", ["s8"] = "S8", ["u16"] = "U16", ["s16"] = "S16", ["u32"] = "U32", ["code"] = "Code", [REF] = "Ref",
      ["battler"] = "U8", ["string"] = "U16",
   };

   private static readonly Dictionary<string, Step> steps = new()
   {
      ["nop"] = new([], both), ["jump"] = new([TARGET], both),
      ["jump_if"] = new([COMPARE, REF, "value", TARGET], both) { has_width = true },
      ["jump_if_bytes"] = new(["a", "b", "size", TARGET], both) { mode = WHEN },
      ["call"] = new([TARGET], [BATTLE]), ["return"] = new([], [BATTLE]), ["end"] = new([], [BATTLE]),
      ["yield"] = new([], both), ["pause"] = new(["frames"], [BATTLE]),
      ["pause_if_set"] = new(["flag", "frames"], [BATTLE]),
      ["wait_until"] = new([COMPARE, REF, "value"], both) { has_width = true }, ["hold"] = new([], both),
      ["modify"] = new([REF, "value"], both) { has_width = true, mode = ALU },
      ["copy"] = new(["dest", "src", "size"], both),
   };

   private sealed record Step(string[] parameters, string[] machines)
   {
      public bool has_width { get; init; }

      public string? mode { get; init; }
   }

   /// <summary>Checks a command's steps.</summary>
   /// <exception cref="ManifestError">One of them is wrong.</exception>
   public static void check(VmOp op, VmManifest manifest)
   {
      string label = $"{manifest.file}: op {op.name}";

      foreach (JsonObject one in op.steps)
      {
         string name = one.text("op") ?? "";

         if (!steps.TryGetValue(name, out Step? step))
         {
            throw new ManifestError($"{label}: unknown step {JsonText.repr(one.get("op"))}");
         }

         if (!step.machines.Contains(manifest.vm))
         {
            throw new ManifestError($"{label}: the {manifest.vm} VM does not run step {Checks.quote(name)}");
         }

         check_arguments(op, manifest, step, one);
         check_mode(step, one, $"{label}: step {name}");
      }
   }

   /// <summary>A step as a line.</summary>
   public static string text_of(JsonObject step)
   {
      IEnumerable<string> extra = ((string[])["width", ALU, WHEN]).Where(step.ContainsKey)
         .Select(key => $" {key} {Checks.shown(step[key])}");
      IEnumerable<string> arguments = (step.child("args") ?? []).Select(
         one => $"{one.Key}={one.Value as string ?? new JsonLayout(null, true).format(one.Value)}");
      return $"{Checks.shown(step.get("op"))}{string.Concat(extra)}: {string.Join(", ", arguments)}";
   }

   private static void check_arguments(VmOp op, VmManifest manifest, Step step, JsonObject given)
   {
      string label = $"{manifest.file}: op {op.name}: step {given.text("op")}";
      JsonObject arguments = VmManifestReader.part(given, "args", label);

      if (arguments.Keys.FirstOrDefault(key => !step.parameters.Contains(key)) is string other)
      {
         throw new ManifestError($"{label} has no parameter {Checks.quote(other)}");
      }

      foreach (string name in step.parameters)
      {
         if (!arguments.TryGetValue(name, out object? value))
         {
            throw new ManifestError($"{label} needs {Checks.quote(name)}");
         }

         check_argument(op, manifest, name, value);
      }
   }

   private static void check_mode(Step step, JsonObject given, string label)
   {
      if (step.has_width && !widths.Contains(given.get("width", 1L) as long? ?? 0))
      {
         throw new ManifestError($"{label}: width must be one of ({string.Join(", ", widths)})");
      }

      string[]? modes = step.mode switch { ALU => alus, WHEN => whens, _ => null };

      if (modes is not null && Checks.position(modes, given.get(step.mode!)) < 0)
      {
         throw new ManifestError($"{label}: {step.mode} must be one of {string.Join(", ", modes)}");
      }
   }

   private static void check_argument(VmOp op, VmManifest manifest, string parameter, object? value)
   {
      string label = $"{manifest.file}: op {op.name}: {parameter}";

      switch (value)
      {
         case string name:
            check_operand(op, parameter, name, label);
            return;
         case JsonObject given when given.TryGetValue(REF, out object? target):
            check_target(manifest, target, label);
            return;
         case JsonObject given when given.TryGetValue("const", out object? constant):
            check_constant(parameter, constant, label);
            return;
         default:
            throw new ManifestError($"{label}: {JsonText.repr(value)} is neither an operand name, a const nor a ref");
      }
   }

   private static void check_operand(VmOp op, string parameter, string name, string label)
   {
      VmOperand found = op.operands.FirstOrDefault(one => one.name == name) ??
                        throw new ManifestError($"{label}: no operand named {Checks.quote(name)}");

      if (!argument_types.TryGetValue(found.type, out string? type) || found.at is null)
      {
         throw new ManifestError($"{label}: operand {Checks.quote(name)} ({found.type}) cannot be a step argument");
      }

      if (ref_parameters.Contains(parameter) && type != "Ref")
      {
         throw new ManifestError($"{label}: operand {Checks.quote(name)} must be a ref");
      }

      if (parameter == TARGET && type != "Code")
      {
         throw new ManifestError($"{label}: operand {Checks.quote(name)} must be code");
      }
   }

   private static void check_target(VmManifest manifest, object? target, string label)
   {
      if (target is JsonObject made)
      {
         VmManifestReader.check_ref(made);
      }
      else if (target is not string name || !manifest.refs.Contains(name))
      {
         throw new ManifestError($"{label}: no ref named {JsonText.repr(target)} in the manifest's refs");
      }
   }

   private static void check_constant(string parameter, object? constant, string label)
   {
      const long MOST = 0xFFFFFFFF;
      long number = constant is long given ? given : parameter == COMPARE ? Checks.position(compares, constant) : -1;

      if (number is < 0 or > MOST)
      {
         throw new ManifestError($"{label}: constant {JsonText.repr(constant)} out of range");
      }

      if (parameter == TARGET || ref_parameters.Contains(parameter))
      {
         throw new ManifestError($"{label}: a constant {parameter} must be given as a ref");
      }
   }
}
