import AppKit
import Foundation
import OSLog

let home = FileManager.default.homeDirectoryForCurrentUser
let tools = Bundle.main.bundleURL.deletingLastPathComponent()
let service = home.appendingPathComponent("Applications/keyrx service.app")
let executable = service.appendingPathComponent("Contents/MacOS/keyrx")
let state = home.appendingPathComponent(".local/state/keyrx-next")
let options = ["--socket", state.appendingPathComponent("control.sock").path,
               "--state", state.path, "--profiles",
               home.appendingPathComponent(".config/keyrx-next/profiles").path, "--json"]

struct Board: Decodable {
    let name, state: String
    let problem: String?
}

struct Running: Decodable {
    let rules: Int
    let on_trial: Bool
}

struct Status: Decodable {
    let mode, version: String
    let profile: String?
    let keyboards_held: Int
    let keyboards: [Board]
    let running: Running?
    let recording: Bool
    let other_remappers: [String]?
    let session: String

    var display: Display {
        if recording { return .recording }
        switch mode {
        case "paused": return .paused
        case "emergency": return .emergency
        case "pass_through": return .fault
        case "plain_keys": return .plain
        case "standing_by": return .conflict
        case "no_profile": return .unconfigured
        case "remapping": break
        default: return .fault
        }
        guard running != nil else { return .fault }
        let chosen = keyboards.filter { $0.state != "not_chosen" }
        let failed = chosen.filter { $0.state == "failed" }
        if !failed.isEmpty {
            if keyboards_held == 0 && failed.count == 1 && chosen.count == 1 &&
                failed[0].problem?.contains("Accessibility") == true { return .permission }
            return .fault
        }
        if session != "present" { return .plain }
        if chosen.contains(where: { $0.state == "waiting_for_keys_up" }) { return .waiting }
        if keyboards_held > 0 && chosen.filter({ $0.state == "held" }).count == keyboards_held {
            return .active
        }
        return .disconnected
    }
}

struct Failure: Decodable { let kind: String }
struct Reply: Decodable { let ok: Status?; let error: Failure? }
struct Rules: Decodable { let layers: [String]; let text: String }
struct RulesReply: Decodable { let ok: Rules }

enum Display: String {
    case active = "変換中"
    case permission = "アクセシビリティの許可待ち"
    case disconnected = "対象キーボードを未取得"
    case waiting = "すべてのキーを離してください"
    case conflict = "他のキー変換と競合"
    case fault = "サービスまたは機器の異常"
    case unconfigured = "配列を選んでください"
    case paused = "一時停止中"
    case stopped = "サービス停止中"
    case plain = "元のキーを使用中"
    case recording = "記録中"
    case emergency = "緊急停止中"
    case loading = "状態を確認中"

    var label: String {
        switch self {
        case .active: return "K"
        case .paused, .plain: return "K Ⅱ"
        case .stopped: return "K –"
        case .loading: return "K …"
        case .recording: return "K ●"
        case .permission: return "K !"
        default: return "K ×"
        }
    }
}

struct Snapshot {
    let display: Display
    let status: Status?

    static func read() -> Snapshot {
        let missing = !FileManager.default.isExecutableFile(atPath: executable.path)
        let fault = Snapshot(display: .fault, status: nil)
        guard !missing, let data = run(executable, options + ["status"]).data,
              let reply = try? JSONDecoder().decode(Reply.self, from: data) else { return fault }
        if let s = reply.ok { return Snapshot(display: s.display, status: s) }
        if reply.error?.kind == "no_service" &&
            NSRunningApplication.runningApplications(withBundleIdentifier: "org.keyrx.service").isEmpty {
            return Snapshot(display: .stopped, status: nil)
        }
        return fault
    }
}

// The service is the only source of effective rules. Never ask for recorded events.
func run(_ program: URL, _ arguments: [String], timeout: Double = 5) -> (ok: Bool, data: Data?) {
    let p = Process(), output = Pipe()
    p.executableURL = program
    p.arguments = arguments
    p.standardInput = FileHandle.nullDevice
    p.standardOutput = output
    p.standardError = FileHandle.nullDevice
    do { try p.run() } catch { return (false, nil) }
    DispatchQueue.global().asyncAfter(deadline: .now() + timeout) {
        if p.isRunning { p.terminate() }
    }
    let data = output.fileHandleForReading.readDataToEndOfFile()
    p.waitUntilExit()
    return (p.terminationStatus == 0, data)
}

final class Menu: NSObject, NSApplicationDelegate, NSMenuDelegate {
    let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
    let menu = NSMenu()
    let queue = DispatchQueue(label: "keyrx.menu.status", qos: .utility)
    let log = Logger(subsystem: "local.keyrx.jis.menu", category: "status")
    var snapshot = Snapshot(display: .loading, status: nil)
    var polling = false
    var actionPending = false
    var message: String?
    var rulesWindow: NSWindow?

    func applicationDidFinishLaunching(_ note: Notification) {
        menu.delegate = self
        menu.autoenablesItems = false
        item.menu = menu
        item.button?.font = NSFont.boldSystemFont(ofSize: 16)
        item.button?.setAccessibilityLabel("KeyRx")
        render()
        refresh()
        Timer.scheduledTimer(withTimeInterval: 5, repeats: true) { [weak self] _ in self?.refresh() }
    }

    func menuWillOpen(_ menu: NSMenu) { refresh() }

    @objc func refresh() {
        guard !polling && !actionPending else { return }
        polling = true
        queue.async {
            let result = Snapshot.read()
            DispatchQueue.main.async {
                self.polling = false
                let changed = self.snapshot.display != result.display
                self.snapshot = result
                self.render()
                if changed {
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { self.reportVisibility() }
                }
            }
        }
    }

    // No window enumeration or screen capture. AppKit can use a remote status
    // window whose number isn't representable as a CGWindowID.
    func reportVisibility() {
        guard let button = item.button, let window = button.window else { return }
        let visible = item.isVisible && window.isVisible && window.screen != nil && !button.isHidden
        log.notice("KeyRx label=\(button.title, privacy: .public) visible=\(visible, privacy: .public) width=\(Int(window.frame.width), privacy: .public)")
    }

    func add(_ label: String, _ action: Selector? = nil, command: String? = nil) {
        let row = NSMenuItem(title: label, action: action, keyEquivalent: "")
        row.target = self
        row.representedObject = command
        row.isEnabled = action != nil && !(command != nil && actionPending)
        menu.addItem(row)
    }

    func render() {
        let display = snapshot.display
        item.button?.title = display.label
        item.button?.toolTip = "KeyRx  ·  " + display.rawValue
        item.button?.setAccessibilityValue(display.rawValue)
        menu.removeAllItems()
        add(display.rawValue)
        if let s = snapshot.status {
            add("KeyRx \(s.version)    取得 \(s.keyboards_held) 台")
            for b in s.keyboards where b.state != "not_chosen" {
                add("\(b.name)    \(b.state == "held" ? "使用中" : b.state)")
            }
            if let profile = s.profile { add(profile) }
            if let r = s.running {
                let title = r.on_trial ? "試用中" : "実効配列"
                add("\(title)を表示…（\(r.rules) ルール）", #selector(showRules))
            }
        }
        if let text = message { add(text) }
        menu.addItem(.separator())
        if display == .permission {
            add("1  許可するアプリをFinderで表示", #selector(reveal))
            add("2  アクセシビリティ設定を開く…", #selector(permissions))
            add("3  許可後に一度だけ再取得…", #selector(control(_:)), command: "retry")
        } else {
            add("許可対象のアプリをFinderで表示", #selector(reveal))
            add("アクセシビリティ設定を開く…", #selector(permissions))
        }
        if snapshot.status?.mode == "remapping" {
            add("変換を一時停止", #selector(control(_:)), command: "pause")
        } else if display == .paused && (snapshot.status?.other_remappers ?? []).isEmpty {
            add("変換を再開", #selector(control(_:)), command: "resume")
        }
        if display == .stopped {
            add("サービスを起動", #selector(control(_:)), command: "start")
        } else if snapshot.status != nil {
            add("サービスを停止", #selector(control(_:)), command: "stop")
        }
        if display == .unconfigured { add("Start.command で配列を選択") }
        add("状態を更新", #selector(refresh))
        add("起動・停止のフォルダを開く", #selector(folder))
        menu.addItem(.separator())
        add("緊急停止は Esc を5秒長押し")
        add("K の表示だけを終了", #selector(quit))
    }

    @objc func control(_ sender: NSMenuItem) {
        guard let cmd = sender.representedObject as? String, !actionPending else { return }
        if cmd == "retry" {
            let alert = NSAlert()
            alert.messageText = "keyrx service を許可しましたか？"
            alert.informativeText = "このMacの keyrx service.app をオンにしてから実行してください。すべてのキーを離し、4秒間マウスやキーボードを使わずにお待ちください。未取得のサービスだけを一度再起動します。"
            alert.addButton(withTitle: "許可済み・再取得")
            alert.addButton(withTitle: "キャンセル")
            guard alert.runModal() == .alertFirstButtonReturn else { return }
        }
        actionPending = true
        message = cmd == "retry" ? "操作を止めて4秒お待ちください" : "処理中…"
        render()
        queue.async {
            let script = tools.appendingPathComponent("control.py")
            let ok = run(URL(fileURLWithPath: "/usr/bin/python3"), ["-I", script.path, cmd], timeout: 35).ok
            DispatchQueue.main.async {
                self.actionPending = false
                self.message = ok ? nil : "状態が変わったか、操作を完了できませんでした"
                self.refresh()
            }
        }
    }

    @objc func showRules() {
        queue.async {
            let result = run(executable, options + ["rules"])
            let rules = result.data.flatMap { try? JSONDecoder().decode(RulesReply.self, from: $0).ok }
            DispatchQueue.main.async {
                guard let rules = rules else { self.refresh(); return }
                let window = self.rulesWindow ?? NSWindow(
                    contentRect: NSRect(x: 0, y: 0, width: 720, height: 520),
                    styleMask: [.titled, .closable, .resizable], backing: .buffered, defer: false)
                window.isReleasedWhenClosed = false
                window.title = "KeyRx   •   取得時の実効配列（\(rules.layers.count) 層）"
                let scroll = NSTextView.scrollableTextView()
                if let text = scroll.documentView as? NSTextView {
                    text.isEditable = false
                    text.isAutomaticLinkDetectionEnabled = false
                    text.font = .monospacedSystemFont(ofSize: 13, weight: .regular)
                    text.textContainerInset = NSSize(width: 16, height: 12)
                    text.string = rules.text
                }
                window.contentView = scroll
                if self.rulesWindow == nil { window.center() }
                self.rulesWindow = window
                NSApp.activate(ignoringOtherApps: true)
                window.makeKeyAndOrderFront(nil)
            }
        }
    }

    @objc func reveal() { NSWorkspace.shared.activateFileViewerSelecting([service]) }
    @objc func permissions() {
        if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility") {
            NSWorkspace.shared.open(url)
        }
    }
    @objc func folder() { NSWorkspace.shared.open(tools) }
    @objc func quit() { NSApp.terminate(nil) }
}
