namespace Jade.Core.Assets.Screens.Plans;

/// <summary>Something a check of a plan found.</summary>
/// <param name="is_error">Whether the plan cannot work; otherwise it is a warning.</param>
/// <param name="where">The part of the plan.</param>
/// <param name="message">What is wrong.</param>
public sealed record PlanProblem(bool is_error, string where, string message)
{
   /// <summary>The problem in one line.</summary>
   public override string ToString() => $"{(is_error ? "error" : "warning")}: {where}: {message}";
}
