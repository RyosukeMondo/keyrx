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

struct MenuLabels: Decodable {
    struct Text: Decodable { let ja: String }
    let order: [String]
    let layout, pause, resume, active, paused, emergency: Text
    let permission, problem, start, details, stop, quit: Text
}
// A signed resource also compiled into the Windows and Linux trays.
let labels = try! JSONDecoder().decode(MenuLabels.self,
    from: Data(contentsOf: Bundle.main.url(forResource: "menu", withExtension: "json")!))
let editAction = labels.layout.ja

// Accept only the private launch URL from the bundled helper. No user-supplied
// host, path, query, or file is passed on to the default browser.
func viewURL(_ data: Data) -> URL? {
    let text = String(decoding: data, as: UTF8.self).trimmingCharacters(in: .newlines)
    guard let url = URL(string: text), let port = url.port, (1...65535).contains(port),
          let key = url.fragment, key.count == 64, key.allSatisfy({ $0.isHexDigit }),
          text == "http://127.0.0.1:\(port)/#\(key)" else { return nil }
    return url
}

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

// Require two permission snapshots. A failed restart must not lead to a loop.
struct GrantCheck {
    private var next = Date.distantPast
    private var attempted = false

    mutating func due(_ previous: Display, at now: Date = Date()) -> Bool {
        guard previous == .permission && !attempted && now >= next else { return false }
        next = now.addingTimeInterval(2)
        return true
    }

    mutating func observe(_ display: Display, restarted: Bool) {
        if restarted { attempted = true }
        if display == .active { attempted = false }
    }
}

final class Menu: NSObject, NSApplicationDelegate, NSMenuDelegate {
    let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
    let menu = NSMenu()
    let queue = DispatchQueue(label: "keyrx.menu.status", qos: .utility)
    let log = Logger(subsystem: "local.keyrx.jis.menu", category: "status")
    var snapshot = Snapshot(display: .loading, status: nil)
    var polling = false
    var actionPending = false
    var grantCheck = GrantCheck()
    var requested = false
    var message: String?
    var rulesWindow: NSWindow?
    var openingPage = false
    var viewer: Process?
    var editor: Process?

    func applicationDidFinishLaunching(_ note: Notification) {
        menu.delegate = self
        menu.autoenablesItems = false
        item.menu = menu
        item.button?.font = NSFont.boldSystemFont(ofSize: 16)
        item.button?.setAccessibilityLabel("KeyRx")
        render()
        #if ISOLATED
        item.button?.title = "K 試験"
        #else
        if CommandLine.arguments.contains("--login") {
            let script = tools.appendingPathComponent("control.py")
            queue.async {
                _ = run(URL(fileURLWithPath: "/usr/bin/python3"), ["-I", script.path, "login"], timeout: 20)
                DispatchQueue.main.async { self.refresh() }
            }
        } else {
            refresh()
        }
        #endif
        // Optional first launch directly into the same menu action.
        if CommandLine.arguments.contains("--view-layout") {
            // Keep the standalone read-only launcher for existing callers.
            showPage()
        }
        #if ISOLATED
        if CommandLine.arguments.contains("--edit-layout") {
            menu.performActionForItem(at: menu.indexOfItem(withTitle: editAction))
        }
        #else
        Timer.scheduledTimer(withTimeInterval: 5, repeats: true) { [weak self] _ in self?.refresh() }
        Timer.scheduledTimer(withTimeInterval: 2, repeats: true) { [weak self] _ in
            if self?.snapshot.display == .permission { self?.refresh() }
        }
        #endif
    }

    func menuWillOpen(_ menu: NSMenu) {
        #if !ISOLATED
        refresh()
        #endif
    }

    @objc func refresh() {
        guard !polling && !actionPending else { return }
        polling = true
        let probe = grantCheck.due(snapshot.display)
        queue.async {
            let result = Snapshot.read()
            if probe && result.display == .permission {
                let script = tools.appendingPathComponent("control.py")
                let reply = run(URL(fileURLWithPath: "/usr/bin/python3"),
                                ["-I", script.path, "after-grant"], timeout: 40)
                if reply.data?.starts(with: Data("attempted\n".utf8)) == true {
                    DispatchQueue.main.async {
                        self.grantCheck.observe(result.display, restarted: true)
                        self.polling = false
                        self.refresh()
                    }
                    return
                }
            }
            DispatchQueue.main.async {
                self.polling = false
                self.grantCheck.observe(result.display, restarted: false)
                let changed = self.snapshot.display != result.display
                self.snapshot = result
                self.render()
                if result.display == .permission && !self.requested &&
                   result.status?.session == "present" {
                    self.requested = true
                    self.guide()
                }
                if changed && [.emergency, .paused, .active].contains(result.display) {
                    let script = tools.appendingPathComponent("control.py")
                    self.queue.async {
                        _ = run(URL(fileURLWithPath: "/usr/bin/python3"), ["-I", script.path, "remember"])
                    }
                }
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
        let viewer = menu.item(withTitle: editAction)?.isEnabled == true
        log.notice("KeyRx label=\(button.title, privacy: .public) visible=\(visible, privacy: .public) width=\(Int(window.frame.width), privacy: .public) viewer=\(viewer, privacy: .public)")
    }

    func add(_ label: String, _ action: Selector? = nil, command: String? = nil) {
        let row = NSMenuItem(title: label, action: action, keyEquivalent: "")
        row.target = self
        row.representedObject = command
        row.isEnabled = action != nil && !(command != nil && actionPending)
        menu.addItem(row)
    }

    func render() {
        menu.removeAllItems()
        #if ISOLATED
        add(editAction, #selector(editPage))
        add("試験版を終了", #selector(quit))
        #else
        let display = snapshot.display, status = snapshot.status
        let trial = status?.running?.on_trial == true
        let title: String
        switch display {
        case .active: title = trial ? "配列を試用中" : labels.active.ja
        case .paused: title = labels.paused.ja
        case .emergency: title = labels.emergency.ja
        default: title = display.rawValue
        }
        item.button?.title = display.label
        item.button?.toolTip = "KeyRx  ·  " + title
        item.button?.setAccessibilityValue(title)
        add(message.map { title + " · " + $0 } ?? title)
        for role in labels.order {
            switch role {
            case "help":
                switch display {
                case .permission: add(labels.permission.ja, #selector(guide))
                case .fault, .conflict, .disconnected: add(labels.problem.ja, #selector(diagnose))
                case .unconfigured: add("配列の設定フォルダを開く", #selector(folder))
                default: break
                }
            case "layout":
                add(editAction, #selector(editPage))
                menu.items.last?.toolTip = "キーを編集し、差分を確認してから保存できます"
            case "pause" where display == .active && !trial:
                add(labels.pause.ja, #selector(control(_:)), command: "pause")
                menu.items.last?.toolTip = "一時的に普通の入力に戻します。「変換を再開」で戻せます"
            case "resume" where display == .paused && (status?.other_remappers ?? []).isEmpty:
                add(labels.resume.ja, #selector(control(_:)), command: "resume")
            case "start" where display == .stopped:
                add(labels.start.ja, #selector(control(_:)), command: "start")
            case "details":
                let parent = NSMenuItem(title: labels.details.ja, action: nil, keyEquivalent: "")
                let details = NSMenu()
                details.autoenablesItems = false
                menu.addItem(parent)
                menu.setSubmenu(details, for: parent)
                func detail(_ text: String, _ action: Selector? = nil, command: String? = nil) {
                    let row = details.addItem(withTitle: text, action: action, keyEquivalent: "")
                    row.target = self
                    row.representedObject = command
                    row.isEnabled = action != nil && !(command != nil && actionPending)
                }
                if let s = status {
                    detail("KeyRx \(s.version) · 取得 \(s.keyboards_held) 台")
                    for board in s.keyboards where board.state != "not_chosen" {
                        detail("\(board.name) · \(board.state == "held" ? "使用中" : "未取得")")
                    }
                    if let name = s.profile { detail(name) }
                    if let r = s.running {
                        detail("使用中の配列をテキストで表示…（\(r.rules) ルール）", #selector(showRules))
                    }
                    if trial && display == .active {
                        detail(labels.pause.ja, #selector(control(_:)), command: "pause")
                    }
                    details.addItem(.separator())
                }
                detail("状態を更新", #selector(refresh))
                detail("起動・停止のフォルダを開く", #selector(folder))
                details.addItem(.separator())
            case "stop" where status != nil:
                menu.addItem(.separator())
                add(labels.stop.ja, #selector(control(_:)), command: "stop")
                menu.items.last?.toolTip = "変換がおかしいときにサービスを終了します。キーボードでの緊急停止は Esc を5秒長押し"
            case "quit":
                menu.addItem(.separator())
                add(labels.quit.ja, #selector(quit))
            default: break
            }
        }
        #endif
    }

    @objc func guide() {
        let script = tools.appendingPathComponent("control.py")
        queue.async {
            let reply = run(URL(fileURLWithPath: "/usr/bin/python3"), ["-I", script.path, "request"], timeout: 12)
            DispatchQueue.main.async {
                if reply.ok && reply.data == Data("requested\n".utf8) { self.permissions() }
                self.refresh()
            }
        }
    }

    @objc func diagnose() {
        let alert = NSAlert()
        alert.messageText = snapshot.display.rawValue
        let issues = snapshot.status?.keyboards.compactMap { $0.problem } ?? []
        let others = snapshot.status?.other_remappers ?? []
        let hint = snapshot.display == .disconnected ? "キーボードを接続し直してください。" :
            (others.isEmpty ? "詳細のフォルダにある Status.command で状態を確認できます。" :
             "ほかのキー変換を終了してください。\n" + others.joined(separator: "、"))
        alert.informativeText = ([hint] + issues).joined(separator: "\n")
        alert.addButton(withTitle: "状態を更新")
        alert.addButton(withTitle: "閉じる")
        if alert.runModal() == .alertFirstButtonReturn { refresh() }
    }

    @objc func control(_ sender: NSMenuItem) {
        guard let cmd = sender.representedObject as? String, !actionPending else { return }
        actionPending = true
        message = "処理中…"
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

    static func readRules() -> Rules? {
        let result = run(executable, options + ["rules"])
        guard result.ok, let data = result.data else { return nil }
        return try? JSONDecoder().decode(RulesReply.self, from: data).ok
    }

    func pageError(_ reason: String) {
        openingPage = false
        refresh()
        let alert = NSAlert()
        alert.messageText = "配列をブラウザで開けませんでした"
        alert.informativeText = reason + "\n開いているページは以前の控えです。K からもう一度選んでください。"
        NSApp.activate(ignoringOtherApps: true)
        alert.runModal()
    }

    func applicationWillTerminate(_ note: Notification) {
        if let editor, editor.isRunning { editor.terminate() }
        if let viewer, viewer.isRunning { viewer.terminate() }
    }

    @objc func showPage() { launchPage(edit: false) }
    @objc func editPage() { launchPage(edit: true) }

    func launchPage(edit: Bool) {
        guard !openingPage else { return }
        openingPage = true
        let server = Process(), output = Pipe()
        server.executableURL = Bundle.main.bundleURL.appendingPathComponent("Contents/Helpers/keyrx-view")
        server.arguments = [executable.path] + (edit ? ["--edit"] : [])
        var env = ProcessInfo.processInfo.environment
        // The legacy read-only launcher uses the same service as the menu.
        env["KEYRX_SOCKET"] = state.appendingPathComponent("control.sock").path
        env["KEYRX_STATE"] = state.path
        env["KEYRX_PROFILES"] = home.appendingPathComponent(".config/keyrx-next/profiles").path
        env["HOME"] = home.path
        #if ISOLATED
        let fixture = tools.appendingPathComponent("fixture")
        guard fixture.resolvingSymlinksInPath().path == fixture.path else {
            pageError("試験用フォルダを確認してください。")
            return
        }
        env["HOME"] = fixture.path
        #endif
        server.environment = env
        server.standardInput = FileHandle.nullDevice
        server.standardError = FileHandle.nullDevice
        server.standardOutput = output
        do { try server.run() } catch {
            pageError("ブラウザ用のプログラムを起動できません。K のセットアップを確認してください。")
            return
        }
        queue.async {
            // The helper writes one short line after binding an ephemeral loopback port.
            let url = viewURL(output.fileHandleForReading.availableData)
            DispatchQueue.main.async {
                guard let url, server.isRunning, self.openBrowser(url) else {
                    if server.isRunning { server.terminate() }
                    self.pageError("このMac上の画面を開けません。既定のブラウザを確認してください。")
                    return
                }
                if let previous = edit ? self.editor : self.viewer, previous.isRunning { previous.terminate() }
                if edit { self.editor = server } else { self.viewer = server }
                self.openingPage = false
                self.log.notice("KeyRx layout opened in browser")
            }
        }
    }

    func openBrowser(_ url: URL) -> Bool {
        #if EDITOR_TEST
        // Private pipe to the isolated Chrome driver. No existing browser tabs.
        if isatty(STDOUT_FILENO) == 0 {
            FileHandle.standardOutput.write(Data((url.absoluteString + "\n").utf8))
            return true
        }
        return false
        #else
        return NSWorkspace.shared.open(url)
        #endif
    }

    @objc func showRules() {
        queue.async {
            let rules = Menu.readRules()
            DispatchQueue.main.async {
                guard let rules = rules else { self.refresh(); return }
                let window = self.rulesWindow ?? NSWindow(
                    contentRect: NSRect(x: 0, y: 0, width: 720, height: 520),
                    styleMask: [.titled, .closable, .resizable], backing: .buffered, defer: false)
                window.isReleasedWhenClosed = false
                window.title = "KeyRx   •   使用中の配列（\(rules.layers.count) 層）"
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

    @objc func permissions() {
        if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility") {
            NSWorkspace.shared.open(url)
        }
    }
    @objc func folder() { NSWorkspace.shared.open(tools) }
    @objc func quit() { NSApp.terminate(nil) }
}
