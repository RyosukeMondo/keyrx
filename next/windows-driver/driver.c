/* SPDX-License-Identifier: AGPL-3.0-or-later */
/*
 * keyrxmark: writes the number of the keyboard into each key event.
 *
 *   Win32 <- kbdclass <- THIS <- kbdhid or i8042prt <- keyboard
 *
 * It never stops, adds, reorders, stores or sends a key, and it does not look
 * at which key it is. It has no control device and offers nothing to programs.
 *
 * One rule for trouble: a keyboard is marked completely, or this driver is not
 * in its stack at all. When EvtDriverDeviceAdd of a filter returns an error,
 * Windows "builds the device stack without the filter driver" (Microsoft,
 * EVT_WDF_DRIVER_DEVICE_ADD), and the keyboard types as before.
 *
 * Design and sources: docs/rebuild/27-windows-driver.md
 */
#include <ntddk.h>
#include <wdf.h>
#include <initguid.h>
#include <devpropdef.h>
#include <ntddkbd.h>
#include <kbdmou.h>

#include "keyrx_mark.h"
#include "keyrx_public.h"

typedef struct _KEYRX_DRIVER {
    WDFWAITLOCK NumberLock;
} KEYRX_DRIVER;
WDF_DECLARE_CONTEXT_TYPE_WITH_NAME(KEYRX_DRIVER, KeyrxDriver)

typedef struct _KEYRX_KEYBOARD {
    CONNECT_DATA Class; /* where kbdclass wants the events; empty until it asks */
    ULONG Mark;
} KEYRX_KEYBOARD;
WDF_DECLARE_CONTEXT_TYPE_WITH_NAME(KEYRX_KEYBOARD, KeyrxKeyboard)

DRIVER_INITIALIZE DriverEntry;
EVT_WDF_DRIVER_DEVICE_ADD KeyrxDeviceAdd;
EVT_WDF_IO_QUEUE_IO_INTERNAL_DEVICE_CONTROL KeyrxInternalControl;

#ifdef ALLOC_PRAGMA
#pragma alloc_text(INIT, DriverEntry)
#pragma alloc_text(PAGE, KeyrxDeviceAdd)
#endif

/*
 * Called by the keyboard's own driver at DISPATCH_LEVEL with the events
 * [start, end). Not paged, takes no lock, allocates nothing.
 *
 * kbdclass may take fewer events than there are. It says so in `consumed`, and
 * the driver below offers the rest again; those then carry our mark already.
 */
static VOID KeyrxServiceCallback(_In_ PVOID NormalContext, _In_ PVOID SystemArgument1,
                                 _In_ PVOID SystemArgument2, _Inout_ PVOID SystemArgument3)
{
    PDEVICE_OBJECT self = (PDEVICE_OBJECT)NormalContext;
    PKEYBOARD_INPUT_DATA start = (PKEYBOARD_INPUT_DATA)SystemArgument1;
    PKEYBOARD_INPUT_DATA end = (PKEYBOARD_INPUT_DATA)SystemArgument2;
    KEYRX_KEYBOARD *keyboard = KeyrxKeyboard(WdfWdmDeviceGetWdfDeviceHandle(self));
    PSERVICE_CALLBACK_ROUTINE next = (PSERVICE_CALLBACK_ROUTINE)(ULONG_PTR)keyboard->Class.ClassService;
    PKEYBOARD_INPUT_DATA event;

    for (event = start; event < end; event++) {
        event->ExtraInformation = KeyrxMarkOver(event->ExtraInformation, keyboard->Mark);
    }
    next(keyboard->Class.ClassDeviceObject, start, end, SystemArgument3);
}

/*
 * kbdclass tells the keyboard's driver where to deliver events. We remember
 * that place and put ourselves there. A request without a place goes on
 * unchanged; no event can come from it.
 *
 * A second connection is refused, as Microsoft describes it for such a filter:
 * "supports only one connect request". The first one stays. Passed on, it could
 * bring events without a mark while our interface says "marked".
 */
static NTSTATUS KeyrxTakeConnection(_In_ WDFDEVICE Device, _In_ WDFREQUEST Request)
{
    KEYRX_KEYBOARD *keyboard = KeyrxKeyboard(Device);
    WDF_REQUEST_PARAMETERS parameters;
    PCONNECT_DATA connect;

    WDF_REQUEST_PARAMETERS_INIT(&parameters);
    WdfRequestGetParameters(Request, &parameters);
    connect = (PCONNECT_DATA)parameters.Parameters.DeviceIoControl.Type3InputBuffer;
    if (parameters.Parameters.DeviceIoControl.InputBufferLength < sizeof(*connect) || connect == NULL ||
        connect->ClassService == NULL) {
        return STATUS_SUCCESS;
    }
    if (keyboard->Class.ClassService != NULL) {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL, "keyrxmark: second connection refused\n");
        return STATUS_SHARING_VIOLATION;
    }
    keyboard->Class = *connect;
    connect->ClassDeviceObject = WdfDeviceWdmGetDeviceObject(Device);
    connect->ClassService = (PVOID)(ULONG_PTR)KeyrxServiceCallback;
    return STATUS_SUCCESS;
}

/* Only kernel code can send these requests. All but a second connection go on
 * to the driver below. */
VOID KeyrxInternalControl(_In_ WDFQUEUE Queue, _In_ WDFREQUEST Request, _In_ size_t OutputBufferLength,
                          _In_ size_t InputBufferLength, _In_ ULONG IoControlCode)
{
    WDFDEVICE device = WdfIoQueueGetDevice(Queue);
    WDF_REQUEST_SEND_OPTIONS options;
    NTSTATUS status = STATUS_SUCCESS;

    UNREFERENCED_PARAMETER(OutputBufferLength);
    UNREFERENCED_PARAMETER(InputBufferLength);

    if (IoControlCode == IOCTL_INTERNAL_KEYBOARD_CONNECT) {
        status = KeyrxTakeConnection(device, Request);
    }
    if (!NT_SUCCESS(status)) {
        WdfRequestComplete(Request, status);
        return;
    }
    WDF_REQUEST_SEND_OPTIONS_INIT(&options, WDF_REQUEST_SEND_OPTION_SEND_AND_FORGET);
    if (!WdfRequestSend(Request, WdfDeviceGetIoTarget(device), &options)) {
        WdfRequestComplete(Request, WdfRequestGetStatus(Request));
    }
}

/*
 * The number after the last one given. It is kept in a volatile registry key
 * below the key of this service: it outlives an unload of the driver and ends
 * with the boot. It also ends when the driver is uninstalled, because the key of
 * the service goes. So a number can return within one boot, and a program must
 * forget it when the interface that carried it goes (keyrx: test/mark.rs).
 */
_IRQL_requires_(PASSIVE_LEVEL)
static NTSTATUS KeyrxTakeNumber(_In_ WDFDRIVER Driver, _Out_ PULONG Number)
{
    DECLARE_CONST_UNICODE_STRING(keyName, L"ThisBoot");
    DECLARE_CONST_UNICODE_STRING(valueName, L"LastNumber");
    WDFKEY state = NULL;
    WDFKEY boot = NULL;
    ULONG last = 0;
    NTSTATUS status;

    *Number = 0;
    if (KeyrxDriver(Driver)->NumberLock == NULL) {
        return STATUS_INSUFFICIENT_RESOURCES;
    }
    WdfWaitLockAcquire(KeyrxDriver(Driver)->NumberLock, NULL);
    status = WdfDriverOpenPersistentStateRegistryKey(Driver, KEY_READ | KEY_WRITE, WDF_NO_OBJECT_ATTRIBUTES, &state);
    if (NT_SUCCESS(status)) {
        status = WdfRegistryCreateKey(state, &keyName, KEY_READ | KEY_WRITE, REG_OPTION_VOLATILE, NULL,
                                      WDF_NO_OBJECT_ATTRIBUTES, &boot);
    }
    if (NT_SUCCESS(status)) {
        status = WdfRegistryQueryULong(boot, &valueName, &last);
        if (status == STATUS_OBJECT_NAME_NOT_FOUND) {
            status = STATUS_SUCCESS; /* the first keyboard of this boot */
        }
    }
    if (NT_SUCCESS(status)) {
        *Number = KeyrxNextNumber(last);
        status = *Number != 0 ? WdfRegistryAssignULong(boot, &valueName, *Number) : STATUS_NO_MORE_ENTRIES;
    }
    if (boot != NULL) {
        WdfRegistryClose(boot);
    }
    if (state != NULL) {
        WdfRegistryClose(state);
    }
    WdfWaitLockRelease(KeyrxDriver(Driver)->NumberLock);
    return status;
}

/* Tell programs the number. The framework enables the interface when the
 * keyboard starts and disables it when it stops, so the table cannot be old. */
_IRQL_requires_(PASSIVE_LEVEL)
static NTSTATUS KeyrxPublish(_In_ WDFDEVICE Device, _In_ ULONG Number)
{
    WDFSTRING name = NULL;
    UNICODE_STRING link;
    NTSTATUS status;

    status = WdfDeviceCreateDeviceInterface(Device, &GUID_DEVINTERFACE_KEYRX_MARKED_KEYBOARD, NULL);
    if (NT_SUCCESS(status)) {
        status = WdfStringCreate(NULL, WDF_NO_OBJECT_ATTRIBUTES, &name);
    }
    if (NT_SUCCESS(status)) {
        status = WdfDeviceRetrieveDeviceInterfaceString(Device, &GUID_DEVINTERFACE_KEYRX_MARKED_KEYBOARD, NULL, name);
    }
    if (NT_SUCCESS(status)) {
        WdfStringGetUnicodeString(name, &link);
        status = IoSetDeviceInterfacePropertyData(&link, &DEVPKEY_Keyrx_KeyboardNumber, LOCALE_NEUTRAL, 0,
                                                  DEVPROP_TYPE_UINT32, sizeof(Number), &Number);
    }
    if (name != NULL) {
        WdfObjectDelete(name);
    }
    return status;
}

/* One queue, for the internal requests only; the framework sends every other
 * kind to the driver below by itself. Not held back while the keyboard sleeps. */
_IRQL_requires_(PASSIVE_LEVEL)
static NTSTATUS KeyrxListen(_In_ WDFDEVICE Device)
{
    WDF_IO_QUEUE_CONFIG config;
    WDFQUEUE queue;
    NTSTATUS status;

    WDF_IO_QUEUE_CONFIG_INIT(&config, WdfIoQueueDispatchParallel);
    config.PowerManaged = WdfFalse;
    config.EvtIoInternalDeviceControl = KeyrxInternalControl;
    status = WdfIoQueueCreate(Device, &config, WDF_NO_OBJECT_ATTRIBUTES, &queue);
    if (NT_SUCCESS(status)) {
        status = WdfDeviceConfigureRequestDispatching(Device, queue, WdfRequestTypeDeviceControlInternal);
    }
    return status;
}

NTSTATUS KeyrxDeviceAdd(_In_ WDFDRIVER Driver, _Inout_ PWDFDEVICE_INIT DeviceInit)
{
    WDF_OBJECT_ATTRIBUTES attributes;
    WDFDEVICE device;
    ULONG number = 0;
    NTSTATUS status;

    PAGED_CODE();

    WdfFdoInitSetFilter(DeviceInit);
    WDF_OBJECT_ATTRIBUTES_INIT_CONTEXT_TYPE(&attributes, KEYRX_KEYBOARD);
    status = WdfDeviceCreate(&DeviceInit, &attributes, &device);
    if (NT_SUCCESS(status)) {
        status = KeyrxTakeNumber(Driver, &number);
    }
    if (NT_SUCCESS(status)) {
        KeyrxKeyboard(device)->Mark = KeyrxMarkOf(number);
        status = KeyrxListen(device);
    }
    if (NT_SUCCESS(status)) {
        status = KeyrxPublish(device, number);
    }
    /* On an error the framework removes the device object and leaves us out. */
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, NT_SUCCESS(status) ? DPFLTR_INFO_LEVEL : DPFLTR_ERROR_LEVEL,
               "keyrxmark: keyboard number %lu, status 0x%08X\n", number, (ULONG)status);
    return status;
}

NTSTATUS DriverEntry(_In_ PDRIVER_OBJECT DriverObject, _In_ PUNICODE_STRING RegistryPath)
{
    WDF_DRIVER_CONFIG config;
    WDF_OBJECT_ATTRIBUTES attributes;
    WDFDRIVER driver;
    NTSTATUS status;

    WDF_DRIVER_CONFIG_INIT(&config, KeyrxDeviceAdd);
    WDF_OBJECT_ATTRIBUTES_INIT_CONTEXT_TYPE(&attributes, KEYRX_DRIVER);
    status = WdfDriverCreate(DriverObject, RegistryPath, &attributes, &config, &driver);
    if (NT_SUCCESS(status) &&
        !NT_SUCCESS(WdfWaitLockCreate(WDF_NO_OBJECT_ATTRIBUTES, &KeyrxDriver(driver)->NumberLock))) {
        /* Failing here would stop the keyboard. Failing for each keyboard does not. */
        KeyrxDriver(driver)->NumberLock = NULL;
    }
    return status;
}
