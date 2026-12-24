#!/bin/sh
# An editor that only writes down what it was asked to open.
out=$1; shift; echo "$*" >> "$out"
