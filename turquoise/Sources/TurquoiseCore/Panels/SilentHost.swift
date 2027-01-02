/// A window that isn't there: questions are answered from a queue, then by "cancel". Tests and the command line drive
/// panels with it.
public final class SilentHost: PanelHost
{
   /// The answer to a question that comes later.
   public enum Answer
   {
      case yes

      /// A text, a file, files on a line each, a folder, or the label of a button.
      case text(String)
      case save(SaveAnswer)

      /// Fills a form in, then accepts it.
      case form((Panel) throws -> Void)
   }

   private final class Waiting: WaitingWork
   {
      var work: (() -> Void)?

      init(_ work: @escaping () -> Void) { self.work = work }

      func cancel() { work = nil }
   }

   private var answers: [Answer] = []
   private var waiting: [Waiting] = []

   /// What was asked and told, oldest first.
   public private(set) var asked: [String] = []

   /// The text on the clipboard.
   public private(set) var copied = ""

   /// The windows opened for panels, oldest first.
   public private(set) var windows: [(title: String, panel: Panel)] = []

   /// The choices kept, by their keys.
   private var choices: [String: String] = [:]

   public init() {}

   /// Queues an answer.
   public func answer(_ answer: Answer) { answers.append(answer) }

   /// Runs the work that waits for its time.
   public func run_waiting()
   {
      let due = waiting
      waiting = []
      due.forEach { $0.work?() }
   }

   private func next(_ question: String) -> Answer?
   {
      asked.append(question)
      return answers.isEmpty ? nil : answers.removeFirst()
   }

   private func next_text(_ question: String) -> String?
   {
      guard case .text(let text) = next(question) else
      {
         return nil
      }

      return text
   }

   public func tell(_ title: String, _ message: String) { asked.append("\(title): \(message)") }

   public func confirm(_ title: String, _ question: String, action: String) -> Bool
   {
      guard case .yes = next("\(title): \(question)") else
      {
         return false
      }

      return true
   }

   public func ask_to_save(_ question: String) -> SaveAnswer
   {
      guard case .save(let answer) = next(question) else
      {
         return .cancel
      }

      return answer
   }

   public func ask_text(_ title: String, _ label: String, start: String) -> String?
   {
      return next_text("\(title): \(label)")
   }

   public func ask_color(_ title: String, start: Color8) -> Color8?
   {
      return next_text(title).flatMap { Color8(manifest: .string($0)) }
   }

   public func show_form(_ title: String, _ form: Panel, action: String) -> Bool
   {
      form.host = self

      guard case .form(let fill) = next(title) else
      {
         return false
      }

      do
      {
         try fill(form)
         return true
      }
      catch
      {
         asked.append(words(for: error))
         return false
      }
   }

   public func open_file(_ question: FileQuestion) -> String? { next_text(question.title) }

   /// Answered with a text of a path per line.
   public func open_files(_ question: FileQuestion) -> [String]
   {
      return next_text(question.title)?.split(separator: "\n").map(String.init) ?? []
   }

   public func open_folder(_ title: String, start: String?) -> String? { next_text(title) }

   public func ask_which(_ title: String, _ question: String, _ answers: [String]) -> Int?
   {
      return next_text("\(title): \(question)").flatMap(answers.firstIndex)
   }

   public func copy(_ text: String) { copied = text }
   public func remembered(_ key: String) -> String? { choices[key] }
   public func remember(_ value: String, for key: String) { choices[key] = value }

   public func show_window(_ title: String, _ panel: Panel)
   {
      panel.host = self
      windows.append((title, panel))
   }

   public func save_file(_ question: FileQuestion) -> String? { next_text(question.title) }

   public func later(_ seconds: Double, _ work: @escaping () -> Void) -> WaitingWork
   {
      let made = Waiting(work)
      waiting.append(made)
      return made
   }
}
