#!/bin/bash
# Milliseconds from starting the program to its window, and to the first
# picture with the keyboard on it: times.sh PROGRAM [RUNS]
now() { date +%s%3N; }
# A long run of pixels in the colour of the keyboard's plate (--plate, light).
drawn() { xwd -root -silent | LC_ALL=C grep -qaP '(?:\xb8\xc1\xc4.){12}'; }
for _ in $(seq "${2:-5}"); do
  start=$(now)
  "$1" & program=$!
  until xdotool search --onlyvisible --name '^keyrx$' >/dev/null 2>&1; do sleep 0.005; done
  window=$(( $(now) - start ))
  until drawn; do sleep 0.005; done
  echo "window $window ms, keyboard drawn $(( $(now) - start )) ms"
  kill $program; wait $program 2>/dev/null || true; sleep 1
done
