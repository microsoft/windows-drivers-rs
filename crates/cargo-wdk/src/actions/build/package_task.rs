// Copyright (c) Microsoft Corporation
// License: MIT OR Apache-2.0
//! Module that handles low-level driver packaging operations.
//! This module defines the `PackageTask` struct and its associated methods
//! for packaging driver projects.  It handles file system
//! operations and interacting with WDK tools to generate the driver package. It
//! includes functions that invoke various WDK Tools involved in signing,
//! validating, verifying and generating artefacts for the driver package.

use std::{
    ffi::{CStr, CString},
    marker::PhantomData,
    ops::RangeInclusive,
    path::{Path, PathBuf},
    result::Result,
};

use mockall_double::double;
use tracing::{debug, info, warn};
use wdk_build::{CpuArchitecture, DriverConfig};
use windows::{
    Win32::{
        Foundation::{CloseHandle, GetLastError, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0},
        System::Threading::{CreateMutexA, INFINITE, ReleaseMutex, WaitForSingleObject},
    },
    core::{Error as WinError, PCSTR},
};

#[double]
use crate::providers::{exec::CommandExec, fs::Fs, wdk_build::WdkBuild};
use crate::{actions::build::error::PackageTaskError, providers::error::FileError};

// InfVerif in WDK builds in this range is buggy and does not contain the
// /samples flag.
const MISSING_SAMPLE_FLAG_WDK_BUILD_NUMBER_RANGE: RangeInclusive<u32> = 25798..=26100;
const WDR_TEST_CERT_STORE: &str = "WDRTestCertStore";
const WDR_LOCAL_TEST_CERT: &str = "WDRLocalTestCert";
const STAMPINF_VERSION_ENV_VAR: &str = "STAMPINF_VERSION";
const DEFAULT_TIMESTAMP_URL: &str = "http://timestamp.digicert.com";

/// Signing mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignMode {
    /// Skip signing entirely.
    Off,
    /// Test-sign the driver artifacts.
    Test {
        /// When `true`, run `signtool verify` on the signed driver binary and
        /// catalog file after signing.
        verify_signature: bool,
        /// Additional `signtool sign` arguments.
        ///
        /// When `None`, run `signtool sign` with the auto-generated WDR test
        /// certificate and default switches. When `Some`, auto generation
        /// is skipped and the caller owns the full signtool command line
        /// (certificate selection, digest, etc.).
        signtool_args: Option<Vec<String>>,
    },
}

/// Platform at which the device driver is targeted. See <https://learn.microsoft.com/en-us/windows-hardware/drivers/develop/target-platforms>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetPlatform {
    Universal,
    Desktop,
    Windows,
}

impl TargetPlatform {
    /// Returns the `InfVerif` mode flag for this target platform.
    const fn as_infverif_flag(self) -> &'static str {
        match self {
            Self::Universal => "/u",
            Self::Desktop => "/h",
            Self::Windows => "/w",
        }
    }
}

#[derive(Debug)]
pub struct PackageTaskParams<'a> {
    pub package_name: &'a str,
    pub working_dir: &'a Path,
    pub target_dir: &'a Path,
    pub target_arch: &'a CpuArchitecture,
    pub sign_mode: SignMode,
    pub inf2cat_args: Option<Vec<String>>,
    pub stampinf_args: Option<Vec<String>>,
    pub infverif_args: Option<Vec<String>>,
    pub sample_class: bool,
    pub driver_model: DriverConfig,
    pub target_platform: TargetPlatform,
}

/// Supports low level driver packaging operations
pub struct PackageTask<'a> {
    package_name: String,
    sign_mode: SignMode,
    inf2cat_args: Option<Vec<String>>,
    stampinf_args: Option<Vec<String>>,
    infverif_args: Option<Vec<String>>,
    sample_class: bool,

    // src paths
    src_inx_file_path: PathBuf,
    src_driver_binary_file_path: PathBuf,
    src_renamed_driver_binary_file_path: PathBuf,
    src_pdb_file_path: PathBuf,

    // destination paths
    dest_root_package_folder: PathBuf,
    dest_inf_file_path: PathBuf,
    dest_driver_binary_path: PathBuf,
    dest_pdb_file_path: PathBuf,
    dest_cert_file_path: PathBuf,
    dest_cat_file_path: PathBuf,

    arch: &'a CpuArchitecture,
    os_mapping: &'a str,
    driver_model: DriverConfig,
    target_platform: TargetPlatform,

    // Injected deps
    wdk_build: &'a WdkBuild,
    command_exec: &'a CommandExec,
    fs: &'a Fs,
}

impl<'a> PackageTask<'a> {
    /// Creates a new instance of `PackageTask`.
    ///
    /// # Arguments
    /// * `params` - Struct containing the parameters for the package task.
    /// * `wdk_build` - The provider for WDK build related methods.
    /// * `command_exec` - The provider for command execution.
    /// * `fs` - The provider for file system operations.
    ///
    /// # Returns
    /// * `Result<Self, PackageTaskError>` - A result containing the new
    ///   instance or an error.
    ///
    /// # Errors
    /// * `PackageTaskError::Io` - If there is an IO error while creating the
    ///   final package directory.
    ///
    /// # Panics
    /// * If `params.working_dir` is not absolute
    /// * If `params.target_dir` is not absolute
    pub fn new(
        params: PackageTaskParams<'a>,
        wdk_build: &'a WdkBuild,
        command_exec: &'a CommandExec,
        fs: &'a Fs,
    ) -> Self {
        debug!("Package task params: {params:?}");
        assert!(
            params.working_dir.is_absolute(),
            "Working directory path must be absolute. Input path: {}",
            params.working_dir.display()
        );
        assert!(
            params.target_dir.is_absolute(),
            "Target directory path must be absolute. Input path: {}",
            params.target_dir.display()
        );
        let package_name = params.package_name.replace('-', "_");
        // src paths
        let src_driver_binary_extension = "dll";
        let src_inx_file_path = params.working_dir.join(format!("{package_name}.inx"));

        // all paths inside target directory
        let src_driver_binary_file_path = params
            .target_dir
            .join(format!("{package_name}.{src_driver_binary_extension}"));
        let src_pdb_file_path = params.target_dir.join(format!("{package_name}.pdb"));

        // destination paths
        let dest_driver_binary_extension = match params.driver_model {
            DriverConfig::Kmdf(_) | DriverConfig::Wdm => "sys",
            DriverConfig::Umdf(_) => "dll",
        };

        let src_renamed_driver_binary_file_path = params
            .target_dir
            .join(format!("{package_name}.{dest_driver_binary_extension}"));
        let dest_root_package_folder: PathBuf =
            params.target_dir.join(format!("{package_name}_package"));
        let dest_inf_file_path = dest_root_package_folder.join(format!("{package_name}.inf"));
        let dest_driver_binary_path =
            dest_root_package_folder.join(format!("{package_name}.{dest_driver_binary_extension}"));
        let dest_pdb_file_path = dest_root_package_folder.join(format!("{package_name}.pdb"));
        let dest_cert_file_path =
            dest_root_package_folder.join(format!("{WDR_LOCAL_TEST_CERT}.cer"));
        let dest_cat_file_path = dest_root_package_folder.join(format!("{package_name}.cat"));

        let os_mapping = match params.target_arch {
            CpuArchitecture::Amd64 => "10_x64",
            CpuArchitecture::Arm64 => "Server10_arm64",
        };

        Self {
            package_name,
            sign_mode: params.sign_mode,
            inf2cat_args: params.inf2cat_args,
            stampinf_args: params.stampinf_args,
            infverif_args: params.infverif_args,
            sample_class: params.sample_class,
            src_inx_file_path,
            src_driver_binary_file_path,
            src_renamed_driver_binary_file_path,
            src_pdb_file_path,
            dest_root_package_folder,
            dest_inf_file_path,
            dest_driver_binary_path,
            dest_pdb_file_path,
            dest_cert_file_path,
            dest_cat_file_path,
            arch: params.target_arch,
            os_mapping,
            driver_model: params.driver_model,
            target_platform: params.target_platform,
            wdk_build,
            command_exec,
            fs,
        }
    }

    /// Entry point method to run the low level driver packaging operations.
    /// # Returns
    /// * `Result<(), PackageTaskError>` - A result indicating success or
    ///   failure.
    /// # Errors
    /// * `PackageTaskError::CopyFile` - If there is an error copying artifacts
    ///   to final package directory.
    /// * `PackageTaskError::CertGenerationInStoreCommand` - If there is an
    ///   error generating a certificate in the store.
    /// * `PackageTaskError::CreateCertFileFromStoreCommand` - If there is an
    ///   error creating a certificate file from the store.
    /// * `PackageTaskError::SigntoolSignCommand` - If there is an error signing
    ///   the driver binary or catalog file.
    /// * `PackageTaskError::DriverBinarySignVerificationCommand` - If there is
    ///   an error verifying the driver binary signature.
    /// * `PackageTaskError::Inf2CatCommand` - If there is an error running the
    ///   inf2cat command to generate the cat file.
    /// * `PackageTaskError::InfVerificationCommand` - If there is an error
    ///   verifying the inf file.
    /// * `PackageTaskError::MissingInxSrcFile` - If the .inx source file is
    ///   missing.
    /// * `PackageTaskError::StampinfCommand` - If there is an error running the
    ///   stampinf command to generate the inf file from the .inx template file.
    /// * `PackageTaskError::VerifyCertExistsInStoreCommand` - If there is an
    ///   error verifying if the certificate exists in the store.
    /// * `PackageTaskError::VerifyCertExistsInStoreInvalidCommandOutput`
    ///   - If the command output is invalid when verifying if the certificate
    ///     exists in the store.
    /// * `PackageTaskError::WdkBuildConfig` - If there is an error detecting
    ///   the WDK build number.
    /// * `PackageTaskError::Io` - Wraps all possible IO errors.
    pub fn run(&self) -> Result<(), PackageTaskError> {
        self.check_inx_exists()?;
        if self.fs.exists(&self.dest_root_package_folder) {
            debug!("Removing existing package folder");
            self.fs.remove_dir_all(&self.dest_root_package_folder)?;
        }
        debug!("Creating package folder");
        self.fs.create_dir(&self.dest_root_package_folder)?;
        info!(
            "Copying files to package folder: {}",
            self.dest_root_package_folder.to_string_lossy()
        );
        self.rename_driver_binary_extension()?;
        self.copy(
            &self.src_renamed_driver_binary_file_path,
            &self.dest_driver_binary_path,
        )?;
        self.copy(&self.src_pdb_file_path, &self.dest_pdb_file_path)?;
        self.copy(&self.src_inx_file_path, &self.dest_inf_file_path)?;
        self.run_stampinf()?;
        self.run_inf2cat()?;
        self.run_infverif()?;
        self.sign_and_verify()?;
        Ok(())
    }

    fn sign_and_verify(&self) -> Result<(), PackageTaskError> {
        let SignMode::Test {
            verify_signature,
            signtool_args,
        } = &self.sign_mode
        else {
            info!("Sign mode is 'off'; skipping signing");
            return Ok(());
        };
        if let Some(args) = signtool_args {
            self.run_signtool_sign(&self.dest_driver_binary_path, args)?;
            self.run_signtool_sign(&self.dest_cat_file_path, args)?;
        } else {
            self.sign_with_default_test_cert()?;
        }
        if *verify_signature {
            info!("Verifying signatures for driver binary and cat file using signtool");
            self.run_signtool_verify(&self.dest_driver_binary_path)?;
            self.run_signtool_verify(&self.dest_cat_file_path)?;
        }
        Ok(())
    }

    fn check_inx_exists(&self) -> Result<(), PackageTaskError> {
        debug!(
            "Checking for .inx file, path: {}",
            self.src_inx_file_path.to_string_lossy()
        );
        if !self.fs.exists(&self.src_inx_file_path) {
            return Err(PackageTaskError::MissingInxSrcFile(
                self.src_inx_file_path.clone(),
            ));
        }
        Ok(())
    }

    fn rename_driver_binary_extension(&self) -> Result<(), FileError> {
        debug!("Renaming driver binary extension from .dll to .sys");
        self.fs.rename(
            &self.src_driver_binary_file_path,
            &self.src_renamed_driver_binary_file_path,
        )
    }

    fn copy(&self, src_file_path: &'a Path, dest_file_path: &'a Path) -> Result<u64, FileError> {
        debug!(
            "Copying src file {} to dest folder {}",
            src_file_path.to_string_lossy(),
            dest_file_path.to_string_lossy()
        );
        self.fs.copy(src_file_path, dest_file_path)
    }

    fn run_stampinf(&self) -> Result<(), PackageTaskError> {
        info!("Running stampinf");
        let wdf_version_flags = match self.driver_model {
            DriverConfig::Kmdf(kmdf_config) => {
                vec![
                    "-k".to_string(),
                    format!(
                        "{}.{}",
                        kmdf_config.kmdf_version_major, kmdf_config.target_kmdf_version_minor
                    ),
                ]
            }
            DriverConfig::Umdf(umdf_config) => vec![
                "-u".to_string(),
                format!(
                    "{}.{}.0",
                    umdf_config.umdf_version_major, umdf_config.target_umdf_version_minor
                ),
            ],
            DriverConfig::Wdm => vec![],
        };
        // TODO: Does it generate cat file relative to inf file path or we need
        // to provide the absolute path?
        let cat_file_path = format!("{}.cat", self.package_name);
        let dest_inf_file_path = self.dest_inf_file_path.to_string_lossy();
        let arch = self.arch.to_string();
        let mut args: Vec<&str> = vec!["-f", &dest_inf_file_path];

        if !self.stampinf_args_contains("d") {
            args.extend(["-d", "*"]);
        }
        args.extend(["-a", &arch, "-c", &cat_file_path]);
        if self.stampinf_args_contains("v") {
            debug!("Using -v from --stampinf-args to set DriverVer");
        } else {
            match std::env::var(STAMPINF_VERSION_ENV_VAR) {
                Ok(version) if !version.trim().is_empty() => {
                    // When STAMPINF_VERSION is set to a non-empty,
                    // non-whitespace value, we intentionally omit -v so
                    // stampinf reads it and populates DriverVer.
                    // (Whitespace-only values are ignored.)
                    debug!(
                        DriverVer = version,
                        "Using {STAMPINF_VERSION_ENV_VAR} env var to set DriverVer"
                    );
                }
                _ => {
                    args.extend(["-v", "*"]);
                }
            }
        }

        args.extend(wdf_version_flags.iter().map(String::as_str));
        if let Some(stampinf_args) = &self.stampinf_args {
            args.extend(stampinf_args.iter().map(String::as_str));
        }
        if let Err(e) = self.command_exec.run("stampinf", &args, None, None) {
            return Err(PackageTaskError::StampinfCommand(e));
        }
        Ok(())
    }

    fn stampinf_args_contains(&self, arg_name: &str) -> bool {
        self.stampinf_args.iter().flatten().any(|arg| {
            arg.strip_prefix(['-', '/'])
                .is_some_and(|arg| arg.eq_ignore_ascii_case(arg_name))
        })
    }

    fn run_inf2cat(&self) -> Result<(), PackageTaskError> {
        info!("Running inf2cat");
        let driver_arg = format!(
            "/driver:{}",
            self.dest_root_package_folder
                .to_string_lossy()
                .trim_start_matches("\\\\?\\")
        );

        let mut args: Vec<String> = vec![driver_arg];
        if let Some(inf2cat_args) = &self.inf2cat_args {
            args.extend(inf2cat_args.iter().cloned());
        } else {
            args.extend([
                format!("/os:{}", self.os_mapping),
                "/uselocaltime".to_string(),
            ]);
        }

        let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
        if let Err(e) = self.command_exec.run("inf2cat", &arg_refs, None, None) {
            return Err(PackageTaskError::Inf2CatCommand(e));
        }

        Ok(())
    }

    fn sign_with_default_test_cert(&self) -> Result<(), PackageTaskError> {
        if !self.is_self_signed_certificate_in_store()? {
            // This mutex prevents multiple instances of this app from racing to
            // create a cert in the store. It is not a correctness problem. We
            // just don't want to litter the store with certs especially during
            // tests when there are lots of parallel runs
            let mutex_name = CString::new("WDRCertStoreMutex_bd345cf9330") // Unique enough
                .expect("string is a valid C string");
            let _mutex = NamedMutex::acquire(&mutex_name)
                .map_err(|e| PackageTaskError::CertMutexError(e.code().0))?;
            debug!("Acquired cert store mutex");

            // Check again for an existing cert. Another instance might have
            // created it while we waited for the mutex
            if !self.is_self_signed_certificate_in_store()? {
                self.create_self_signed_cert_in_store()?;
            }
        }

        // Default WDR test-cert switches.
        let sign_args = [
            "/v",
            "/s",
            WDR_TEST_CERT_STORE,
            "/n",
            WDR_LOCAL_TEST_CERT,
            "/t",
            DEFAULT_TIMESTAMP_URL,
            "/fd",
            "SHA256",
        ]
        .map(ToString::to_string);

        self.run_signtool_sign(&self.dest_driver_binary_path, &sign_args)?;
        self.run_signtool_sign(&self.dest_cat_file_path, &sign_args)?;
        self.export_cert_to_final_package()
    }

    fn is_self_signed_certificate_in_store(&self) -> Result<bool, PackageTaskError> {
        debug!("Checking for {WDR_LOCAL_TEST_CERT} in {WDR_TEST_CERT_STORE}");
        let args = ["-s", WDR_TEST_CERT_STORE];

        match self.command_exec.run("certmgr.exe", &args, None, None) {
            Ok(output) if output.status.success() => String::from_utf8(output.stdout).map_or_else(
                |e| Err(PackageTaskError::VerifyCertExistsInStoreInvalidCommandOutput(e)),
                |stdout| Ok(stdout.contains(WDR_LOCAL_TEST_CERT)),
            ),
            Ok(_) => Ok(false),
            Err(e) => Err(PackageTaskError::VerifyCertExistsInStoreCommand(e)),
        }
    }

    fn create_self_signed_cert_in_store(&self) -> Result<(), PackageTaskError> {
        info!(
            "Creating self signed certificate {WDR_LOCAL_TEST_CERT} in {WDR_TEST_CERT_STORE} \
             store using makecert"
        );
        let args = [
            "-r",
            "-pe",
            "-a",
            "SHA256",
            "-eku",
            "1.3.6.1.5.5.7.3.3",
            "-ss",
            WDR_TEST_CERT_STORE, // FIXME: this should be a parameter
            "-n",
            &format!("CN={WDR_LOCAL_TEST_CERT}"), // FIXME: this should be a parameter
        ];
        if let Err(e) = self.command_exec.run("makecert", &args, None, None) {
            return Err(PackageTaskError::CertGenerationInStoreCommand(e));
        }
        Ok(())
    }

    fn export_cert_to_final_package(&self) -> Result<(), PackageTaskError> {
        info!("Exporting {WDR_LOCAL_TEST_CERT} from {WDR_TEST_CERT_STORE} using certmgr");
        let cert_path = self.dest_cert_file_path.to_string_lossy();
        let args = [
            "-put",
            "-s",
            WDR_TEST_CERT_STORE,
            "-c",
            "-n",
            WDR_LOCAL_TEST_CERT,
            &cert_path,
        ];
        if let Err(e) = self.command_exec.run("certmgr.exe", &args, None, None) {
            return Err(PackageTaskError::CreateCertFileFromStoreCommand(e));
        }
        Ok(())
    }

    /// Signs the file with `signtool` by executing the following command:
    /// `sign <signtool_args...> <file_path>`
    ///
    /// # Arguments
    ///
    /// * `file_path` - The path to the file to be signed.
    /// * `signtool_args` - The full `signtool sign` argument list to use.
    ///
    /// # Errors
    /// * `PackageTaskError::SigntoolSignCommand` - If there is an error signing
    ///   the file with `signtool`.
    fn run_signtool_sign(
        &self,
        file_path: &Path,
        signtool_args: &[String],
    ) -> Result<(), PackageTaskError> {
        info!(
            "Signing {} using signtool",
            file_path
                .file_name()
                .expect("Unable to read file name from the path")
                .to_string_lossy()
        );
        let file_path_buf = file_path.to_path_buf();
        let file_path = file_path.to_string_lossy().into_owned();

        let mut args: Vec<String> = vec!["sign".to_string()];
        args.extend(signtool_args.iter().cloned());
        // File operand (must be last).
        args.push(file_path);

        let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();

        // Determine the indices of password values so they can be redacted by
        // `run_with_redaction` in the logs.
        // `value_index < file_operand_index` ensures a value token actually
        // follows `-p` or `/p` and that it is never the trailing file operand.
        let file_operand_index = arg_refs.len() - 1;
        let redaction_indices: Vec<usize> = arg_refs
            .iter()
            .enumerate()
            .filter_map(|(i, arg)| {
                let value_index = i + 1;
                (arg.strip_prefix(['-', '/'])
                    .is_some_and(|arg| arg.eq_ignore_ascii_case("p"))
                    && value_index < file_operand_index)
                    .then_some(value_index)
            })
            .collect();
        if let Err(e) = self.command_exec.run_with_redaction(
            "signtool",
            &arg_refs,
            &redaction_indices,
            None,
            None,
        ) {
            return Err(PackageTaskError::SigntoolSignCommand {
                file: file_path_buf,
                source: e,
            });
        }
        Ok(())
    }

    fn run_signtool_verify(&self, file_path: &Path) -> Result<(), PackageTaskError> {
        info!(
            "Verifying {} using signtool",
            file_path
                .file_name()
                .expect("Unable to read file name from the path")
                .to_string_lossy()
        );
        let driver_binary_file_path = file_path.to_string_lossy();
        let args = ["verify", "/v", "/pa", &driver_binary_file_path];
        // TODO: Differentiate between command exec failure and signature
        // verification failure
        if let Err(e) = self.command_exec.run("signtool", &args, None, None) {
            return Err(PackageTaskError::DriverBinarySignVerificationCommand(e));
        }
        Ok(())
    }

    fn run_infverif(&self) -> Result<(), PackageTaskError> {
        let additional_args = if self.sample_class {
            let wdk_build_number = self.wdk_build.detect_wdk_build_number()?;
            match wdk_build_number {
                n if MISSING_SAMPLE_FLAG_WDK_BUILD_NUMBER_RANGE.contains(&n) => {
                    debug!(
                        "InfVerif in WDK Build {wdk_build_number} is buggy and does not contain \
                         the /samples flag."
                    );
                    warn!("InfVerif skipped for samples class. WDK Build: {wdk_build_number}");
                    return Ok(());
                }
                // Use the `/samples` flag after the range and the `/msft` flag
                // before the range
                n if n > *MISSING_SAMPLE_FLAG_WDK_BUILD_NUMBER_RANGE.end() => "/samples",
                _ => "/msft",
            }
        } else {
            ""
        };

        info!("Running infverif");

        let mode_flag = self.target_platform.as_infverif_flag();

        let mut args = vec!["/v", mode_flag];
        let inf_path = self.dest_inf_file_path.to_string_lossy();

        if self.sample_class {
            args.push(additional_args);
        }
        if let Some(infverif_args) = &self.infverif_args {
            args.extend(infverif_args.iter().map(String::as_str));
        }
        args.push(&inf_path);

        if let Err(e) = self.command_exec.run("infverif", &args, None, None) {
            return Err(PackageTaskError::InfVerificationCommand(e));
        }

        Ok(())
    }
}

/// An RAII wrapper over a Win API named mutex
struct NamedMutex {
    handle: HANDLE,
    // `ReleaseMutex` requires that it is called
    // only by threads that own the mutex handle.
    // Being `!Send` ensures that's always the case.
    _not_send: PhantomData<*const ()>,
}

impl NamedMutex {
    /// Acquires named mutex
    pub fn acquire(name: &CStr) -> Result<Self, WinError> {
        fn get_last_error() -> WinError {
            // SAFETY: We have to just assume this function is safe to call
            // because the windows crate has no documentation for it and
            // the MSDN documentation does not specify any preconditions
            // for calling it
            unsafe { GetLastError().into() }
        }

        // SAFETY: The name ptr is valid because it comes from a CStr
        let handle = unsafe { CreateMutexA(None, false, PCSTR(name.as_ptr().cast()))? };
        if handle.is_invalid() {
            return Err(get_last_error());
        }

        // SAFETY: The handle is valid since it was created right above
        match unsafe { WaitForSingleObject(handle, INFINITE) } {
            res if res == WAIT_OBJECT_0 || res == WAIT_ABANDONED => Ok(Self {
                handle,
                _not_send: PhantomData,
            }),
            _ => {
                // SAFETY: The handle is valid since it was created right above
                unsafe { CloseHandle(handle)? };
                Err(get_last_error())
            }
        }
    }
}

impl Drop for NamedMutex {
    fn drop(&mut self) {
        // SAFETY: the handle is guaranteed to be valid
        // because this type itself created it and it
        // was never exposed outside. Also the requirement
        // that the calling thread must own the handle
        // is upheld because this type is `!Send`
        let _ = unsafe { ReleaseMutex(self.handle) };

        // SAFETY: the handle is valid as explained above.
        let _ = unsafe { CloseHandle(self.handle) };
    }
}

#[cfg(test)]
mod tests {
    use std::{
        path::PathBuf,
        process::{ExitStatus, Output},
    };

    use wdk_build::{CpuArchitecture, KmdfConfig, UmdfConfig};

    use super::*;

    #[test]
    fn new_succeeds_for_valid_args() {
        let package_name = "test_package";
        let working_dir = PathBuf::from("D:/absolute/path/to/working/dir");
        let target_dir = PathBuf::from("C:/absolute/path/to/target/dir");
        let arch = CpuArchitecture::Amd64;

        let package_task_params = PackageTaskParams {
            package_name,
            working_dir: &working_dir,
            target_dir: &target_dir,
            target_arch: &arch,
            driver_model: DriverConfig::Kmdf(KmdfConfig::default()),
            sample_class: false,
            sign_mode: SignMode::Test {
                verify_signature: false,
                signtool_args: None,
            },
            inf2cat_args: None,
            stampinf_args: None,
            infverif_args: None,
            target_platform: TargetPlatform::Universal,
        };
        let dest_root = target_dir.join(format!("{package_name}_package"));

        let command_exec = CommandExec::default();
        let wdk_build = WdkBuild::default();
        let fs = Fs::default();
        let task = PackageTask::new(package_task_params, &wdk_build, &command_exec, &fs);
        assert_eq!(task.package_name, package_name.replace('-', "_"));
        assert_eq!(
            task.sign_mode,
            SignMode::Test {
                verify_signature: false,
                signtool_args: None,
            }
        );
        assert!(!task.sample_class);
        assert_eq!(task.src_inx_file_path, working_dir.join("test_package.inx"));
        assert_eq!(
            task.src_driver_binary_file_path,
            target_dir.join("test_package.dll")
        );
        assert_eq!(
            task.src_renamed_driver_binary_file_path,
            target_dir.join("test_package.sys")
        );
        assert_eq!(task.src_pdb_file_path, target_dir.join("test_package.pdb"));
        assert_eq!(task.dest_root_package_folder, dest_root);
        assert_eq!(task.dest_inf_file_path, dest_root.join("test_package.inf"));
        assert_eq!(
            task.dest_driver_binary_path,
            dest_root.join("test_package.sys")
        );
        assert_eq!(task.dest_pdb_file_path, dest_root.join("test_package.pdb"));
        assert_eq!(
            task.dest_cert_file_path,
            dest_root.join("WDRLocalTestCert.cer")
        );
        assert_eq!(task.dest_cat_file_path, dest_root.join("test_package.cat"));
        assert_eq!(*task.arch, arch);
        assert_eq!(task.os_mapping, "10_x64");
        assert!(matches!(task.driver_model, DriverConfig::Kmdf(_)));
    }

    #[test]
    #[should_panic(expected = "Target directory path must be absolute. Input path: \
                               ../relative/path/to/target/dir")]
    fn new_panics_when_target_dir_is_not_absolute() {
        let package_name = "test_package";
        let working_dir = PathBuf::from("C:/absolute/path/to/working/dir");
        let target_dir = PathBuf::from("../relative/path/to/target/dir");
        let arch = CpuArchitecture::Amd64;

        let package_task_params = PackageTaskParams {
            package_name,
            working_dir: &working_dir,
            target_dir: &target_dir,
            target_arch: &arch,
            driver_model: DriverConfig::Kmdf(KmdfConfig::default()),
            sample_class: false,
            sign_mode: SignMode::Test {
                verify_signature: false,
                signtool_args: None,
            },
            inf2cat_args: None,
            stampinf_args: None,
            infverif_args: None,
            target_platform: TargetPlatform::Universal,
        };

        let command_exec = CommandExec::default();
        let wdk_build = WdkBuild::default();
        let fs = Fs::default();

        PackageTask::new(package_task_params, &wdk_build, &command_exec, &fs);
    }

    #[test]
    #[should_panic(expected = "Working directory path must be absolute. Input path: \
                               relative/path/to/working/dir")]
    fn new_panics_when_working_dir_is_not_absolute() {
        let package_name = "test_package";
        let working_dir = PathBuf::from("relative/path/to/working/dir");
        let target_dir = PathBuf::from("E:/absolute/path/to/target/dir");
        let arch = CpuArchitecture::Amd64;

        let package_task_params = PackageTaskParams {
            package_name,
            working_dir: &working_dir,
            target_dir: &target_dir,
            target_arch: &arch,
            driver_model: DriverConfig::Kmdf(KmdfConfig::default()),
            sample_class: false,
            sign_mode: SignMode::Test {
                verify_signature: false,
                signtool_args: None,
            },
            inf2cat_args: None,
            stampinf_args: None,
            infverif_args: None,
            target_platform: TargetPlatform::Universal,
        };

        let command_exec = CommandExec::default();
        let wdk_build = WdkBuild::default();
        let fs = Fs::default();

        PackageTask::new(package_task_params, &wdk_build, &command_exec, &fs);
    }

    #[test]
    fn stampinf_version_overrides_with_env_var() {
        // verify both with and without the env var set scenarios
        let scenarios = [
            ("env_set", Some("1.2.3.4"), true),
            ("env_empty", Some(""), false),
            ("env_spaces", Some("  "), false),
            ("env_unset", None, false),
        ];

        for (name, env_val, expect_skip_v) in scenarios {
            let result =
                crate::test_utils::with_env(&[(STAMPINF_VERSION_ENV_VAR, env_val)], || {
                    let package_name = "driver";
                    let working_dir = PathBuf::from("C:/abs/driver");
                    let target_dir = PathBuf::from("C:/abs/driver/target/debug");
                    let arch = CpuArchitecture::Amd64;

                    let params = PackageTaskParams {
                        package_name,
                        working_dir: &working_dir,
                        target_dir: &target_dir,
                        target_arch: &arch,
                        driver_model: DriverConfig::Kmdf(KmdfConfig::default()),
                        sample_class: false,
                        sign_mode: SignMode::Test {
                            verify_signature: false,
                            signtool_args: None,
                        },
                        inf2cat_args: None,
                        stampinf_args: None,
                        infverif_args: None,
                        target_platform: TargetPlatform::Universal,
                    };

                    let wdk_build = WdkBuild::default();
                    let fs = Fs::default();
                    let mut command_exec = CommandExec::default();

                    command_exec
                        .expect_run()
                        .withf(move |cmd: &dyn AsRef<Path>, args: &[&str], _, _| {
                            if cmd.as_ref() != Path::new("stampinf") {
                                return false;
                            }
                            let has_v = args.contains(&"-v");
                            if expect_skip_v {
                                !has_v
                            } else {
                                args.windows(2).any(|w| w == ["-v", "*"])
                            }
                        })
                        .once()
                        .return_once(|_, _, _, _| {
                            Ok(Output {
                                status: ExitStatus::default(),
                                stdout: vec![],
                                stderr: vec![],
                            })
                        });

                    let task = PackageTask::new(params, &wdk_build, &command_exec, &fs);
                    task.run_stampinf()
                });

            assert!(
                result.is_ok(),
                "scenario {name} failed (env_set={env_val:?})"
            );
        }
    }

    fn assert_stampinf_args(env_version: Option<&str>, stampinf_args: &[&str], expected: &[&str]) {
        let working_dir = PathBuf::from("C:/abs/driver");
        let target_dir = PathBuf::from("C:/abs/driver/target/debug");
        let arch = CpuArchitecture::Amd64;

        let params = PackageTaskParams {
            package_name: "driver",
            working_dir: &working_dir,
            target_dir: &target_dir,
            target_arch: &arch,
            driver_model: DriverConfig::Kmdf(KmdfConfig::default()),
            sample_class: false,
            sign_mode: SignMode::Off,
            inf2cat_args: None,
            stampinf_args: Some(stampinf_args.iter().map(ToString::to_string).collect()),
            infverif_args: None,
            target_platform: TargetPlatform::Universal,
        };

        let wdk_build = WdkBuild::default();
        let fs = Fs::default();
        let mut command_exec = CommandExec::default();
        let expected_inf_file_path = target_dir
            .join("driver_package")
            .join("driver.inf")
            .to_string_lossy()
            .into_owned();
        let expected: Vec<String> = expected.iter().map(ToString::to_string).collect();
        command_exec
            .expect_run()
            .withf(move |cmd: &dyn AsRef<Path>, args: &[&str], _, _| {
                cmd.as_ref() == Path::new("stampinf")
                    && args.len() >= 2
                    && args[0] == "-f"
                    && args[1] == expected_inf_file_path
                    && args[2..] == expected[..]
            })
            .once()
            .return_once(|_, _, _, _| {
                Ok(Output {
                    status: ExitStatus::default(),
                    stdout: vec![],
                    stderr: vec![],
                })
            });

        let result =
            crate::test_utils::with_env(&[(STAMPINF_VERSION_ENV_VAR, env_version)], || {
                let task = PackageTask::new(params, &wdk_build, &command_exec, &fs);
                task.run_stampinf()
            });
        assert!(result.is_ok());
    }

    /// The `-k` value cargo-wdk derives from the default KMDF metadata.
    fn default_kmdf_version() -> String {
        let kmdf = KmdfConfig::default();
        format!(
            "{}.{}",
            kmdf.kmdf_version_major, kmdf.target_kmdf_version_minor
        )
    }

    #[test]
    fn run_stampinf_appends_custom_args_after_the_defaults() {
        assert_stampinf_args(
            None,
            &["/p", "Contoso Ltd", "-n"],
            &[
                "-d",
                "*",
                "-a",
                "amd64",
                "-c",
                "driver.cat",
                "-v",
                "*",
                "-k",
                &default_kmdf_version(),
                "/p",
                "Contoso Ltd",
                "-n",
            ],
        );
    }

    #[test]
    fn run_stampinf_drops_default_date_and_version_when_caller_supplies_them() {
        assert_stampinf_args(
            None,
            &["-d", "01/01/2026", "/V", "1.2.3.4"],
            &[
                "-a",
                "amd64",
                "-c",
                "driver.cat",
                "-k",
                &default_kmdf_version(),
                "-d",
                "01/01/2026",
                "/V",
                "1.2.3.4",
            ],
        );
    }

    #[test]
    fn run_stampinf_caller_version_wins_over_env_var() {
        assert_stampinf_args(
            Some("9.9.9.9"),
            &["/v", "1.2.3.4"],
            &[
                "-d",
                "*",
                "-a",
                "amd64",
                "-c",
                "driver.cat",
                "-k",
                &default_kmdf_version(),
                "/v",
                "1.2.3.4",
            ],
        );
    }

    #[test]
    fn run_inf2cat_with_no_args_uses_arch_os_and_uselocaltime() {
        let working_dir = PathBuf::from("C:/abs/driver");
        let target_dir = PathBuf::from("C:/abs/driver/target/debug");
        let arch = CpuArchitecture::Amd64;

        let params = PackageTaskParams {
            package_name: "driver",
            working_dir: &working_dir,
            target_dir: &target_dir,
            target_arch: &arch,
            driver_model: DriverConfig::Kmdf(KmdfConfig::default()),
            sample_class: false,
            sign_mode: SignMode::Test {
                verify_signature: false,
                signtool_args: None,
            },
            inf2cat_args: None,
            stampinf_args: None,
            infverif_args: None,
            target_platform: TargetPlatform::Universal,
        };

        let wdk_build = WdkBuild::default();
        let fs = Fs::default();
        let mut command_exec = CommandExec::default();
        command_exec
            .expect_run()
            .withf(move |cmd: &dyn AsRef<Path>, args: &[&str], _, _| {
                cmd.as_ref() == Path::new("inf2cat")
                    && args[0].starts_with("/driver:")
                    && args.contains(&"/os:10_x64")
                    && args.contains(&"/uselocaltime")
            })
            .once()
            .return_once(|_, _, _, _| {
                Ok(Output {
                    status: ExitStatus::default(),
                    stdout: vec![],
                    stderr: vec![],
                })
            });

        let task = PackageTask::new(params, &wdk_build, &command_exec, &fs);
        assert!(task.run_inf2cat().is_ok());
    }

    #[test]
    fn run_inf2cat_with_empty_custom_args_passes_only_driver_arg() {
        let working_dir = PathBuf::from("C:/abs/driver");
        let target_dir = PathBuf::from("C:/abs/driver/target/debug");
        let arch = CpuArchitecture::Amd64;

        let params = PackageTaskParams {
            package_name: "driver",
            working_dir: &working_dir,
            target_dir: &target_dir,
            target_arch: &arch,
            driver_model: DriverConfig::Kmdf(KmdfConfig::default()),
            sample_class: false,
            sign_mode: SignMode::Test {
                verify_signature: false,
                signtool_args: None,
            },
            inf2cat_args: Some(Vec::new()),
            stampinf_args: None,
            infverif_args: None,
            target_platform: TargetPlatform::Universal,
        };

        let wdk_build = WdkBuild::default();
        let fs = Fs::default();
        let mut command_exec = CommandExec::default();
        command_exec
            .expect_run()
            .withf(move |cmd: &dyn AsRef<Path>, args: &[&str], _, _| {
                cmd.as_ref() == Path::new("inf2cat")
                    && args.len() == 1
                    && args[0].starts_with("/driver:")
            })
            .once()
            .return_once(|_, _, _, _| {
                Ok(Output {
                    status: ExitStatus::default(),
                    stdout: vec![],
                    stderr: vec![],
                })
            });

        let task = PackageTask::new(params, &wdk_build, &command_exec, &fs);
        assert!(task.run_inf2cat().is_ok());
    }

    #[test]
    fn run_inf2cat_with_custom_args_forwards_them_verbatim() {
        let working_dir = PathBuf::from("C:/abs/driver");
        let target_dir = PathBuf::from("C:/abs/driver/target/debug");
        let arch = CpuArchitecture::Amd64;

        let params = PackageTaskParams {
            package_name: "driver",
            working_dir: &working_dir,
            target_dir: &target_dir,
            target_arch: &arch,
            driver_model: DriverConfig::Kmdf(KmdfConfig::default()),
            sample_class: false,
            sign_mode: SignMode::Test {
                verify_signature: false,
                signtool_args: None,
            },
            inf2cat_args: Some(vec![
                "/os:10_x64,10_CO_X64".to_string(),
                "/verbose".to_string(),
            ]),
            stampinf_args: None,
            infverif_args: None,
            target_platform: TargetPlatform::Universal,
        };

        let wdk_build = WdkBuild::default();
        let fs = Fs::default();
        let mut command_exec = CommandExec::default();
        command_exec
            .expect_run()
            .withf(move |cmd: &dyn AsRef<Path>, args: &[&str], _, _| {
                cmd.as_ref() == Path::new("inf2cat")
                    && args[0].starts_with("/driver:")
                    && args.contains(&"/os:10_x64,10_CO_X64")
                    && args.contains(&"/verbose")
                    && !args.contains(&"/uselocaltime")
                    && !args.contains(&"/os:10_x64")
            })
            .once()
            .return_once(|_, _, _, _| {
                Ok(Output {
                    status: ExitStatus::default(),
                    stdout: vec![],
                    stderr: vec![],
                })
            });

        let task = PackageTask::new(params, &wdk_build, &command_exec, &fs);
        assert!(task.run_inf2cat().is_ok());
    }

    #[test]
    fn target_platform_maps_to_infverif_flag() {
        assert_eq!(TargetPlatform::Universal.as_infverif_flag(), "/u");
        assert_eq!(TargetPlatform::Desktop.as_infverif_flag(), "/h");
        assert_eq!(TargetPlatform::Windows.as_infverif_flag(), "/w");
    }

    mod signtool {
        use super::*;

        // Builds a minimal `PackageTask` suitable for exercising
        // `run_signtool_sign` in isolation. The signing method does not
        // read `sign_mode`, so `Off` is used here; the caller passes
        // the signtool argument slice under test directly.
        fn create_package_task<'a>(
            wdk_build: &'a WdkBuild,
            command_exec: &'a CommandExec,
            fs: &'a Fs,
            arch: &'a CpuArchitecture,
        ) -> PackageTask<'a> {
            let params = PackageTaskParams {
                package_name: "driver",
                working_dir: Path::new("C:/abs/working"),
                target_dir: Path::new("C:/abs/target"),
                target_arch: arch,
                driver_model: DriverConfig::Kmdf(KmdfConfig::default()),
                sample_class: false,
                sign_mode: SignMode::Off,
                inf2cat_args: None,
                stampinf_args: None,
                infverif_args: None,
                target_platform: TargetPlatform::Universal,
            };
            PackageTask::new(params, wdk_build, command_exec, fs)
        }

        // Returns a mocked `CommandExec` that expects a single `signtool`
        // invocation with exactly the provided argument vector and
        // redaction indices.
        fn expect_signtool_args(
            expected: Vec<String>,
            expected_redaction_indices: Vec<usize>,
        ) -> CommandExec {
            let mut command_exec = CommandExec::default();
            command_exec
                .expect_run_with_redaction()
                .withf(move |command, args, redaction_indices, _env, _cwd| {
                    command.as_ref() == Path::new("signtool")
                        && args == expected
                        && redaction_indices == expected_redaction_indices.as_slice()
                })
                .once()
                .returning(|_, _, _, _, _| {
                    Ok(Output {
                        status: ExitStatus::default(),
                        stdout: vec![],
                        stderr: vec![],
                    })
                });
            command_exec
        }

        #[test]
        fn sign_with_custom_args_forwards_them_verbatim() {
            let arch = CpuArchitecture::Amd64;
            let command_exec = expect_signtool_args(
                [
                    "sign",
                    "/fd",
                    "SHA384",
                    "/f",
                    "C:/certs/my.pfx",
                    "/p",
                    "secret",
                    "C:/pkg/driver.sys",
                ]
                .into_iter()
                .map(String::from)
                .collect(),
                vec![6],
            );
            let wdk_build = WdkBuild::default();
            let fs = Fs::default();
            let task = create_package_task(&wdk_build, &command_exec, &fs, &arch);

            let signtool_args = [
                "/fd".to_string(),
                "SHA384".to_string(),
                "/f".to_string(),
                "C:/certs/my.pfx".to_string(),
                "/p".to_string(),
                "secret".to_string(),
            ];
            task.run_signtool_sign(Path::new("C:/pkg/driver.sys"), &signtool_args)
                .expect("signing should succeed");
        }

        #[test]
        fn sign_redacts_password_value_arg_by_redaction_index() {
            let arch = CpuArchitecture::Amd64;
            let command_exec = expect_signtool_args(
                [
                    "sign",
                    "/f",
                    "cert.pfx",
                    "/p",
                    "secret",
                    "/fd",
                    "SHA256",
                    "C:/pkg/driver.sys",
                ]
                .into_iter()
                .map(String::from)
                .collect(),
                vec![4],
            );
            let wdk_build = WdkBuild::default();
            let fs = Fs::default();
            let task = create_package_task(&wdk_build, &command_exec, &fs, &arch);

            let signtool_args = [
                "/f".to_string(),
                "cert.pfx".to_string(),
                "/p".to_string(),
                "secret".to_string(),
                "/fd".to_string(),
                "SHA256".to_string(),
            ];
            task.run_signtool_sign(Path::new("C:/pkg/driver.sys"), &signtool_args)
                .expect("signing should succeed");
        }

        #[test]
        fn sign_redacts_password_value_case_insensitively() {
            let arch = CpuArchitecture::Amd64;
            let command_exec = expect_signtool_args(
                [
                    "sign",
                    "/f",
                    "cert.pfx",
                    "-P",
                    "secret",
                    "/fd",
                    "SHA256",
                    "C:/pkg/driver.sys",
                ]
                .into_iter()
                .map(String::from)
                .collect(),
                vec![4],
            );
            let wdk_build = WdkBuild::default();
            let fs = Fs::default();
            let task = create_package_task(&wdk_build, &command_exec, &fs, &arch);

            let signtool_args = [
                "/f".to_string(),
                "cert.pfx".to_string(),
                "-P".to_string(),
                "secret".to_string(),
                "/fd".to_string(),
                "SHA256".to_string(),
            ];
            task.run_signtool_sign(Path::new("C:/pkg/driver.sys"), &signtool_args)
                .expect("signing should succeed");
        }

        #[test]
        fn sign_does_not_redact_file_operand_if_password_is_missing() {
            let arch = CpuArchitecture::Amd64;
            let command_exec = expect_signtool_args(
                ["sign", "/f", "cert.pfx", "/p", "C:/pkg/driver.sys"]
                    .into_iter()
                    .map(String::from)
                    .collect(),
                vec![],
            );
            let wdk_build = WdkBuild::default();
            let fs = Fs::default();
            let task = create_package_task(&wdk_build, &command_exec, &fs, &arch);

            let signtool_args = ["/f".to_string(), "cert.pfx".to_string(), "/p".to_string()];
            task.run_signtool_sign(Path::new("C:/pkg/driver.sys"), &signtool_args)
                .expect("signing should succeed");
        }

        #[test]
        fn sign_and_verify_with_empty_custom_args_skips_defaults() {
            let arch = CpuArchitecture::Amd64;
            let mut command_exec = CommandExec::default();
            for file_name in ["driver.sys", "driver.cat"] {
                command_exec
                    .expect_run_with_redaction()
                    .withf(move |command, args, redaction_indices, _env, _cwd| {
                        command.as_ref() == Path::new("signtool")
                            && args.len() == 2
                            && args[0] == "sign"
                            && Path::new(args[1]).ends_with(file_name)
                            && redaction_indices.is_empty()
                    })
                    .once()
                    .returning(|_, _, _, _, _| {
                        Ok(Output {
                            status: ExitStatus::default(),
                            stdout: vec![],
                            stderr: vec![],
                        })
                    });
            }

            let wdk_build = WdkBuild::default();
            let fs = Fs::default();
            let mut task = create_package_task(&wdk_build, &command_exec, &fs, &arch);
            task.sign_mode = SignMode::Test {
                verify_signature: false,
                signtool_args: Some(Vec::new()),
            };

            task.sign_and_verify()
                .expect("empty custom arguments should be forwarded without defaults");
        }

        #[test]
        fn sign_and_verify_fails_when_signtool_fails() {
            let arch = CpuArchitecture::Amd64;
            let mut command_exec = CommandExec::default();
            command_exec
                .expect_run_with_redaction()
                .withf(|command, args, _redaction_indices, _env, _cwd| {
                    command.as_ref() == Path::new("signtool") && args.first() == Some(&"sign")
                })
                .once()
                .returning(|_, _, _, _, _| {
                    Err(crate::providers::error::CommandError::CommandFailed {
                        command: "signtool".to_string(),
                        args: vec![],
                        stdout: String::new(),
                    })
                });

            let fs = Fs::default();

            let wdk_build = WdkBuild::default();
            let working_dir = PathBuf::from("C:/abs/working");
            let target_dir = PathBuf::from("C:/abs/target");
            let params = PackageTaskParams {
                package_name: "driver",
                working_dir: &working_dir,
                target_dir: &target_dir,
                target_arch: &arch,
                driver_model: DriverConfig::Kmdf(KmdfConfig::default()),
                sample_class: false,
                sign_mode: SignMode::Test {
                    verify_signature: false,
                    signtool_args: Some(vec![
                        "/s".to_string(),
                        "MyStore".to_string(),
                        "/n".to_string(),
                        "MyCert".to_string(),
                        "/fd".to_string(),
                        "SHA256".to_string(),
                    ]),
                },
                inf2cat_args: None,
                stampinf_args: None,
                infverif_args: None,
                target_platform: TargetPlatform::Universal,
            };
            let task = PackageTask::new(params, &wdk_build, &command_exec, &fs);

            assert!(task.sign_and_verify().is_err());
        }

        #[test]
        fn sign_and_verify_exports_cert_directly_to_package_after_signing() {
            let arch = CpuArchitecture::Amd64;
            let mut seq = mockall::Sequence::new();
            let mut command_exec = CommandExec::default();

            command_exec
                .expect_run()
                .withf(|command, args, _env, _cwd| {
                    command.as_ref() == Path::new("certmgr.exe")
                        && args == ["-s", WDR_TEST_CERT_STORE]
                })
                .once()
                .in_sequence(&mut seq)
                .returning(|_, _, _, _| {
                    Ok(Output {
                        status: ExitStatus::default(),
                        stdout: b"Subject: CN=WDRLocalTestCert".to_vec(),
                        stderr: vec![],
                    })
                });

            for file_name in ["driver.sys", "driver.cat"] {
                command_exec
                    .expect_run_with_redaction()
                    .withf(move |command, args, _redaction_indices, _env, _cwd| {
                        command.as_ref() == Path::new("signtool")
                            && args.first() == Some(&"sign")
                            && args
                                .last()
                                .is_some_and(|p| Path::new(p).ends_with(file_name))
                    })
                    .once()
                    .in_sequence(&mut seq)
                    .returning(|_, _, _, _, _| {
                        Ok(Output {
                            status: ExitStatus::default(),
                            stdout: vec![],
                            stderr: vec![],
                        })
                    });
            }

            let expected_cert_dest = Path::new("C:/abs/target")
                .join("driver_package")
                .join("WDRLocalTestCert.cer");
            command_exec
                .expect_run()
                .withf(move |command, args, _env, _cwd| {
                    command.as_ref() == Path::new("certmgr.exe")
                        && args
                            == [
                                "-put",
                                "-s",
                                WDR_TEST_CERT_STORE,
                                "-c",
                                "-n",
                                WDR_LOCAL_TEST_CERT,
                                expected_cert_dest.to_string_lossy().as_ref(),
                            ]
                })
                .once()
                .in_sequence(&mut seq)
                .returning(|_, _, _, _| {
                    Ok(Output {
                        status: ExitStatus::default(),
                        stdout: vec![],
                        stderr: vec![],
                    })
                });

            let wdk_build = WdkBuild::default();
            let fs = Fs::default();
            let mut task = create_package_task(&wdk_build, &command_exec, &fs, &arch);
            task.sign_mode = SignMode::Test {
                verify_signature: false,
                signtool_args: None,
            };

            task.sign_and_verify()
                .expect("signing and certificate export should succeed");
        }

        #[test]
        fn sign_and_verify_does_not_export_cert_when_signing_fails() {
            let arch = CpuArchitecture::Amd64;
            let mut command_exec = CommandExec::default();

            command_exec
                .expect_run()
                .withf(|command, args, _env, _cwd| {
                    command.as_ref() == Path::new("certmgr.exe")
                        && args == ["-s", WDR_TEST_CERT_STORE]
                })
                .once()
                .returning(|_, _, _, _| {
                    Ok(Output {
                        status: ExitStatus::default(),
                        stdout: b"Subject: CN=WDRLocalTestCert".to_vec(),
                        stderr: vec![],
                    })
                });

            command_exec
                .expect_run_with_redaction()
                .withf(|command, args, _redaction_indices, _env, _cwd| {
                    command.as_ref() == Path::new("signtool") && args.first() == Some(&"sign")
                })
                .once()
                .returning(|_, _, _, _, _| {
                    Err(crate::providers::error::CommandError::CommandFailed {
                        command: "signtool".to_string(),
                        args: vec![],
                        stdout: String::new(),
                    })
                });

            // `certmgr.exe -put` must not be called when signing fails.
            let wdk_build = WdkBuild::default();
            let fs = Fs::default();
            let mut task = create_package_task(&wdk_build, &command_exec, &fs, &arch);
            task.sign_mode = SignMode::Test {
                verify_signature: false,
                signtool_args: None,
            };

            assert!(matches!(
                task.sign_and_verify(),
                Err(PackageTaskError::SigntoolSignCommand { .. })
            ));
        }
    }

    fn assert_infverif_mode_flag(
        driver_model: DriverConfig,
        target_platform: TargetPlatform,
        expected_mode_flag: &'static str,
    ) {
        let package_name = "driver";
        let working_dir = PathBuf::from("C:/abs/driver");
        let target_dir = PathBuf::from("C:/abs/driver/target/debug");
        let arch = CpuArchitecture::Amd64;

        let params = PackageTaskParams {
            package_name,
            working_dir: &working_dir,
            target_dir: &target_dir,
            target_arch: &arch,
            driver_model,
            sample_class: false,
            sign_mode: SignMode::Off,
            inf2cat_args: None,
            stampinf_args: None,
            infverif_args: None,
            target_platform,
        };

        let fs = Fs::default();
        let wdk_build = WdkBuild::default();

        let mut command_exec = CommandExec::default();
        command_exec
            .expect_run()
            .withf(move |cmd: &dyn AsRef<Path>, args: &[&str], _, _| {
                cmd.as_ref() == Path::new("infverif")
                    && args.len() >= 2
                    && args[0] == "/v"
                    && args[1] == expected_mode_flag
            })
            .once()
            .returning(|_, _, _, _| {
                Ok(Output {
                    status: ExitStatus::default(),
                    stdout: vec![],
                    stderr: vec![],
                })
            });

        let task = PackageTask::new(params, &wdk_build, &command_exec, &fs);
        assert!(task.run_infverif().is_ok());
    }

    #[test]
    fn run_infverif_defaults_to_universal_for_all_driver_models() {
        assert_infverif_mode_flag(
            DriverConfig::Kmdf(KmdfConfig::default()),
            TargetPlatform::Universal,
            "/u",
        );
        assert_infverif_mode_flag(DriverConfig::Wdm, TargetPlatform::Universal, "/u");
        assert_infverif_mode_flag(
            DriverConfig::Umdf(UmdfConfig::default()),
            TargetPlatform::Universal,
            "/u",
        );
    }

    #[test]
    fn run_infverif_uses_target_platform_mode_flag() {
        assert_infverif_mode_flag(
            DriverConfig::Kmdf(KmdfConfig::default()),
            TargetPlatform::Universal,
            "/u",
        );
        assert_infverif_mode_flag(
            DriverConfig::Kmdf(KmdfConfig::default()),
            TargetPlatform::Desktop,
            "/h",
        );
        assert_infverif_mode_flag(
            DriverConfig::Kmdf(KmdfConfig::default()),
            TargetPlatform::Windows,
            "/w",
        );
    }

    #[test]
    fn run_infverif_with_custom_args_forwards_them_verbatim() {
        let working_dir = PathBuf::from("C:/abs/driver");
        let target_dir = PathBuf::from("C:/abs/driver/target/debug");
        let arch = CpuArchitecture::Amd64;

        let params = PackageTaskParams {
            package_name: "driver",
            working_dir: &working_dir,
            target_dir: &target_dir,
            target_arch: &arch,
            driver_model: DriverConfig::Kmdf(KmdfConfig::default()),
            sample_class: true,
            sign_mode: SignMode::Off,
            inf2cat_args: None,
            stampinf_args: None,
            infverif_args: Some(vec![
                "/rulever".to_string(),
                "10.0.22621".to_string(),
                "/info".to_string(),
            ]),
            target_platform: TargetPlatform::Universal,
        };

        let fs = Fs::default();
        let mut wdk_build = WdkBuild::default();
        wdk_build
            .expect_detect_wdk_build_number()
            .once()
            .returning(|| Ok(26101));

        let expected_args_before_inf = ["/v", "/u", "/samples", "/rulever", "10.0.22621", "/info"];
        let expected_inf_path = target_dir
            .join("driver_package")
            .join("driver.inf")
            .to_string_lossy()
            .to_string();
        let mut command_exec = CommandExec::default();
        command_exec
            .expect_run()
            .withf(move |cmd: &dyn AsRef<Path>, args: &[&str], _, _| {
                cmd.as_ref() == Path::new("infverif")
                    && args[..args.len() - 1] == expected_args_before_inf
                    && args[args.len() - 1] == expected_inf_path
            })
            .once()
            .returning(|_, _, _, _| {
                Ok(Output {
                    status: ExitStatus::default(),
                    stdout: vec![],
                    stderr: vec![],
                })
            });

        let task = PackageTask::new(params, &wdk_build, &command_exec, &fs);
        assert!(task.run_infverif().is_ok());
    }

    mod named_mutex {
        use std::{
            ffi::CString,
            sync::{
                Barrier,
                atomic::{AtomicUsize, Ordering},
            },
            thread,
            time::Duration,
        };

        use super::super::NamedMutex;

        /// Tests that two threads successfully acquire `NamedMutex`
        /// and it prevents them from running concurrently.
        #[test]
        fn acquire_works_correctly() {
            // The way this test work is:
            // 1. We create two threads that start at the same time thanks
            // to a barrier
            // 2. Both increment a counter `active` while they run holding
            // the mutex
            // 3. Both also increment another counter `completed` when they
            //    finish
            // 4. We verify that `active` never exceeds 1 i.e. there's no
            //    concurrent
            // execution and `completed` is 2 at the end i.e. both threads run
            // to completion

            let barrier = Barrier::new(2);
            let active = AtomicUsize::new(0);
            let completed = AtomicUsize::new(0);

            thread::scope(|s| {
                for _ in 0..2 {
                    s.spawn(|| {
                        let name =
                            CString::new("happy_path_d44f8b8a817").expect("it is a valid C string");

                        barrier.wait();
                        let guard = NamedMutex::acquire(name.as_c_str())
                            .expect("thread should acquire mutex");

                        let active_prev = active.fetch_add(1, Ordering::SeqCst);
                        assert_eq!(active_prev, 0, "named mutex allowed concurrent access");

                        thread::sleep(Duration::from_millis(100));

                        let active_prev = active.fetch_sub(1, Ordering::SeqCst);
                        assert_eq!(active_prev, 1, "active counter should drop back to zero");

                        drop(guard);

                        completed.fetch_add(1, Ordering::SeqCst);
                    });
                }
            });

            assert_eq!(completed.load(Ordering::SeqCst), 2);
            assert_eq!(active.load(Ordering::SeqCst), 0);
        }

        /// Tests that `NamedMutex` can be acquired even after the previous
        /// owner abandoned it (e.g. crashed) without releasing
        ///
        /// What we are really testing here is `WaitForSingleObject`
        /// inside `NamedMutex::acquire` returning `WAIT_ABANDONED`
        #[test]
        fn acquire_works_when_abandoned() {
            fn acquire_mutex() -> NamedMutex {
                let name =
                    CString::new("abandoned_owner_d44f8b8a817").expect("it is a valid C string");
                NamedMutex::acquire(name.as_c_str()).expect("thread should acquire mutex")
            }

            // Acquire the mutex on a thread and abandon it
            thread::scope(|s| {
                s.spawn(|| {
                    let guard = acquire_mutex();
                    // Simulate an abnormal exit while still holding the mutex
                    // to trigger the WAIT_ABANDONED path
                    // for the next owner.
                    std::mem::forget(guard);
                });
            });

            // Try to acquire the same mutex from the main thread
            // which should succeed despite the abandonment above
            let guard = acquire_mutex();
            drop(guard);
        }
    }
}
