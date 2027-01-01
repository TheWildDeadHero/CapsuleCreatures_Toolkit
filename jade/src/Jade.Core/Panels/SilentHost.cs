namespace Jade.Core.Panels;

/// <summary>
/// A window that isn't there: questions are answered from a queue, then by "cancel". Tests and the command line drive
/// panels with it.
/// </summary>
public sealed class SilentHost : IPanelHost
{
   private readonly Queue<object?> answers = [];

   /// <summary>What was asked and told, oldest first.</summary>
   public List<string> asked { get; } = [];

   /// <summary>The ticks of the timers running now.</summary>
   public List<Action> timers { get; } = [];

   /// <summary>The text last copied, or null.</summary>
   public string? copied { get; private set; }

   /// <summary>Queues the answer to a question that comes later (a form's answer may be an action that fills it).</summary>
   public SilentHost answer(object? value)
   {
      answers.Enqueue(value);
      return this;
   }

   /// <inheritdoc/>
   public Task tell(string title, string message)
   {
      asked.Add($"{title}: {message}");
      return Task.CompletedTask;
   }

   /// <inheritdoc/>
   public Task<bool> confirm(string title, string question, string action)
   {
      return Task.FromResult(next($"{title}: {question}") is true);
   }

   /// <inheritdoc/>
   public Task<bool?> ask_to_save(string question) => Task.FromResult(next(question) as bool?);

   /// <inheritdoc/>
   public Task<string?> ask_text(string title, string label, string start = "")
   {
      return Task.FromResult(next($"{title}: {label}") as string);
   }

   /// <inheritdoc/>
   public Task<int?> ask_choice(string title, string label, IReadOnlyList<string> choices, int start = 0)
   {
      return Task.FromResult(next($"{title}: {label}") as int?);
   }

   /// <inheritdoc/>
   public Task<bool> show_form(string title, Panel form, string action, Func<bool>? can_accept = null)
   {
      form.host = this;
      object? given = next(title);

      // An action stands for what the user fills in before accepting.
      if (given is Action<Panel> fill)
      {
         fill(form);
         given = true;
      }

      return Task.FromResult(given is true && can_accept?.Invoke() != false);
   }

   /// <inheritdoc/>
   public Task<string?> open_file(FileQuestion question) => Task.FromResult(next(question.title) as string);

   /// <inheritdoc/>
   public Task<IReadOnlyList<string>> open_files(FileQuestion question)
   {
      return Task.FromResult(next(question.title) as IReadOnlyList<string> ?? []);
   }

   /// <inheritdoc/>
   public Task<string?> save_file(FileQuestion question) => Task.FromResult(next(question.title) as string);

   /// <inheritdoc/>
   public Task<string?> open_folder(string title) => Task.FromResult(next(title) as string);

   /// <inheritdoc/>
   public IDisposable repeat(TimeSpan interval, Action tick)
   {
      timers.Add(tick);
      return new Ending(() => timers.Remove(tick));
   }

   /// <inheritdoc/>
   public Task<T> background<T>(Func<T> work) => Task.FromResult(work());

   /// <inheritdoc/>
   public IDisposable play_sound(string wav_path)
   {
      asked.Add($"play {wav_path}");
      return new Ending(() => { });
   }

   /// <inheritdoc/>
   public void copy_text(string text) => copied = text;

   /// <inheritdoc/>
   public void open_outside(string target) => asked.Add($"open {target}");

   private object? next(string question)
   {
      asked.Add(question);
      return answers.TryDequeue(out object? value) ? value : null;
   }
}

/// <summary>Runs an action when it is disposed.</summary>
/// <param name="end">The action.</param>
public sealed class Ending(Action end) : IDisposable
{
   private Action? end = end;

   /// <inheritdoc/>
   public void Dispose()
   {
      Interlocked.Exchange(ref end, null)?.Invoke();
   }
}
