// Copyright (c) Microsoft Corporation
// License: MIT OR Apache-2.0

#[cfg(test)]
mod tests {
    use wdk_sys::{
        _WDF_EXECUTION_LEVEL,
        _WDF_IO_QUEUE_DISPATCH_TYPE,
        _WDF_SYNCHRONIZATION_SCOPE,
        _WDF_TRI_STATE,
        NTSTATUS,
        PWDFDEVICE_INIT,
        ULONG,
        WDFDRIVER,
        WDFTIMER,
        wdf::{
            WDF_DRIVER_CONFIG_INIT,
            WDF_IO_QUEUE_CONFIG_INIT,
            WDF_IO_QUEUE_CONFIG_INIT_DEFAULT_QUEUE,
            WDF_OBJECT_ATTRIBUTES_INIT,
            WDF_REQUEST_SEND_OPTIONS_INIT,
            WDF_TIMER_CONFIG_INIT,
        },
    };

    extern "C" fn device_add(_: WDFDRIVER, _: PWDFDEVICE_INIT) -> NTSTATUS {
        0
    }

    extern "C" fn timer(_: WDFTIMER) {}

    #[test]
    fn sizes_are_set() {
        fn check<T>(size: ULONG, _: &T) {
            assert_eq!(size as usize, size_of::<T>());
        }
        let driver = WDF_DRIVER_CONFIG_INIT(None);
        check(driver.Size, &driver);
        let attributes = WDF_OBJECT_ATTRIBUTES_INIT();
        check(attributes.Size, &attributes);
        let queue = WDF_IO_QUEUE_CONFIG_INIT(_WDF_IO_QUEUE_DISPATCH_TYPE::WdfIoQueueDispatchManual);
        check(queue.Size, &queue);
        let queue = WDF_IO_QUEUE_CONFIG_INIT_DEFAULT_QUEUE(
            _WDF_IO_QUEUE_DISPATCH_TYPE::WdfIoQueueDispatchManual,
        );
        check(queue.Size, &queue);
        let options = WDF_REQUEST_SEND_OPTIONS_INIT(0);
        check(options.Size, &options);
        let timer = WDF_TIMER_CONFIG_INIT(None);
        check(timer.Size, &timer);
    }

    #[test]
    fn object_attributes_inherit_from_parent() {
        let attributes = WDF_OBJECT_ATTRIBUTES_INIT();
        assert_eq!(
            attributes.ExecutionLevel,
            _WDF_EXECUTION_LEVEL::WdfExecutionLevelInheritFromParent
        );
        assert_eq!(
            attributes.SynchronizationScope,
            _WDF_SYNCHRONIZATION_SCOPE::WdfSynchronizationScopeInheritFromParent
        );
    }

    #[test]
    fn only_parallel_queues_get_a_request_limit() {
        for (dispatch_type, limit) in [
            (
                _WDF_IO_QUEUE_DISPATCH_TYPE::WdfIoQueueDispatchParallel,
                ULONG::MAX,
            ),
            (_WDF_IO_QUEUE_DISPATCH_TYPE::WdfIoQueueDispatchSequential, 0),
            (_WDF_IO_QUEUE_DISPATCH_TYPE::WdfIoQueueDispatchManual, 0),
        ] {
            let other = WDF_IO_QUEUE_CONFIG_INIT(dispatch_type);
            let default = WDF_IO_QUEUE_CONFIG_INIT_DEFAULT_QUEUE(dispatch_type);
            assert_eq!((other.DefaultQueue, default.DefaultQueue), (0, 1));
            for config in [other, default] {
                assert_eq!(config.DispatchType, dispatch_type);
                assert_eq!(config.PowerManaged, _WDF_TRI_STATE::WdfUseDefault);
                // SAFETY: Every bit pattern is a valid ULONG, and the whole
                // union is initialized.
                let actual = unsafe { config.Settings.Parallel.NumberOfPresentedRequests };
                assert_eq!(actual, limit);
            }
        }
    }

    #[test]
    fn arguments_are_stored() {
        assert_eq!(WDF_REQUEST_SEND_OPTIONS_INIT(8).Flags, 8);
        assert!(
            WDF_DRIVER_CONFIG_INIT(Some(device_add))
                .EvtDriverDeviceAdd
                .is_some()
        );
        assert!(WDF_TIMER_CONFIG_INIT(Some(timer)).EvtTimerFunc.is_some());
    }

    #[test]
    fn other_fields_keep_their_defaults() {
        let driver = WDF_DRIVER_CONFIG_INIT(None);
        assert!(driver.EvtDriverDeviceAdd.is_none() && driver.EvtDriverUnload.is_none());
        assert_eq!((driver.DriverInitFlags, driver.DriverPoolTag), (0, 0));

        let attributes = WDF_OBJECT_ATTRIBUTES_INIT();
        assert!(attributes.EvtCleanupCallback.is_none() && attributes.EvtDestroyCallback.is_none());
        assert!(attributes.ParentObject.is_null() && attributes.ContextTypeInfo.is_null());
        assert_eq!(attributes.ContextSizeOverride, 0);

        let queue = WDF_IO_QUEUE_CONFIG_INIT_DEFAULT_QUEUE(
            _WDF_IO_QUEUE_DISPATCH_TYPE::WdfIoQueueDispatchParallel,
        );
        assert_eq!(queue.AllowZeroLengthRequests, 0);
        assert!(queue.EvtIoDefault.is_none() && queue.EvtIoDeviceControl.is_none());

        assert_eq!(WDF_REQUEST_SEND_OPTIONS_INIT(0).Timeout, 0);

        let timer = WDF_TIMER_CONFIG_INIT(None);
        assert_eq!(timer.AutomaticSerialization, 1);
        assert_eq!((timer.Period, timer.TolerableDelay), (0, 0));
        assert_eq!(timer.UseHighResolutionTimer, 0);
    }
}
