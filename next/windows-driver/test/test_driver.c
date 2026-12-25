/* SPDX-License-Identifier: MIT OR AGPL-3.0-or-later */
/* Runs driver.c on Linux against a pretend Windows (fake_wdk.h). */
#include "../driver.c"

#define CHECK(x) ((x) ? (void)0 : (printf("%s:%d: %s\n", __FILE__, __LINE__, #x), exit(1)))

int FakeStep, FakeFailAt, FakeLocked, FakeIrql, FakeOpenHandles, FakeKeyOptions;
ULONG FakeLastNumber = ~0u;
const void *FakeNumberName;
struct FAKE_DEVICE *FakeNewDevice;
struct FAKE_DRIVER *FakeNewDriver;
EVT_WDF_DRIVER_DEVICE_ADD *FakeDeviceAdd;

static struct FAKE_DRIVER driver;
static struct FAKE_WDM kbdclass = {FAKE_IS_WDM, NULL};
static KEYBOARD_INPUT_DATA seen[8];
static ULONG seenCount, classRoom = 8;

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
#define SERVICE ((PVOID)(ULONG_PTR)ClassCallback)

static NTSTATUS Load(void)
{
    memset(&driver, 0, sizeof(driver));
    FakeNewDriver = &driver;
    FakeDeviceAdd = NULL;
    return DriverEntry(NULL, NULL);
}

/* What Windows does with a new keyboard, up to the connection. */
static NTSTATUS Plug(struct FAKE_DEVICE *device)
{
    struct FAKE_INIT init = {0};
    NTSTATUS status;

    memset(device, 0, sizeof(*device));
    FakeNewDevice = device;
    CHECK(FakeDeviceAdd != NULL); /* else Windows knows nobody to ask */
    status = FakeDeviceAdd(&driver, &init);
    CHECK(device->Init.Filter == 1); /* else Windows would not leave us out on an error */
    CHECK(FakeLocked == 0);
    CHECK(FakeOpenHandles == 0); /* on success and on every error */
    return status;
}

/* An error here would stop the keyboard, so there is none to give back. */
static void Start(struct FAKE_DEVICE *device)
{
    CHECK(device->Init.Events.EvtDevicePrepareHardware != NULL);
    CHECK(device->Init.Events.EvtDevicePrepareHardware(device, NULL, NULL) == STATUS_SUCCESS);
    CHECK(FakeOpenHandles == 0);
}

/* Windows may call both at DISPATCH_LEVEL, so the test always does. */
static void Ask(struct FAKE_DEVICE *device, struct FAKE_REQUEST *request, ULONG code)
{
    FakeIrql = DISPATCH_LEVEL;
    device->Config.EvtIoInternalDeviceControl(&device->Queue, request, 0, 0, code);
    FakeIrql = PASSIVE_LEVEL;
}

static void Deliver(CONNECT_DATA to, PKEYBOARD_INPUT_DATA start, PKEYBOARD_INPUT_DATA end, PULONG consumed)
{
    FakeIrql = DISPATCH_LEVEL;
    ((PSERVICE_CALLBACK_ROUTINE)(ULONG_PTR)to.ClassService)(to.ClassDeviceObject, start, end, consumed);
    FakeIrql = PASSIVE_LEVEL;
}

/* A connection up to where the driver below has it. */
static struct FAKE_REQUEST Offer(struct FAKE_DEVICE *device, size_t length, PCONNECT_DATA data)
{
    struct FAKE_REQUEST request = {0};

    request.P.Parameters.DeviceIoControl.InputBufferLength = length;
    request.P.Parameters.DeviceIoControl.Type3InputBuffer = data;
    Ask(device, &request, IOCTL_INTERNAL_KEYBOARD_CONNECT);
    return request;
}

/* The driver below answers, at DISPATCH_LEVEL. */
static void Answer(struct FAKE_DEVICE *device, struct FAKE_REQUEST *request, NTSTATUS status)
{
    WDF_REQUEST_COMPLETION_PARAMS answer = {{status, 5}};

    CHECK(request->Sent == 1 && request->Completed == 0 && request->Done != NULL);
    FakeIrql = DISPATCH_LEVEL;
    request->Done(request, &device->Below, &answer, request->DoneContext);
    FakeIrql = PASSIVE_LEVEL;
    CHECK(request->Completed == 1 && request->Status == status && request->Information == 5);
}

static CONNECT_DATA Connect(struct FAKE_DEVICE *device, CONNECT_DATA data)
{
    struct FAKE_REQUEST request = Offer(device, sizeof(data), &data);

    Answer(device, &request, STATUS_SUCCESS);
    return data;
}

static CONNECT_DATA PlugConnectStart(struct FAKE_DEVICE *device)
{
    CONNECT_DATA to;

    CHECK(NT_SUCCESS(Plug(device)));
    to = Connect(device, (CONNECT_DATA){&kbdclass, SERVICE});
    Start(device);
    CHECK(device->Interface == 1 && device->Published != 0);
    return to;
}

/* The number kbdclass sees in an event that comes with `present`. */
static ULONG Typed(CONNECT_DATA to, ULONG present)
{
    KEYBOARD_INPUT_DATA event = {1, 0x1E, 0, 0, present};
    ULONG consumed = 0;

    Deliver(to, &event, &event + 1, &consumed);
    CHECK(consumed == 1);
    return KeyrxNumberIn(seen[0].ExtraInformation);
}

static void MarksAndChangesNothingElse(void)
{
    struct FAKE_DEVICE one, two;
    KEYBOARD_INPUT_DATA events[3] = {{1, 0x1E, 0, 9, 0}, {1, 0x1E, 1, 9, 77}, {1, 0x1D, 2, 9, 0}};
    KEYBOARD_INPUT_DATA expected[3];
    CONNECT_DATA to;
    ULONG consumed = 0;

    PlugConnectStart(&one);
    to = PlugConnectStart(&two);
    CHECK(one.Published == 1 && two.Published == 2);
    CHECK(to.ClassDeviceObject == &two.Wdm && to.ClassService != SERVICE);
    memcpy(expected, events, sizeof(events));
    expected[0].ExtraInformation = expected[2].ExtraInformation = 0x4B580002; /* 77 stays */

    /* kbdclass is full after two events; the rest is offered again. */
    classRoom = 2;
    Deliver(to, events, events + 3, &consumed);
    CHECK(consumed == 2 && seenCount == 2 && memcmp(seen, expected, 2 * sizeof(*seen)) == 0);
    Deliver(to, events + 2, events + 3, &consumed);
    CHECK(consumed == 1 && memcmp(seen, expected + 2, sizeof(*seen)) == 0);
    classRoom = 8;
}

/* What no pretend run can show by its result, only by how it was asked for. */
static void IsSetUpAsDesigned(void)
{
    struct FAKE_DEVICE device;

    CHECK(NT_SUCCESS(Plug(&device)));
    CHECK(device.Config.Dispatch == WdfIoQueueDispatchParallel); /* one slow request holds up no other */
    CHECK(device.Config.PowerManaged == WdfFalse);               /* nor does sleep */
    CHECK(device.Routed == WdfRequestTypeDeviceControlInternal);
    CHECK(FakeKeyOptions == REG_OPTION_VOLATILE); /* the numbers end with the boot */
}

/* The name twice in UpperFilters: two of us at one keyboard, one interface.
 * The lower one starts first; the last number told must be the last written. */
static void TwoCopiesSayTheSameNumber(void)
{
    struct FAKE_DEVICE lower, upper;
    CONNECT_DATA to;

    CHECK(NT_SUCCESS(Plug(&lower)) && NT_SUCCESS(Plug(&upper)));
    to = Connect(&upper, (CONNECT_DATA){&kbdclass, SERVICE});
    to = Connect(&lower, to);
    Start(&lower);
    Start(&upper);
    CHECK(lower.Published != 0 && upper.Published > lower.Published);
    CHECK(Typed(to, 0) == upper.Published);
    CHECK(Typed(to, 0x4B580000) == upper.Published); /* our tag, whoever wrote it */
    CHECK(Typed(to, 0x4B58FFFF) == upper.Published);
}

/* No interface without a connection that was taken. */
static void ConnectionsThatAreNone(void)
{
    struct FAKE_DEVICE device;
    CONNECT_DATA good = {&kbdclass, SERVICE}, empty = {&kbdclass, NULL};
    struct FAKE_REQUEST requests[3];

    CHECK(NT_SUCCESS(Plug(&device)));
    requests[0] = Offer(&device, sizeof(good) - 1, &good);
    requests[1] = Offer(&device, sizeof(good), NULL);
    requests[2] = Offer(&device, sizeof(empty), &empty);
    for (int i = 0; i < 3; i++) {
        CHECK(requests[i].Sent == 0 && requests[i].Completed == 1 && requests[i].Status == STATUS_INVALID_PARAMETER);
    }
    CHECK(good.ClassService == SERVICE && empty.ClassDeviceObject == &kbdclass);
    Start(&device);
    CHECK(device.Interface == 0 && device.Published == 0);
}

static void ASecondConnectionIsRefusedAndTheFirstStays(void)
{
    struct FAKE_DEVICE device;
    struct FAKE_WDM stranger = {FAKE_IS_WDM, NULL};
    CONNECT_DATA first = PlugConnectStart(&device), second = {&stranger, SERVICE};
    struct FAKE_REQUEST request = Offer(&device, sizeof(second), &second);

    CHECK(request.Sent == 0 && request.Completed == 1 && request.Status == STATUS_SHARING_VIOLATION);
    CHECK(second.ClassDeviceObject == &stranger && second.ClassService == SERVICE);
    CHECK(Typed(first, 0) == device.Published); /* ClassCallback checks that it is the first */
}

/* Refused below, or not even sent: as if nobody had asked, and the same data
 * may come again. */
static void AFailedConnectionLeavesNothing(void)
{
    for (int sent = 0; sent <= 1; sent++) {
        struct FAKE_DEVICE device;
        CONNECT_DATA data = {&kbdclass, SERVICE};
        struct FAKE_REQUEST request;

        CHECK(NT_SUCCESS(Plug(&device)));
        FakeStep = 0, FakeFailAt = sent ? 0 : 1;
        request = Offer(&device, sizeof(data), &data);
        FakeFailAt = 0;
        if (sent) {
            CHECK(data.ClassDeviceObject == &device.Wdm);
            Answer(&device, &request, STATUS_INSUFFICIENT_RESOURCES);
        }
        CHECK(request.Completed == 1 && !NT_SUCCESS(request.Status));
        CHECK(data.ClassDeviceObject == &kbdclass && data.ClassService == SERVICE);
        Start(&device);
        CHECK(device.Interface == 0);
        data = Connect(&device, data);
        Start(&device);
        CHECK(device.Published != 0 && Typed(data, 0) == device.Published);
    }
}

/* Sleep and a new share of resources start a keyboard again. */
static void StartedAgainItTellsOnce(void)
{
    struct FAKE_DEVICE device;

    PlugConnectStart(&device);
    Start(&device);
    CHECK(device.Interface == 1);
}

/* An uninstall deletes the key of the service. keyrx must live with it: mark.rs. */
static void AfterAnUninstallNumbersStartAgain(void)
{
    struct FAKE_DEVICE device;

    PlugConnectStart(&device);
    CHECK(device.Published > 1);
    FakeLastNumber = ~0u, FakeNumberName = NULL;
    PlugConnectStart(&device);
    CHECK(device.Published == 1);
}

static void OtherRequestsGoOn(void)
{
    struct FAKE_DEVICE device;
    struct FAKE_REQUEST sent = {0}, failed = {0};

    CHECK(NT_SUCCESS(Plug(&device)));
    Ask(&device, &sent, 1);
    CHECK(sent.Sent == 1 && sent.Completed == 0);
    FakeStep = 0, FakeFailAt = 1;
    Ask(&device, &failed, 1);
    FakeFailAt = 0;
    CHECK(failed.Sent == 1 && failed.Completed == 1);
}

/* Whichever step of DeviceAdd fails, the answer is an error: Windows leaves us
 * out. Whichever step of the start fails, the keyboard types with a mark that
 * no complete interface explains, and nothing is left open. */
static int EveryFailureLeavesTheKeyboardAlone(void)
{
    struct FAKE_DEVICE device;
    CONNECT_DATA to;
    int adding, starting;

    FakeStep = 0;
    CHECK(NT_SUCCESS(Plug(&device)));
    adding = FakeStep;
    for (FakeFailAt = 1; FakeFailAt <= adding; FakeFailAt++) {
        ULONG before = FakeLastNumber;
        FakeStep = 0;
        CHECK(!NT_SUCCESS(Plug(&device)));
        CHECK(FakeLastNumber >= before); /* a number may be lost, not given twice */
    }
    FakeFailAt = 0;
    PlugConnectStart(&device);
    CHECK(NT_SUCCESS(Plug(&device)));
    to = Connect(&device, (CONNECT_DATA){&kbdclass, SERVICE});
    FakeStep = 0;
    Start(&device);
    starting = FakeStep;
    for (int fail = 1; fail <= starting; fail++) {
        CHECK(NT_SUCCESS(Plug(&device)));
        to = Connect(&device, (CONNECT_DATA){&kbdclass, SERVICE});
        FakeStep = 0, FakeFailAt = fail;
        Start(&device);
        FakeFailAt = 0;
        CHECK(Typed(to, 0) != 0);
        CHECK(fail == starting || device.Published == 0); /* the last step is the property itself */
    }
    FakeLastNumber = 0xFFFF;
    CHECK(!NT_SUCCESS(Plug(&device)));
    return adding + starting;
}

static void WithoutALockTheDriverLoadsButMarksNothing(void)
{
    struct FAKE_DEVICE device;

    FakeLastNumber = ~0u, FakeStep = 0, FakeFailAt = 2;
    CHECK(NT_SUCCESS(Load()));
    FakeFailAt = 0;
    CHECK(!NT_SUCCESS(Plug(&device)));
}

int main(void)
{
    int steps;

    CHECK(NT_SUCCESS(Load()));
    MarksAndChangesNothingElse();
    IsSetUpAsDesigned();
    TwoCopiesSayTheSameNumber();
    ConnectionsThatAreNone();
    ASecondConnectionIsRefusedAndTheFirstStays();
    AFailedConnectionLeavesNothing();
    StartedAgainItTellsOnce();
    AfterAnUninstallNumbersStartAgain();
    OtherRequestsGoOn();
    steps = EveryFailureLeavesTheKeyboardAlone();
    WithoutALockTheDriverLoadsButMarksNothing();
    printf("driver.c on a pretend Windows: ok, %d ways to fail tried\n", steps);
    return 0;
}
