/* SPDX-License-Identifier: AGPL-3.0-or-later */
/*
 * Just enough of Windows to run driver.c as a Linux program: the names that
 * driver.c uses, with pretend behaviour that a test can steer. It shows that
 * our logic is right, not that Windows behaves like this.
 */
#ifndef FAKE_WDK_H
#define FAKE_WDK_H
#include <stddef.h>
#include <stdint.h>
#include <string.h>

#define _In_
#define _Out_
#define _Inout_
#define _IRQL_requires_(x)
#define VOID void
#define PAGED_CODE() ((void)0)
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
#define STATUS_NO_MORE_ENTRIES ((NTSTATUS)0x8000001A)
#define NT_SUCCESS(s) ((s) >= 0)

typedef struct { USHORT UnitId, MakeCode, Flags, Reserved; ULONG ExtraInformation; } KEYBOARD_INPUT_DATA, *PKEYBOARD_INPUT_DATA;
typedef struct FAKE_DEVICE *PDEVICE_OBJECT, *WDFDEVICE, *WDFQUEUE, *WDFIOTARGET;
typedef struct { PDEVICE_OBJECT ClassDeviceObject; PVOID ClassService; } CONNECT_DATA, *PCONNECT_DATA;
typedef void (*PSERVICE_CALLBACK_ROUTINE)(PVOID, PVOID, PVOID, PVOID);
#define IOCTL_INTERNAL_KEYBOARD_CONNECT 0x000B0203

typedef struct { struct { struct { size_t InputBufferLength; PVOID Type3InputBuffer; } DeviceIoControl; } Parameters; } WDF_REQUEST_PARAMETERS;
typedef struct FAKE_REQUEST { WDF_REQUEST_PARAMETERS P; int Sent, Completed; } *WDFREQUEST;
typedef struct { void (*EvtIoInternalDeviceControl)(WDFQUEUE, WDFREQUEST, size_t, size_t, ULONG); int PowerManaged; } WDF_IO_QUEUE_CONFIG;
typedef struct { int Unused; } WDF_OBJECT_ATTRIBUTES, WDF_REQUEST_SEND_OPTIONS;
typedef struct FAKE_DRIVER { void *Context[4]; } *WDFDRIVER;
typedef struct { int Unused; } WDF_DRIVER_CONFIG;
typedef struct FAKE_INIT { int Filter; } *PWDFDEVICE_INIT;
struct FAKE_DEVICE { void *Context[8]; WDF_IO_QUEUE_CONFIG Queue; ULONG Published; };
typedef int *WDFWAITLOCK, *WDFKEY, *WDFSTRING;
typedef struct { int Unused; } UNICODE_STRING;
typedef void *PDRIVER_OBJECT, *PUNICODE_STRING;
typedef NTSTATUS DRIVER_INITIALIZE(PDRIVER_OBJECT, PUNICODE_STRING);
typedef NTSTATUS EVT_WDF_DRIVER_DEVICE_ADD(WDFDRIVER, PWDFDEVICE_INIT);
typedef void EVT_WDF_IO_QUEUE_IO_INTERNAL_DEVICE_CONTROL(WDFQUEUE, WDFREQUEST, size_t, size_t, ULONG);

/* Every pretend call that can fail takes one step; the test names the one that does. */
extern int FakeStep, FakeFailAt, FakeLocked;
extern ULONG FakeLastNumber; /* the volatile registry value; ~0 = not there */
extern struct FAKE_DEVICE *FakeNewDevice;
static inline NTSTATUS FakeCall(void) { return ++FakeStep == FakeFailAt ? STATUS_INSUFFICIENT_RESOURCES : STATUS_SUCCESS; }
static int FakeHandle;

#define WDF_DECLARE_CONTEXT_TYPE_WITH_NAME(type, name) \
    static type *name(void *object) { _Static_assert(sizeof(type) <= 32, "room"); return (type *)object; }
#define DEFINE_GUID(name, ...) static const int name = 0
#define DEFINE_DEVPROPKEY(name, ...) static const int name = 0
#define DECLARE_CONST_UNICODE_STRING(name, text) const UNICODE_STRING name = {0}
#define WDF_NO_OBJECT_ATTRIBUTES NULL
enum { KEY_READ = 1, KEY_WRITE = 2, REG_OPTION_VOLATILE = 1, WdfFalse = 0, WdfIoQueueDispatchParallel, WdfRequestTypeDeviceControlInternal, WDF_REQUEST_SEND_OPTION_SEND_AND_FORGET, LOCALE_NEUTRAL = 0, DEVPROP_TYPE_UINT32 };

#define WDF_REQUEST_PARAMETERS_INIT(p) memset(p, 0, sizeof(*(p)))
#define WDF_REQUEST_SEND_OPTIONS_INIT(o, f) ((void)(o))
#define WDF_OBJECT_ATTRIBUTES_INIT_CONTEXT_TYPE(a, t) ((void)(a))
#define WDF_IO_QUEUE_CONFIG_INIT(c, d) memset(c, 0, sizeof(*(c)))
#define WDF_DRIVER_CONFIG_INIT(c, f) ((void)(c), (void)(f))
#define WdfRequestGetParameters(r, p) (*(p) = (r)->P)
#define WdfWdmDeviceGetWdfDeviceHandle(d) (d)
#define WdfDeviceWdmGetDeviceObject(d) (d)
#define WdfIoQueueGetDevice(q) (q)
#define WdfDeviceGetIoTarget(d) (d)
#define WdfRequestSend(r, t, o) ((void)(t), (r)->Sent++, NT_SUCCESS(FakeCall()))
#define WdfRequestGetStatus(r) STATUS_INSUFFICIENT_RESOURCES
#define WdfRequestComplete(r, s) ((r)->Completed++)
#define WdfWaitLockAcquire(l, t) ((void)(l), FakeLocked++)
#define WdfWaitLockRelease(l) ((void)(l), FakeLocked--)
#define WdfWaitLockCreate(a, l) (*(l) = &FakeHandle, FakeCall())
#define WdfDriverCreate(o, p, a, c, d) ((void)(p), *(d) = (WDFDRIVER)(o), FakeCall())
#define WdfDriverOpenPersistentStateRegistryKey(d, m, a, k) (*(k) = &FakeHandle, FakeCall())
#define WdfRegistryCreateKey(p, n, m, o, d, a, k) ((void)(n), *(k) = &FakeHandle, FakeCall())
#define WdfRegistryClose(k) ((void)(k))
#define WdfFdoInitSetFilter(i) ((i)->Filter = 1)
#define WdfDeviceCreate(i, a, d) (*(d) = FakeNewDevice, FakeCall())
#define WdfIoQueueCreate(d, c, a, q) ((d)->Queue = *(c), *(q) = (d), FakeCall())
#define WdfDeviceConfigureRequestDispatching(d, q, t) ((void)(q), FakeCall())
#define WdfDeviceCreateDeviceInterface(d, g, r) ((void)(d), FakeCall())
#define WdfStringCreate(t, a, s) (*(s) = &FakeHandle, FakeCall())
#define WdfDeviceRetrieveDeviceInterfaceString(d, g, r, s) ((void)(d), FakeCall())
#define WdfStringGetUnicodeString(s, u) memset(u, 0, sizeof(*(u)))
#define WdfObjectDelete(o) ((void)(o))
#define IoSetDeviceInterfacePropertyData(l, k, c, f, t, s, v) (FakeNewDevice->Published = *(v), FakeCall())

static inline NTSTATUS WdfRegistryQueryULong(WDFKEY key, const UNICODE_STRING *name, ULONG *value)
{
    (void)key, (void)name, *value = FakeLastNumber == ~0u ? 0 : FakeLastNumber;
    return !NT_SUCCESS(FakeCall()) ? STATUS_INSUFFICIENT_RESOURCES : FakeLastNumber == ~0u ? STATUS_OBJECT_NAME_NOT_FOUND : 0;
}
static inline NTSTATUS WdfRegistryAssignULong(WDFKEY key, const UNICODE_STRING *name, ULONG value)
{
    (void)key, (void)name, FakeLastNumber = value;
    return FakeCall();
}
#endif
