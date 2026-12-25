# Keys released where nobody sees it: lock screen, another session, Ctrl+Alt+Del.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"
CapsLock = "LShift"'
profile swapped 'LAlt = "LMeta"
LMeta = "LAlt"
A = "B"'
[ -n "$password" ] || skip 'KEYRX_VM_PASSWORD is not set'
start vm; watch
back() { # WAY: the screen is open again, nothing is held, the rules work
  need "$1: open again" 'is locked=no && is active=true'
  check "$1: nothing stays down: $(down_now)" '[ -z "$(down_now)" ]'
  window; clear; keys press kbd1 a; got_now=$(typed)
  check "$1: rules are back: $got_now" '[ "$got_now" = "+30 -30" ]'; no_window
}
# The third is what a change to another user does to this session.
for way in meta_l+l lock-command disconnect; do
  # Else the watcher, which belongs to an administrator, can be in front.
  window
  # The other key ends the repeats: at the lock screen no program can stop
  # them, and they would switch CapsLock on (docs, limits).
  keys down kbd1 caps_lock; keys press kbd1 c; sleep .5; need "$way: Shift is held" '[ "$(down_now)" = LShift ]'
  case $way in
    meta_l+l) keys press kbd2 $way ;;
    lock-command) desk 'rundll32 user32.dll,LockWorkStation' ;;
    disconnect) desk 'tsdiscon' ;;
  esac
  sleep 3; need "$way: the screen is away: $(state)" 'is locked=yes || is active=false'
  keys up kbd1 caps_lock; "$vm" screenshot "$work/lock-$way.png"
  # Windows may believe that Shift is down there. What keyrx tells people to do:
  keys press ps2 shift; type_password; back "$way"
done
# Alt gives Win. Whether Windows locks at all then is part of the answer.
window; use swapped; keys down kbd1 alt; sleep .3; keys press kbd1 l; sleep 3; keys up kbd1 alt
echo "Win+L by a rule: $(state)"
if is locked=yes; then
  # Win stuck would make each letter of the password a command. No help here.
  type_password; back "Win+L by a rule"
else
  check "Win+L by a rule does not lock, and nothing stays down: $(down_now)" '[ -z "$(down_now)" ]'
fi
window; use vm; keys down kbd1 caps_lock; keys press kbd1 c; keys press ps2 ctrl+alt+delete; sleep 3
need "Ctrl+Alt+Del: another desktop: $(state)" 'is desktop=false'
keys up kbd1 caps_lock; keys press ps2 esc; sleep 2; back "Ctrl+Alt+Del"
test_ends
