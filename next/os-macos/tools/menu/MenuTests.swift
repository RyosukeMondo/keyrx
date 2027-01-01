import Foundation

@main
struct MenuTests {
    static func main() {
        let key = String(repeating: "d", count: 64)
        let link = "http://127.0.0.1:34567/#\(key)"
        precondition(viewURL(Data((link + "\n").utf8))?.absoluteString == link)
        for invalid in ["", "file:///tmp/test", "http://localhost:1234/#\(key)",
                        "http://127.0.0.1:0/#\(key)", "http://127.0.0.1:123/#bad",
                        "http://127.0.0.1:123/?a#\(key)", "http://x@127.0.0.1:123/#\(key)"] {
            precondition(viewURL(Data(invalid.utf8)) == nil)
        }
        func view(_ mode: String = "remapping", _ state: String = "held",
                  held: Int = 1, problem: String? = nil) -> Display {
            let status = Status(mode: mode, version: "1", profile: nil, keyboards_held: held,
                                keyboards: [Board(name: "Test", state: state, problem: problem)],
                                running: Running(rules: 10, on_trial: false), recording: false,
                                other_remappers: nil, session: "present")
            return status.display
        }
        var grant = GrantCheck()
        let now = Date()
        for state in [Display.active, .emergency, .fault, .loading, .stopped, .paused] {
            precondition(!grant.due(state, at: now))
        }
        precondition(grant.due(.permission, at: now))
        precondition(!grant.due(.permission, at: now.addingTimeInterval(14)))
        precondition(grant.due(.permission, at: now.addingTimeInterval(15)))
        grant.observe(.permission, restarted: true)
        grant.observe(.stopped, restarted: false)
        precondition(!grant.due(.permission, at: now.addingTimeInterval(60)))
        grant.observe(.active, restarted: false)
        precondition(grant.due(.permission, at: now.addingTimeInterval(60)))
        precondition(view().label == "K")
        precondition(view("remapping", "failed", held: 0, problem: "Accessibility").label == "K !")
        precondition(view("remapping", "failed", held: 0) == .fault)
        precondition(view("remapping", "untouched", held: 0) == .disconnected)
        precondition(view("remapping", "waiting_for_keys_up", held: 0) == .waiting)
        precondition(view("paused") == .paused && Display.paused.label != Display.stopped.label)
        precondition(view("standing_by") == .conflict)
        precondition(view("emergency") == .emergency && view("pass_through") == .fault)
        precondition(view("plain_keys") == .plain && view("no_profile") == .unconfigured)
        precondition(view("unknown") == .fault)
        print("Menu states passed")
    }
}
