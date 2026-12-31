// Copyright (c) Microsoft Corporation
// License: MIT OR Apache-2.0

//! Rust versions of the `WDF_*_INIT` functions. These are `FORCEINLINE`
//! functions in the WDF headers, so bindgen does not generate bindings for
//! them.
//!
//! Each one returns the initialized structure instead of writing to an out
//! parameter. `Size` is always the size the driver was compiled with.

use crate::types::{
    _WDF_EXECUTION_LEVEL,
    _WDF_IO_QUEUE_DISPATCH_TYPE,
    _WDF_SYNCHRONIZATION_SCOPE,
    _WDF_TRI_STATE,
    PFN_WDF_DRIVER_DEVICE_ADD,
    PFN_WDF_TIMER,
    ULONG,
    WDF_DRIVER_CONFIG,
    WDF_IO_QUEUE_CONFIG,
    WDF_IO_QUEUE_DISPATCH_TYPE,
    WDF_OBJECT_ATTRIBUTES,
    WDF_REQUEST_SEND_OPTIONS,
    WDF_TIMER_CONFIG,
};

/// Returns the size of `T` as the [`ULONG`] that WDF structures store in their
/// `Size` field.
#[allow(
    clippy::cast_possible_truncation,
    reason = "the assert guarantees that the size fits in a ULONG"
)]
const fn structure_size<T>() -> ULONG {
    const { assert!(size_of::<T>() <= ULONG::MAX as usize) };
    size_of::<T>() as ULONG
}

/// Creates a [`WDF_DRIVER_CONFIG`]. See [WDF_DRIVER_CONFIG_INIT](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/wdfdriver/nf-wdfdriver-wdf_driver_config_init).
#[must_use]
#[allow(non_snake_case)]
pub fn WDF_DRIVER_CONFIG_INIT(
    evt_driver_device_add: PFN_WDF_DRIVER_DEVICE_ADD,
) -> WDF_DRIVER_CONFIG {
    WDF_DRIVER_CONFIG {
        Size: structure_size::<WDF_DRIVER_CONFIG>(),
        EvtDriverDeviceAdd: evt_driver_device_add,
        ..WDF_DRIVER_CONFIG::default()
    }
}

/// Creates a [`WDF_OBJECT_ATTRIBUTES`] that inherits its execution level and
/// synchronization scope from the parent object. See [WDF_OBJECT_ATTRIBUTES_INIT](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/wdfobject/nf-wdfobject-wdf_object_attributes_init).
///
/// Zeroed attributes are not equivalent: `0` is not a valid value for either
/// setting.
#[must_use]
#[allow(non_snake_case)]
pub fn WDF_OBJECT_ATTRIBUTES_INIT() -> WDF_OBJECT_ATTRIBUTES {
    WDF_OBJECT_ATTRIBUTES {
        Size: structure_size::<WDF_OBJECT_ATTRIBUTES>(),
        ExecutionLevel: _WDF_EXECUTION_LEVEL::WdfExecutionLevelInheritFromParent,
        SynchronizationScope: _WDF_SYNCHRONIZATION_SCOPE::WdfSynchronizationScopeInheritFromParent,
        ..WDF_OBJECT_ATTRIBUTES::default()
    }
}

/// Creates a [`WDF_IO_QUEUE_CONFIG`] for a queue that is not the device's
/// default queue. See [WDF_IO_QUEUE_CONFIG_INIT](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/wdfio/nf-wdfio-wdf_io_queue_config_init).
///
/// For parallel queues, this also removes the limit on how many requests the
/// framework presents at once. A zeroed structure leaves that limit at `0`.
#[must_use]
#[allow(non_snake_case)]
pub fn WDF_IO_QUEUE_CONFIG_INIT(dispatch_type: WDF_IO_QUEUE_DISPATCH_TYPE) -> WDF_IO_QUEUE_CONFIG {
    let mut config = WDF_IO_QUEUE_CONFIG {
        Size: structure_size::<WDF_IO_QUEUE_CONFIG>(),
        PowerManaged: _WDF_TRI_STATE::WdfUseDefault,
        DispatchType: dispatch_type,
        ..WDF_IO_QUEUE_CONFIG::default()
    };
    if dispatch_type == _WDF_IO_QUEUE_DISPATCH_TYPE::WdfIoQueueDispatchParallel {
        config.Settings.Parallel.NumberOfPresentedRequests = ULONG::MAX;
    }
    config
}

/// Creates a [`WDF_IO_QUEUE_CONFIG`] for the device's default queue. See
/// [WDF_IO_QUEUE_CONFIG_INIT_DEFAULT_QUEUE](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/wdfio/nf-wdfio-wdf_io_queue_config_init_default_queue)
/// and [`WDF_IO_QUEUE_CONFIG_INIT`].
#[must_use]
#[allow(non_snake_case)]
pub fn WDF_IO_QUEUE_CONFIG_INIT_DEFAULT_QUEUE(
    dispatch_type: WDF_IO_QUEUE_DISPATCH_TYPE,
) -> WDF_IO_QUEUE_CONFIG {
    WDF_IO_QUEUE_CONFIG {
        DefaultQueue: 1,
        ..WDF_IO_QUEUE_CONFIG_INIT(dispatch_type)
    }
}

/// Creates a [`WDF_REQUEST_SEND_OPTIONS`] with the given
/// `WDF_REQUEST_SEND_OPTIONS_FLAGS`. See [WDF_REQUEST_SEND_OPTIONS_INIT](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/wdfrequest/nf-wdfrequest-wdf_request_send_options_init).
#[must_use]
#[allow(non_snake_case)]
pub fn WDF_REQUEST_SEND_OPTIONS_INIT(flags: ULONG) -> WDF_REQUEST_SEND_OPTIONS {
    WDF_REQUEST_SEND_OPTIONS {
        Size: structure_size::<WDF_REQUEST_SEND_OPTIONS>(),
        Flags: flags,
        ..WDF_REQUEST_SEND_OPTIONS::default()
    }
}

/// Creates a [`WDF_TIMER_CONFIG`] for a one-shot timer with automatic
/// serialization. See [WDF_TIMER_CONFIG_INIT](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/wdftimer/nf-wdftimer-wdf_timer_config_init).
#[must_use]
#[allow(non_snake_case)]
pub fn WDF_TIMER_CONFIG_INIT(evt_timer_func: PFN_WDF_TIMER) -> WDF_TIMER_CONFIG {
    WDF_TIMER_CONFIG {
        Size: structure_size::<WDF_TIMER_CONFIG>(),
        EvtTimerFunc: evt_timer_func,
        AutomaticSerialization: 1,
        ..WDF_TIMER_CONFIG::default()
    }
}
