/* SPDX-License-Identifier: AGPL-3.0-or-later */
/* Runs driver.c on Linux against a pretend Windows (fake_wdk.h). */
#include <stdio.h>
#include <stdlib.h>

#include "../driver.c"

#define CHECK(x) ((x) ? (void)0 : (printf("%s:%d: %s\n", __FILE__, __LINE__, #x), exit(1)))

int FakeStep, FakeFailAt, FakeLocked;
ULONG FakeLastNumber = ~0u;
struct FAKE_DEVICE *FakeNewDevice;

static struct FAKE_DRIVER driver;
static struct FAKE_DEVICE kbdclass;
static KEYBOARD_INPUT_DATA seen[8];
static ULONG seenCount, classRoom;

/* The pretend kbdclass: takes as many events as it has room for. */
static void ClassCallback(PVOID device, PVOID start, PVOID end, PVOID consumed)
{
    ULONG count = (ULONG)((PKEYBOARD_INPUT_DATA)end - (PKEYBOARD_INPUT_DATA)start);

    CHECK(device == &kbdclass);
    count = count < classRoom ? count : classRoom;
    memcpy(seen, start, count * sizeof(*seen));
    seenCount = count;
    *(PULONG)consumed = count;
}

static NTSTATUS Plug(struct FAKE_DEVICE *device)
{
    struct FAKE_INIT init = {0};
    NTSTATUS status;

    memset(device, 0, sizeof(*device));
    FakeNewDevice = device;
    status = KeyrxDeviceAdd(&driver, &init);
    CHECK(init.Filter == 1); /* else Windows would not leave us out on an error */
    CHECK(FakeLocked == 0);
    return status;
}

static CONNECT_DATA Connect(struct FAKE_DEVICE *device, size_t length, PVOID service)
{
    CONNECT_DATA data = {&kbdclass, service};
    struct FAKE_REQUEST request = {0};

    request.P.Parameters.DeviceIoControl.InputBufferLength = length;
    request.P.Parameters.DeviceIoControl.Type3InputBuffer = &data;
    device->Queue.EvtIoInternalDeviceControl(device, &request, 0, length, IOCTL_INTERNAL_KEYBOARD_CONNECT);
    CHECK(request.Sent == 1);
    return data;
}

static void MarksAndChangesNothingElse(void)
{
    struct FAKE_DEVICE one, two;
    KEYBOARD_INPUT_DATA events[3] = {{1, 0x1E, 0, 9, 0}, {1, 0x1E, 1, 9, 77}, {1, 0x1D, 2, 9, 0}};
    KEYBOARD_INPUT_DATA expected[3];
    CONNECT_DATA to;
    ULONG consumed = 0;

    CHECK(NT_SUCCESS(Plug(&one)) && NT_SUCCESS(Plug(&two)));
    CHECK(one.Published == 1 && two.Published == 2);
    memcpy(expected, events, sizeof(events));
    expected[0].ExtraInformation = expected[2].ExtraInformation = 0x4B580002; /* 77 stays */

    Connect(&one, sizeof(CONNECT_DATA), (PVOID)(ULONG_PTR)ClassCallback);
    to = Connect(&two, sizeof(CONNECT_DATA), (PVOID)(ULONG_PTR)ClassCallback);
    CHECK(to.ClassDeviceObject == &two && to.ClassService != (PVOID)(ULONG_PTR)ClassCallback);

    /* kbdclass is full after two events; the rest is offered again. */
    classRoom = 2;
    ((PSERVICE_CALLBACK_ROUTINE)(ULONG_PTR)to.ClassService)(&two, events, events + 3, &consumed);
    CHECK(consumed == 2 && seenCount == 2 && memcmp(seen, expected, 2 * sizeof(*seen)) == 0);
    ((PSERVICE_CALLBACK_ROUTINE)(ULONG_PTR)to.ClassService)(&two, events + 2, events + 3, &consumed);
    CHECK(consumed == 1 && memcmp(seen, expected + 2, sizeof(*seen)) == 0);
}

static void AStrangeConnectionGoesOnUnchanged(void)
{
    struct FAKE_DEVICE device;
    PVOID service = (PVOID)(ULONG_PTR)ClassCallback;

    CHECK(NT_SUCCESS(Plug(&device)));
    CHECK(Connect(&device, sizeof(CONNECT_DATA) - 1, service).ClassService == service);
    CHECK(Connect(&device, sizeof(CONNECT_DATA), NULL).ClassDeviceObject == &kbdclass);
    CHECK(Connect(&device, sizeof(CONNECT_DATA), service).ClassService != service);
    CHECK(Connect(&device, sizeof(CONNECT_DATA), service).ClassService == service); /* the second one */
}

static void ARequestThatCannotBeSentIsCompleted(void)
{
    struct FAKE_DEVICE device;
    struct FAKE_REQUEST request = {0};

    CHECK(NT_SUCCESS(Plug(&device)));
    FakeStep = 0, FakeFailAt = 1;
    device.Queue.EvtIoInternalDeviceControl(&device, &request, 0, 0, 1);
    FakeFailAt = 0;
    CHECK(request.Sent == 1 && request.Completed == 1);
}

/* Whichever step fails, the answer is an error: Windows then leaves us out. */
static int EveryFailureLeavesTheKeyboardAlone(void)
{
    struct FAKE_DEVICE device;
    int steps;

    FakeStep = 0;
    CHECK(NT_SUCCESS(Plug(&device)));
    steps = FakeStep;
    for (FakeFailAt = 1; FakeFailAt <= steps; FakeFailAt++) {
        ULONG before = FakeLastNumber;
        FakeStep = 0;
        CHECK(!NT_SUCCESS(Plug(&device)));
        CHECK(FakeLastNumber >= before); /* a number may be lost, never given twice */
    }
    FakeFailAt = 0;
    FakeLastNumber = 0xFFFF;
    CHECK(!NT_SUCCESS(Plug(&device)));
    return steps;
}

static void WithoutALockTheDriverLoadsButMarksNothing(void)
{
    struct FAKE_DEVICE device;

    FakeLastNumber = ~0u, FakeStep = 0, FakeFailAt = 2;
    CHECK(NT_SUCCESS(DriverEntry(&driver, NULL)));
    FakeFailAt = 0;
    CHECK(!NT_SUCCESS(Plug(&device)));
}

int main(void)
{
    int steps;

    CHECK(NT_SUCCESS(DriverEntry(&driver, NULL)));
    MarksAndChangesNothingElse();
    AStrangeConnectionGoesOnUnchanged();
    ARequestThatCannotBeSentIsCompleted();
    steps = EveryFailureLeavesTheKeyboardAlone();
    WithoutALockTheDriverLoadsButMarksNothing();
    printf("driver.c on a pretend Windows: ok, %d ways to fail tried\n", steps);
    return 0;
}
