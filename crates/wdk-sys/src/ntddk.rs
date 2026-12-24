// Copyright (c) Microsoft Corporation
// License: MIT OR Apache-2.0

//! Direct FFI bindings to NTDDK APIs from the Windows Driver Kit (WDK)
//!
//! This module contains all bindings to functions, constants, methods,
//! constructors and destructors in `ntddk.h`. Types are not included in this
//! module, but are available in the top-level `wdk_sys` module.

pub use bindings::*;

#[allow(missing_docs)]
#[allow(clippy::derive_partial_eq_without_eq)]
mod bindings {
    #[allow(
        clippy::wildcard_imports,
        reason = "the underlying c code relies on all type definitions being in scope, which \
                  results in the bindgen generated code relying on the generated types being in \
                  scope as well"
    )]
    use crate::types::*;

    include!(concat!(env!("OUT_DIR"), "/ntddk.rs"));
}

// `ExAllocateFromLookasideListEx` and `ExFreeToLookasideListEx` are supplied by
// hand rather than by bindgen, because binding them as plain externs raises
// every consumer's minimum OS to Windows 11 22H2. `build.rs` blocklists them
// from the generated `ntddk.rs`; the module documentation has the mechanism.
mod lookaside_downlevel;
pub use lookaside_downlevel::{ExAllocateFromLookasideListEx, ExFreeToLookasideListEx};

// `ExAllocatePool2` is supplied by hand rather than by bindgen, because
// binding it as a plain extern raises every consumer's minimum OS to Windows
// 10 2004 (build 19041). Resolving through `MmGetSystemRoutineAddress` keeps
// this crate's consumers loadable on older builds. `build.rs` blocklists the
// generated extern; `allocate_pool_downlevel.rs` documents the mechanism and
// the fallback.
mod allocate_pool_downlevel;
pub use allocate_pool_downlevel::ExAllocatePool2;

// MDL flag constants for interpreting MDL.MdlFlags
// These are #define macros in wdm.h that bindgen cannot capture. `MdlFlags` is
// the generated `_MDL`'s `CSHORT` field, so the constants share its signedness.
/// The MDL has been mapped into system virtual address space.
pub const MDL_MAPPED_TO_SYSTEM_VA: i16 = 0x0001;
/// The buffer described by the MDL is in nonpaged pool.
pub const MDL_SOURCE_IS_NONPAGED_POOL: i16 = 0x0004;

// Registry value type constants for ZwSetValueKey
// These are #define macros in winnt.h that bindgen cannot capture
/// No value type.
pub const REG_NONE: u32 = 0;
/// Unicode string.
pub const REG_SZ: u32 = 1;
/// Unicode string with environment variables.
pub const REG_EXPAND_SZ: u32 = 2;
/// Binary data.
pub const REG_BINARY: u32 = 3;
/// 32-bit number.
pub const REG_DWORD: u32 = 4;
/// 32-bit number in big-endian format.
pub const REG_DWORD_BIG_ENDIAN: u32 = 5;
/// Symbolic link.
pub const REG_LINK: u32 = 6;
/// Multiple Unicode strings.
pub const REG_MULTI_SZ: u32 = 7;
/// Resource list.
pub const REG_RESOURCE_LIST: u32 = 8;
/// Full resource descriptor.
pub const REG_FULL_RESOURCE_DESCRIPTOR: u32 = 9;
/// Resource requirements list.
pub const REG_RESOURCE_REQUIREMENTS_LIST: u32 = 10;
/// 64-bit number.
pub const REG_QWORD: u32 = 11;

unsafe extern "C" {
    /// Returns a pointer to the IMAGE_NT_HEADERS structure for a mapped image.
    ///
    /// # Parameters
    /// * `Base` - Base address of the mapped PE image
    ///
    /// # Returns
    /// Pointer to IMAGE_NT_HEADERS64 if the image is valid, null otherwise
    ///
    /// # Safety
    /// - Base must point to a valid mapped PE image
    /// - The image must remain mapped for the duration of header access
    pub fn RtlImageNtHeader(Base: crate::types::PVOID) -> crate::types::PIMAGE_NT_HEADERS64;

    // =========================================================================
    // Section mapping (for DLL injection via SEC_IMAGE pattern)
    // =========================================================================

    /// Maps a view of a section into the virtual address space of a process.
    ///
    /// Unlike `ZwMapViewOfSection` which takes handles, this takes the section
    /// and process as object pointers -- the correct API when the caller
    /// already has object references (e.g. from `ObReferenceObjectByHandle`
    /// and `PsLookupProcessByProcessId`).
    ///
    /// # Parameters
    /// * `SectionObject` - Pointer to the section object (from
    ///   `ObReferenceObjectByHandle`)
    /// * `Process` - Pointer to the target process (from
    ///   `PsLookupProcessByProcessId` / `IoGetCurrentProcess`)
    /// * `BaseAddress` - Receives the base address of the mapped view (or
    ///   specifies a preferred address)
    /// * `ZeroBits` - Number of high-order bits that must be zero in the base
    ///   address
    /// * `CommitSize` - Size of the initially committed region (0 for
    ///   SEC_IMAGE)
    /// * `SectionOffset` - Offset within the section to start the mapping
    /// * `ViewSize` - Size of the view to map (0 = map entire section)
    /// * `InheritDisposition` - ViewShare (1) or ViewUnmap (2)
    /// * `AllocationType` - MEM_RESERVE, MEM_TOP_DOWN, etc. (0 for default)
    /// * `Win32Protect` - Page protection (PAGE_EXECUTE, PAGE_READONLY, etc.)
    ///
    /// # Returns
    /// STATUS_SUCCESS or appropriate error code
    ///
    /// # Safety
    /// - SectionObject must be a valid referenced section object
    /// - Process must be a valid referenced process object
    /// - Must be called at IRQL PASSIVE_LEVEL
    /// - If attached to a different process, use IoGetCurrentProcess() not
    ///   NtCurrentProcess()
    pub fn MmMapViewOfSection(
        SectionObject: crate::types::PVOID,
        Process: crate::types::PEPROCESS,
        BaseAddress: *mut crate::types::PVOID,
        ZeroBits: crate::types::ULONG_PTR,
        CommitSize: crate::types::SIZE_T,
        SectionOffset: *mut crate::types::LARGE_INTEGER,
        ViewSize: *mut crate::types::SIZE_T,
        InheritDisposition: crate::SECTION_INHERIT,
        AllocationType: crate::types::ULONG,
        Win32Protect: crate::types::ULONG,
    ) -> crate::types::NTSTATUS;

    /// Unmaps a view of a section from the virtual address space of a process.
    ///
    /// # Parameters
    /// * `Process` - Pointer to the process from which to unmap
    /// * `BaseAddress` - Base address of the view to unmap
    ///
    /// # Returns
    /// STATUS_SUCCESS or appropriate error code
    ///
    /// # Safety
    /// - Process must be a valid referenced process object
    /// - BaseAddress must be a previously mapped view
    /// - Must be called at IRQL PASSIVE_LEVEL
    pub fn MmUnmapViewOfSection(
        Process: crate::types::PEPROCESS,
        BaseAddress: crate::types::PVOID,
    ) -> crate::types::NTSTATUS;

    // =========================================================================
    // Process / thread current-context helpers
    //
    // These are declared in wdm.h as inline functions that unwrap to
    // undocumented per-CPU state (`__readgsqword`), so bindgen never generates
    // them. They are trivially exported as `ntoskrnl.lib` symbols, which is
    // why the kernel headers can offer them inline in the first place.
    // =========================================================================

    /// Returns the `PEPROCESS` of the currently executing thread's process.
    /// Declared as an inline in wdm.h; the underlying ntoskrnl export links.
    ///
    /// # Safety
    /// Callable at any IRQL. The returned pointer is only valid for the
    /// lifetime of the current thread's containing process — do not
    /// dereference across a schedule point without a reference.
    pub fn PsGetCurrentProcess() -> crate::types::PEPROCESS;

    /// Returns the `PETHREAD` of the currently executing thread.
    /// Declared as an inline in wdm.h; the underlying ntoskrnl export links.
    ///
    /// # Safety
    /// Callable at any IRQL. The returned pointer is valid for the lifetime
    /// of the current thread and never becomes stale for the caller.
    pub fn PsGetCurrentThread() -> crate::types::PETHREAD;

    /// Returns the WOW64 information block for `Process`, or `NULL` if
    /// `Process` is a native (x64) process.
    ///
    /// Declared in wdm.h but not reached by bindgen for kernel-mode targets.
    ///
    /// # Safety
    /// `Process` must be a valid referenced `PEPROCESS`.
    pub fn PsGetProcessWow64Process(Process: crate::types::PEPROCESS) -> crate::types::PVOID;

    /// Queries information about a section object.
    ///
    /// Declared in ntifs.h but not reached by bindgen for kernel-mode targets.
    ///
    /// # Safety
    /// `SectionHandle` must be a valid section handle. `SectionInformation`
    /// must point to a buffer of at least `SectionInformationLength` bytes
    /// with the layout matching `SectionInformationClass`.
    pub fn ZwQuerySection(
        SectionHandle: crate::types::HANDLE,
        SectionInformationClass: crate::types::ULONG,
        SectionInformation: crate::types::PVOID,
        SectionInformationLength: crate::types::SIZE_T,
        ReturnLength: crate::types::PSIZE_T,
    ) -> crate::types::NTSTATUS;
}

/// Real-time thread priority level for `KeSetPriorityThread`. Documented
/// macro in wdm.h (`LOW_REALTIME_PRIORITY = 16`).
pub const LOW_REALTIME_PRIORITY: crate::types::LONG = 16;

/// `SECTION_INFORMATION_CLASS::SectionImageInformation` value for
/// `ZwQuerySection`. Documented in ntifs.h.
pub const SECTION_IMAGE_INFORMATION_CLASS: crate::types::ULONG = 1;
