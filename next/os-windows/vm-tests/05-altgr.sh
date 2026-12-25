# AltGr of a German layout: Windows makes a Ctrl up. Restore the layout after.
. "$(dirname "$0")/lib.sh"
profile vm 'B = "RAlt"
RShift = "X"'
trap "desk 'Set-WinUserLanguageList ja-JP -Force'" EXIT
desk 'Set-WinUserLanguageList de-DE -Force'; sleep 2
window; clear; keys press kbd1 alt_r+q; plain=$(typed); echo "without keyrx: $plain"
# On any other layout there is no Ctrl, and the test would show nothing.
need "the layout has AltGr" '[[ " $plain " == *" +1d +e038 "* ]]'
start vm; clear; keys press kbd1 alt_r+q; got_now=$(typed)
check "AltGr+Q as without keyrx: $got_now" '[ "$got_now" = "$plain" ]'
clear; keys press kbd1 b+q; got_now=$(typed)
check "a rule that gives AltGr: $got_now" '[ "$got_now" = "$plain" ]'
check "nothing stays down: $(held)" '[ -z "$(held)" ]'
test_ends
