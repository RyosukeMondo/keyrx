import Foundation

@main
struct MenuTests {
    static func main() {
        func view(_ mode: String = "remapping", _ state: String = "held",
                  held: Int = 1, problem: String? = nil) -> Display {
            let status = Status(mode: mode, version: "1", profile: nil, keyboards_held: held,
                                keyboards: [Board(name: "Test", state: state, problem: problem)],
                                running: Running(rules: 10, on_trial: false), recording: false,
                                other_remappers: nil, session: "present")
            return status.display
        }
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
