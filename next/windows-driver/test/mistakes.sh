#!/bin/sh
# SPDX-License-Identifier: MIT OR AGPL-3.0-or-later
# Judges the test, not the driver: puts one mistake at a time into a copy of
# driver.c. Each must compile and then be caught by the pretend Windows.
#   mistakes.sh WORK      WORK holds the header stubs that check.sh makes
set -eu
work=$1
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$work/bad/test"
cp "$here/../keyrx_mark.h" "$here/../keyrx_public.h" "$work/bad/"
cp "$here/fake_wdk.h" "$here/test_driver.c" "$work/bad/test/"
tried=0 missed=0

# mistake NAME SED-SCRIPT
mistake() {
    tried=$((tried + 1))
    sed "$2" "$here/../driver.c" >"$work/bad/driver.c"
    if cmp -s "$here/../driver.c" "$work/bad/driver.c"; then
        echo "mistake '$1' changes nothing: repair this script"
        exit 1
    fi
    ${CC:-cc} -std=c11 -w -I "$work" -I "$work/bad/test" -o "$work/bad/run" "$work/bad/test/test_driver.c" ||
        { echo "mistake '$1' does not compile: repair this script"; exit 1; }
    if "$work/bad/run" >"$work/bad/said" 2>&1; then
        echo "NOT caught: $1"
        missed=$((missed + 1))
    elif [ -n "${VERBOSE:-}" ]; then
        echo "caught: $1: $(tail -n 1 "$work/bad/said")"
    fi
}

mistake "queue held back in sleep" 's/PowerManaged = WdfFalse/PowerManaged = WdfTrue/'
mistake "wrong kind of request routed" 's/queue, WdfRequestTypeDeviceControlInternal/queue, WdfRequestTypeDeviceControl/'
mistake "send without send-and-forget" 's/WDF_REQUEST_SEND_OPTION_SEND_AND_FORGET/0/'
mistake "wait lock in the callback" 's/^    for (event = start.*/    WdfWaitLockAcquire(NULL, NULL); WdfWaitLockRelease(NULL);\n&/'
mistake "last number survives a restart" 's/REG_OPTION_VOLATILE/REG_OPTION_NON_VOLATILE/'
mistake "one request at a time" 's/WdfIoQueueDispatchParallel/WdfIoQueueDispatchSequential/'
mistake "key left open" 's/WdfRegistryClose(boot)/(void)boot/'
mistake "string left behind" 's/WdfObjectDelete(name)/(void)name/'

mistake "other key left open" 's/WdfRegistryClose(state)/(void)state/'
mistake "lock not released" 's/^    WdfWaitLockRelease(KeyrxDriver.*//'
mistake "not declared a filter" 's/^    WdfFdoInitSetFilter.*//'
mistake "last event not marked" 's/event < end; event++/event + 1 < end; event++/'
mistake "foreign value overwritten" 's/= KeyrxMarkOver(.*/= keyboard->Mark;/'
mistake "mark never set" 's/^        KeyrxKeyboard(device)->Mark = .*//'
mistake "events go to the filter itself" 's/next(keyboard->Class.ClassDeviceObject/next(self/'
mistake "second connection taken" 's/keyboard->Class.ClassService != NULL/FALSE/'
mistake "second connection passed on" 's/return STATUS_SHARING_VIOLATION/return STATUS_SUCCESS/'
mistake "number written under another name" 's/WdfRegistryAssignULong(boot, &valueName/WdfRegistryAssignULong(boot, \&keyName/'
mistake "request not completed when sending fails" 's/^        WdfRequestComplete(Request, WdfRequestGetStatus.*//'
mistake "error of the queue ignored" 's/^        status = KeyrxListen(device);/        KeyrxListen(device);/'
mistake "error of publishing ignored" 's/^        status = KeyrxPublish(device, number);/        KeyrxPublish(device, number);/'

echo "$tried mistakes put into driver.c, $missed not caught"
[ "$missed" -eq 0 ]
