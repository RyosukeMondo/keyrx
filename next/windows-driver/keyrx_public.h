/* SPDX-License-Identifier: MIT OR AGPL-3.0-or-later */
/*
 * What a program may know about the driver. Include <initguid.h> first in the
 * one file that defines the values.
 *
 * A keyboard is marked exactly while its interface of this class is enabled.
 * The property on the interface holds the number (DEVPROP_TYPE_UINT32); the
 * instance path of the keyboard is in DEVPKEY_Device_InstanceId.
 *
 * An interface without the property, or with 0, counts as no interface.
 * A number means nothing without its interface: forget it when the interface
 * goes, read it again when one comes. After an uninstall numbers start again.
 */
#ifndef KEYRX_PUBLIC_H
#define KEYRX_PUBLIC_H

/* {5d1c6a3e-0c0f-4d0c-9b0e-5f3f7f6b2a41} */
DEFINE_GUID(GUID_DEVINTERFACE_KEYRX_MARKED_KEYBOARD,
    0x5d1c6a3e, 0x0c0f, 0x4d0c, 0x9b, 0x0e, 0x5f, 0x3f, 0x7f, 0x6b, 0x2a, 0x41);

/* {b2f0e6a7-3c58-4f7e-8a55-1d9f0c7e6b13}, 2 */
DEFINE_DEVPROPKEY(DEVPKEY_Keyrx_KeyboardNumber,
    0xb2f0e6a7, 0x3c58, 0x4f7e, 0x8a, 0x55, 0x1d, 0x9f, 0x0c, 0x7e, 0x6b, 0x13, 2);

#endif
