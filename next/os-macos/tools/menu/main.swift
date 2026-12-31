import AppKit
import Darwin

// Hold the lock for the life of this menu, including simultaneous login/open.
let lockPath = tools.appendingPathComponent(".menu.lock").path
let fd = open(lockPath, O_RDWR | O_CREAT | O_NOFOLLOW, 0o600)
guard fd >= 0 else { exit(1) }
guard flock(fd, LOCK_EX | LOCK_NB) == 0 else { exit(0) }
let app = NSApplication.shared
let delegate = Menu()
app.setActivationPolicy(.accessory)
app.delegate = delegate
app.run()
