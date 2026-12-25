/* SPDX-License-Identifier: MIT OR AGPL-3.0-or-later */
/*
 * Just enough of Windows to run driver.c as a Linux program: the names that
 * driver.c uses, with pretend behaviour that a test can steer. It remembers how
 * driver.c set things up, counts what is open, and stops the test when a
 * function is called at a higher IRQL than Microsoft allows for it. It shows
 * that our logic is right, not that Windows behaves like this.
 */
#ifndef FAKE_WDK_H
#define FAKE_WDK_H
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

#define _In_
#define _Out_
#define _Inout_
#define _IRQL_requires_(x)
#define VOID void
#define UNREFERENCED_PARAMETER(x) ((void)(x))
#define DbgPrintEx(...) ((void)0)

typedef uint32_t ULONG, *PULONG;
typedef uintptr_t ULONG_PTR;
typedef uint16_t USHORT;
typedef int32_t NTSTATUS;
typedef void *PVOID;
typedef int BOOLEAN;
#define STATUS_SUCCESS 0
#define STATUS_OBJECT_NAME_NOT_FOUND ((NTSTATUS)0xC0000034)
#define STATUS_INSUFFICIENT_RESOURCES ((NTSTATUS)0xC000009A)
#define STATUS_SHARING_VIOLATION ((NTSTATUS)0xC0000043)
#define STATUS_NO_MORE_ENTRIES ((NTSTATUS)0x8000001A)
#define NT_SUCCESS(s) ((s) >= 0)

typedef struct { USHORT UnitId, MakeCode, Flags, Reserved; ULONG ExtraInformation; } KEYBOARD_INPUT_DATA, *PKEYBOARD_INPUT_DATA;
typedef struct FAKE_DEVICE *PDEVICE_OBJECT, *WDFDEVICE, *WDFQUEUE, *WDFIOTARGET;
typedef struct { PDEVICE_OBJECT ClassDeviceObject; PVOID ClassService; } CONNECT_DATA, *PCONNECT_DATA;
typedef void (*PSERVICE_CALLBACK_ROUTINE)(PVOID, PVOID, PVOID, PVOID);
#define IOCTL_INTERNAL_KEYBOARD_CONNECT 0x000B0203

typedef struct { struct { struct { size_t InputBufferLength; PVOID Type3InputBuffer; } DeviceIoControl; } Parameters; } WDF_REQUEST_PARAMETERS;
typedef struct FAKE_REQUEST { WDF_REQUEST_PARAMETERS P; int Sent, SentHow, Completed; NTSTATUS Status; } *WDFREQUEST;
typedef struct { void (*EvtIoInternalDeviceControl)(WDFQUEUE, WDFREQUEST, size_t, size_t, ULONG); int PowerManaged, Dispatch; } WDF_IO_QUEUE_CONFIG;
typedef struct { int Unused; } WDF_OBJECT_ATTRIBUTES;
typedef struct { int Flags; } WDF_REQUEST_SEND_OPTIONS;
typedef struct FAKE_DRIVER { void *Context[4]; } *WDFDRIVER;
typedef struct { int Unused; } WDF_DRIVER_CONFIG;
typedef struct FAKE_INIT { int Filter; } *PWDFDEVICE_INIT;
struct FAKE_DEVICE { void *Context[8]; WDF_IO_QUEUE_CONFIG Queue; int Routed; ULONG Published; };
typedef int *WDFWAITLOCK;
typedef struct FAKE_HANDLE { int Open; } *WDFKEY, *WDFSTRING;
typedef struct { const void *Text; } UNICODE_STRING;
typedef void *PDRIVER_OBJECT, *PUNICODE_STRING;
typedef NTSTATUS DRIVER_INITIALIZE(PDRIVER_OBJECT, PUNICODE_STRING);
typedef NTSTATUS EVT_WDF_DRIVER_DEVICE_ADD(WDFDRIVER, PWDFDEVICE_INIT);
typedef void EVT_WDF_IO_QUEUE_IO_INTERNAL_DEVICE_CONTROL(WDFQUEUE, WDFREQUEST, size_t, size_t, ULONG);

enum { PASSIVE_LEVEL = 0, APC_LEVEL = 1, DISPATCH_LEVEL = 2 };

/* Every pretend call that can fail takes one step; the test names the one that does. */
extern int FakeStep, FakeFailAt, FakeLocked, FakeIrql, FakeOpenHandles, FakeKeyOptions;
extern ULONG FakeLastNumber; /* the volatile registry value; ~0 = not there */
extern const void *FakeNumberName; /* the name it was written under */
extern struct FAKE_DEVICE *FakeNewDevice;
static int FakeLock;

static inline void FakeNeed(int ok, const char *what)
{
    if (!ok) {
        printf("pretend Windows: %s\n", what);
        exit(1);
    }
}
/* As strict as Microsoft's page of each function, or stricter. */
#define FAKE_PASSIVE(name) FakeNeed(FakeIrql == PASSIVE_LEVEL, #name " above PASSIVE_LEVEL")
#define FAKE_DISPATCH(name) FakeNeed(FakeIrql <= DISPATCH_LEVEL, #name " above DISPATCH_LEVEL")
#define PAGED_CODE() FakeNeed(FakeIrql <= APC_LEVEL, "paged code above APC_LEVEL")

static inline NTSTATUS FakeCall(void) { return ++FakeStep == FakeFailAt ? STATUS_INSUFFICIENT_RESOURCES : STATUS_SUCCESS; }
/* Like Windows: nothing is open after an error. */
static inline NTSTATUS FakeOpen(struct FAKE_HANDLE **handle)
{
    NTSTATUS status = FakeCall();

    *handle = NULL;
    if (NT_SUCCESS(status)) {
        *handle = calloc(1, sizeof(**handle));
        FakeNeed(*handle != NULL, "no memory for the test");
        FakeOpenHandles++;
    }
    return status;
}
static inline void FakeClose(struct FAKE_HANDLE *handle) { FakeOpenHandles--, free(handle); }
static inline void FakeUnlock(void) { FakeNeed(--FakeLocked >= 0, "a lock released that nobody holds"); }

#define WDF_DECLARE_CONTEXT_TYPE_WITH_NAME(type, name) \
    static type *name(void *object) { _Static_assert(sizeof(type) <= 32, "room"); return (type *)object; }
#define DEFINE_GUID(name, ...) static const int name = 0
#define DEFINE_DEVPROPKEY(name, ...) static const int name = 0
#define DECLARE_CONST_UNICODE_STRING(name, text) const UNICODE_STRING name = {text}
#define WDF_NO_OBJECT_ATTRIBUTES NULL
enum { FALSE = 0, TRUE = 1, KEY_READ = 1, KEY_WRITE = 2, REG_OPTION_NON_VOLATILE = 0, REG_OPTION_VOLATILE = 1 };
enum { WdfFalse = 0, WdfTrue = 1, WdfUseDefault = 2, LOCALE_NEUTRAL = 0, DEVPROP_TYPE_UINT32 = 7 };
enum { WdfIoQueueDispatchSequential = 1, WdfIoQueueDispatchParallel, WdfIoQueueDispatchManual };
enum { WdfRequestTypeRead = 3, WdfRequestTypeWrite, WdfRequestTypeDeviceControl = 14, WdfRequestTypeDeviceControlInternal };
enum { WDF_REQUEST_SEND_OPTION_TIMEOUT = 1, WDF_REQUEST_SEND_OPTION_SYNCHRONOUS = 2, WDF_REQUEST_SEND_OPTION_SEND_AND_FORGET = 8 };

#define WDF_REQUEST_PARAMETERS_INIT(p) memset(p, 0, sizeof(*(p)))
#define WDF_REQUEST_SEND_OPTIONS_INIT(o, f) ((o)->Flags = (f))
#define WDF_OBJECT_ATTRIBUTES_INIT_CONTEXT_TYPE(a, t) ((void)(a))
#define WDF_IO_QUEUE_CONFIG_INIT(c, d) (memset(c, 0, sizeof(*(c))), (c)->PowerManaged = WdfUseDefault, (c)->Dispatch = (d))
#define WDF_DRIVER_CONFIG_INIT(c, f) ((void)(c), (void)(f))
#define WdfRequestGetParameters(r, p) (FAKE_DISPATCH(WdfRequestGetParameters), *(p) = (r)->P)
#define WdfWdmDeviceGetWdfDeviceHandle(d) (d)
#define WdfDeviceWdmGetDeviceObject(d) (d)
#define WdfIoQueueGetDevice(q) (q)
#define WdfDeviceGetIoTarget(d) (d)
#define WdfRequestSend(r, t, o) (FAKE_DISPATCH(WdfRequestSend), (void)(t), (r)->SentHow = (o)->Flags, (r)->Sent++, NT_SUCCESS(FakeCall()))
#define WdfRequestGetStatus(r) STATUS_INSUFFICIENT_RESOURCES
#define WdfRequestComplete(r, s) (FAKE_DISPATCH(WdfRequestComplete), (r)->Status = (s), (r)->Completed++)
#define WdfWaitLockAcquire(l, t) (FAKE_PASSIVE(WdfWaitLockAcquire), (void)(l), FakeLocked++)
#define WdfWaitLockRelease(l) (FAKE_DISPATCH(WdfWaitLockRelease), (void)(l), FakeUnlock())
#define WdfWaitLockCreate(a, l) (FAKE_PASSIVE(WdfWaitLockCreate), *(l) = &FakeLock, FakeCall())
#define WdfDriverCreate(o, p, a, c, d) (FAKE_PASSIVE(WdfDriverCreate), (void)(p), *(d) = (WDFDRIVER)(o), FakeCall())
#define WdfDriverOpenPersistentStateRegistryKey(d, m, a, k) (FAKE_PASSIVE(WdfDriverOpenPersistentStateRegistryKey), FakeOpen(k))
#define WdfRegistryCreateKey(p, n, m, o, d, a, k) (FAKE_PASSIVE(WdfRegistryCreateKey), FakeNeed((p) != NULL, "key below nothing"), (void)(n), FakeKeyOptions = (o), FakeOpen(k))
#define WdfRegistryClose(k) (FAKE_PASSIVE(WdfRegistryClose), FakeClose(k))
#define WdfFdoInitSetFilter(i) ((i)->Filter = 1)
#define WdfDeviceCreate(i, a, d) (FAKE_PASSIVE(WdfDeviceCreate), *(d) = FakeNewDevice, FakeCall())
#define WdfIoQueueCreate(d, c, a, q) (FAKE_PASSIVE(WdfIoQueueCreate), (d)->Queue = *(c), *(q) = (d), FakeCall())
#define WdfDeviceConfigureRequestDispatching(d, q, t) (FAKE_PASSIVE(WdfDeviceConfigureRequestDispatching), (q)->Routed = (t), FakeCall())
#define WdfDeviceCreateDeviceInterface(d, g, r) (FAKE_PASSIVE(WdfDeviceCreateDeviceInterface), (void)(d), FakeCall())
#define WdfStringCreate(t, a, s) (FAKE_PASSIVE(WdfStringCreate), FakeOpen(s))
#define WdfDeviceRetrieveDeviceInterfaceString(d, g, r, s) (FAKE_PASSIVE(WdfDeviceRetrieveDeviceInterfaceString), (void)(d), FakeCall())
#define WdfStringGetUnicodeString(s, u) (FAKE_PASSIVE(WdfStringGetUnicodeString), (u)->Text = (s))
#define WdfObjectDelete(o) (FAKE_PASSIVE(WdfObjectDelete), FakeClose(o))
#define IoSetDeviceInterfacePropertyData(l, k, c, f, t, s, v) (FAKE_PASSIVE(IoSetDeviceInterfacePropertyData), FakeNeed((t) == DEVPROP_TYPE_UINT32 && (s) == 4, "wrong kind of property"), FakeNewDevice->Published = *(v), FakeCall())

static inline NTSTATUS WdfRegistryQueryULong(WDFKEY key, const UNICODE_STRING *name, ULONG *value)
{
    int there = FakeLastNumber != ~0u && (FakeNumberName == NULL || wcscmp(name->Text, FakeNumberName) == 0);

    FAKE_PASSIVE(WdfRegistryQueryULong);
    FakeNeed(key != NULL, "value of no key");
    *value = there ? FakeLastNumber : 0;
    return !NT_SUCCESS(FakeCall()) ? STATUS_INSUFFICIENT_RESOURCES : there ? 0 : STATUS_OBJECT_NAME_NOT_FOUND;
}
static inline NTSTATUS WdfRegistryAssignULong(WDFKEY key, const UNICODE_STRING *name, ULONG value)
{
    FAKE_PASSIVE(WdfRegistryAssignULong);
    FakeNeed(key != NULL, "value of no key");
    FakeLastNumber = value, FakeNumberName = name->Text;
    return FakeCall();
}
#endif
