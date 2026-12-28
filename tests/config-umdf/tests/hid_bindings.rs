// Copyright (c) Microsoft Corporation
// License: MIT OR Apache-2.0

//! Checks that declarations from `hidport.h`, which is located in the `km`
//! include directory, are available to UMDF drivers.

use wdk_sys::{HID_DESCRIPTOR, HID_DEVICE_ATTRIBUTES, hid::HidRegisterMinidriver};

#[test]
fn hidport_types_are_generated() {
    assert_eq!(size_of::<HID_DESCRIPTOR>(), 9);
    assert_eq!(size_of::<HID_DEVICE_ATTRIBUTES>(), 32);
}

#[test]
fn hidport_functions_are_generated() {
    // Only name the function, since it can't be linked in user mode
    assert_eq!(size_of_val(&HidRegisterMinidriver), 0);
}
