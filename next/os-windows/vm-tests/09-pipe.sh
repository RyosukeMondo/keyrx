# Who may talk to the pipe: this user on this desktop, nobody else.
. "$(dirname "$0")/lib.sh"
profile vm 'A = "B"'
start vm
check "the user" 'k status | grep -q .'
pipe=$(admin '[IO.Directory]::GetFiles("\\.\pipe\") | Select-String keyrx-next')
check "there is one: $pipe" '[ "$(echo "$pipe" | grep -c keyrx-next)" = 1 ]'
name=${pipe##*\\}
open='try { $p = New-Object IO.Pipes.NamedPipeClientStream("@", "'$name'", "InOut")
  $p.Connect(2000); $w = New-Object IO.StreamWriter($p); $w.WriteLine("{""v"":1,""id"":1,""ask"":""status""}"); $w.Flush()
  "said: " + (New-Object IO.StreamReader($p)).ReadLine() } catch { "refused: " + $_.Exception.Message }'
answer=$(desk "${open/@/.}"); check "the user on the desktop gets an answer: ${answer:0:60}" 'echo "$answer" | grep -q "^said: .*\"ok\""'
# The same question from other places; only a refusal of the pipe counts.
answer=$(admin "${open/@/.}"); check "the same user in the session of ssh gets nothing: $answer" 'echo "$answer" | grep -q "^refused: "'
answer=$(desk "${open/@/127.0.0.1}"); check "over the network, even from here, nothing: $answer" 'echo "$answer" | grep -q "^refused: "'
test_ends
