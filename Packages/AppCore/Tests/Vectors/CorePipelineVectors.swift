// The vectors are recorded on macOS; on Linux the Rust core checks the same files
// (core-rust-linux.yml).
#if canImport(Darwin)

  import CoreKit
  import Foundation
  import Testing

  @testable import CorePipeline

  /// The pipeline vectors: graphs of steps — some fail, some fail only the first time, some wait
  /// on a step that does not exist or on each other — run once, retried and run again; for every
  /// step of every run, the order of what happened to it, its value and why it failed or was
  /// skipped. Every key is lower-case letters and underscores.
  ///
  /// Steps run side by side, so only what does not depend on the scheduler is recorded: the
  /// sequence of each step, never the order between steps. The graphs are drawn so that a step
  /// waits on at most one step that can fail, which makes the step a skip names certain.
  @Suite("CorePipeline vectors")
  struct CorePipelineVectors {
    struct SplitMix {
      var state: UInt64
      mutating func next() -> UInt64 {
        state &+= 0x9E37_79B9_7F4A_7C15
        var z = state
        z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
        z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
        return z ^ (z >> 31)
      }
      mutating func below(_ bound: Int) -> Int { Int(next() % UInt64(bound)) }
    }

    struct VectorFailure: Error {}

    /// Counts the calls of each step: a step that fails only the first time succeeds afterwards.
    actor Calls {
      private var counts: [String: Int] = [:]
      func next(_ step: String) -> Int {
        counts[step, default: 0] += 1
        return counts[step]!
      }
    }

    struct Node {
      var id: String
      var dependsOn: [String]
      /// «ok», «fail» (always) or «flaky» (the first call only).
      var behavior: String
    }

    /// A graph: steps that wait on earlier ones, at most one of them able to fail; now and then a
    /// step that waits on a step nobody has, and a pair that waits on each other.
    static func graph(seed: UInt64) -> [Node] {
      var rng = SplitMix(state: seed)
      var nodes: [Node] = []
      var fallible: Set<String> = []
      let count = 3 + rng.below(6)
      for index in 0..<count {
        let id = "s\(index)"
        let behavior = ["ok", "ok", "ok", "fail", "flaky"][rng.below(5)]
        var deps: [String] = []
        var tookFallible = false
        for earlier in nodes.shuffledBy(&rng) where rng.below(3) == 0 {
          if fallible.contains(earlier.id) {
            if tookFallible { continue }
            tookFallible = true
          }
          deps.append(earlier.id)
        }
        if !tookFallible, rng.below(8) == 0 {
          deps.insert("nowhere", at: rng.below(deps.count + 1))
          tookFallible = true
        }
        if behavior != "ok" || tookFallible { fallible.insert(id) }
        nodes.append(Node(id: id, dependsOn: deps, behavior: behavior))
      }
      if rng.below(3) == 0 {
        let base = nodes.first { !fallible.contains($0.id) }.map { [$0.id] } ?? []
        nodes.append(Node(id: "c0", dependsOn: base + ["c1"], behavior: "ok"))
        nodes.append(Node(id: "c1", dependsOn: ["c0"], behavior: "ok"))
        nodes.append(Node(id: "after", dependsOn: ["c1"] + base, behavior: "ok"))
      }
      return nodes
    }

    static func steps(_ nodes: [Node], calls: Calls) -> [PipelineStep] {
      nodes.enumerated().map { index, node in
        PipelineStep(StepID(node.id), dependsOn: node.dependsOn.map { StepID($0) }) { inputs in
          let call = await calls.next(node.id)
          if node.behavior == "fail" || (node.behavior == "flaky" && call == 1) {
            throw VectorFailure()
          }
          var value = 1000 * (index + 1)
          for dep in node.dependsOn { value += try inputs.value(of: StepID(dep), as: Int.self) }
          return value
        }
      }
    }

    /// Runs the graph: run 1, a retry inside it, run 2; then what happened to every step.
    static func play(_ nodes: [Node], retry: String?) async -> [[String: Any]] {
      let pipeline = ComputePipeline(
        steps: steps(nodes, calls: Calls()),
        clock: FixedClock(Date(timeIntervalSince1970: 1_790_000_000)))
      await pipeline.run(id: RunID(1))
      await pipeline.idle()
      if let retry { await pipeline.retry(StepID(retry)) }
      await pipeline.idle()
      await pipeline.run(id: RunID(2))
      await pipeline.idle()
      await pipeline.finish()
      var seen: [PipelineEvent] = []
      for await event in pipeline.events { seen.append(event) }
      return [RunID(1), RunID(2)].map { run in
        let mine = seen.filter { $0.runID == run }
        let final: [String: StepOutcome] = Dictionary(
          mine.filter { $0.outcome.isFinal }.map { ($0.stepID.rawValue, $0.outcome) },
          uniquingKeysWith: { $1 })
        return [
          "run": Int(run.rawValue),
          "steps": nodes.map { node -> [String: Any] in
            let events = mine.filter { $0.stepID.rawValue == node.id }
            let outcomes = events.map { event -> String in
              if case .skipped(let broken) = event.outcome {
                return "skipped:\(broken.rawValue)"
              }
              return event.outcome.kind.rawValue
            }
            var failure: Any = NSNull()
            if case .failed(let why)? = final[node.id] { failure = why.type }
            let value: Any = final[node.id]?.value(as: Int.self).map { $0 as Any } ?? NSNull()
            return ["id": node.id, "outcomes": outcomes, "value": value, "failure": failure]
          },
        ]
      }
    }

    @Test func graphs() async throws {
      var cases: [[String: Any]] = []
      for seed: UInt64 in 1...40 {
        let nodes = Self.graph(seed: seed)
        let retries: [String?] = [
          nil, nodes.first { $0.behavior == "flaky" }?.id ?? nodes.first?.id, "nowhere",
        ]
        for retry in retries {
          let first = await Self.play(nodes, retry: retry)
          // The same graph run again gives the same: nothing recorded depends on the scheduler.
          let data = try JSONSerialization.data(withJSONObject: first, options: [.sortedKeys])
          for _ in 0..<4 {
            let again = await Self.play(nodes, retry: retry)
            #expect(
              try JSONSerialization.data(withJSONObject: again, options: [.sortedKeys]) == data)
          }
          cases.append([
            "input": [
              "steps": nodes.map {
                ["id": $0.id, "depends_on": $0.dependsOn, "behavior": $0.behavior]
              },
              "retry": retry.map { $0 as Any } ?? NSNull(),
            ],
            "expected": first,
          ])
        }
      }
      try VectorFile.check("CorePipeline/graphs", cases: cases)
    }
  }

  extension Array {
    fileprivate func shuffledBy(_ rng: inout CorePipelineVectors.SplitMix) -> [Element] {
      var a = self
      guard a.count > 1 else { return a }
      for i in stride(from: a.count - 1, to: 0, by: -1) { a.swapAt(i, rng.below(i + 1)) }
      return a
    }
  }

#endif
