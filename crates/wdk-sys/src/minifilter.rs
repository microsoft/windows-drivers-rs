// Copyright (c) Microsoft Corporation
// License: MIT OR Apache-2.0

//! Direct FFI bindings to File System Minifilter APIs from the Windows Driver
//! Kit (WDK)
//!
//! This module contains all bindings to functions, constants, methods,
//! constructors and destructors for Filter Manager headers. Types are not
//! included in this module, but are available in the top-level `wdk_sys`
//! module.

pub use bindings::*;

use crate::{
    constants::{FLT_PORT_CONNECT, STANDARD_RIGHTS_ALL},
    types::{ACCESS_MASK, UCHAR},
};

// Macros with C casts in their expansion are not supported by bindgen, so they
// must be manually ported: https://github.com/rust-lang/rust-bindgen/issues/316
/// Sentinel value that terminates the `FLT_OPERATION_REGISTRATION` array
/// pointed to by `FLT_REGISTRATION::OperationRegistration`
pub const IRP_MJ_OPERATION_END: UCHAR = 0x80;

/// Filter-manager pseudo-operation for section synchronization, used as the
/// `MajorFunction` of an `FLT_OPERATION_REGISTRATION` entry to intercept a file
/// being prepared for mapping as a section.
///
/// `fltKernel.h` spells this `((UCHAR)-1)`, which is `0xFF`. It is a
/// filter-manager invention rather than a real IRP major function, which is why
/// it sits outside the `IRP_MJ_*` range that `wdm.h` defines and why bindgen's
/// C-cast limitation applies to it in the same way it does to
/// [`IRP_MJ_OPERATION_END`].
pub const IRP_MJ_ACQUIRE_FOR_SECTION_SYNCHRONIZATION: UCHAR = 0xFF;

// The two constants above are the same value `fltKernel.h` gives them, restated
// here so a future edit cannot silently change a registration sentinel.
// `IRP_MJ_OPERATION_END` in particular terminates an array the filter manager
// walks, so a wrong value is an out-of-bounds read inside FltMgr rather than a
// visible failure.
const _: () = assert!(
    IRP_MJ_OPERATION_END == 0x80 && IRP_MJ_ACQUIRE_FOR_SECTION_SYNCHRONIZATION == u8::MAX,
    "IRP_MJ_* sentinels must match fltKernel.h: IRP_MJ_OPERATION_END is ((UCHAR)0x80) and \
     IRP_MJ_ACQUIRE_FOR_SECTION_SYNCHRONIZATION is ((UCHAR)-1)"
);

// Object-like macros whose expansion references other identifiers are not
// emitted by bindgen either, so the access mask a minifilter passes to
// `FltBuildDefaultSecurityDescriptor` must be composed by hand. It is derived
// from the generated constants rather than written out as a literal so that it
// cannot drift from `fltKernel.h`.
/// Access mask granting full access to a filter communication port, for use as
/// the `DesiredAccess` of
/// [`FltBuildDefaultSecurityDescriptor`](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/fltkernel/nf-fltkernel-fltbuilddefaultsecuritydescriptor).
pub const FLT_PORT_ALL_ACCESS: ACCESS_MASK = FLT_PORT_CONNECT | STANDARD_RIGHTS_ALL;

#[allow(
    missing_docs,
    reason = "most items in the WDK headers have no inline documentation, so bindgen is unable to \
              generate documentation for their bindings"
)]
mod bindings {
    #[allow(
        clippy::wildcard_imports,
        reason = "the underlying c code relies on all type definitions being in scope, which \
                  results in the bindgen generated code relying on the generated types being in \
                  scope as well"
    )]
    use crate::types::*;

    include!(concat!(env!("OUT_DIR"), "/minifilter.rs"));
}
