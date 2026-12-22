// Copyright (c) Microsoft Corporation
// License: MIT OR Apache-2.0
#![allow(clippy::too_many_lines)] // Package tests are longer and splitting them into sub functions can make the code less readable
#![allow(clippy::ref_option_ref)] // This is suppressed for mockall as it generates mocks with env_vars: &Option
use std::{
    collections::HashMap,
    os::windows::process::ExitStatusExt,
    path::{Path, PathBuf},
    process::{ExitStatus, Output},
    result::Result::Ok,
};

use cargo_metadata::Metadata as CargoMetadata;
use clap_cargo::Features;
use mockall::{Sequence, predicate::eq};
use mockall_double::double;
use wdk_build::{
    CpuArchitecture,
    DriverConfig,
    metadata::{TryFromCargoMetadataError, Wdk},
};

#[double]
use crate::providers::{
    exec::CommandExec,
    fs::Fs,
    metadata::Metadata as MetadataProvider,
    wdk_build::WdkBuild,
};
use crate::{
    actions::build::{
        BuildAction,
        BuildActionParams,
        PE_FILE_MACHINE_AMD64,
        PE_FILE_MACHINE_ARM64,
        Profile,
        SignMode,
        TargetPlatform,
        error::{BuildActionError, BuildTaskError, PackageTaskError},
        to_target_triple,
    },
    args::StringArg,
    providers::error::{CommandError, FileError},
};

////////////////////////////////////////////////////////////////////////////////
/// Standalone driver project tests
////////////////////////////////////////////////////////////////////////////////
// Test name is of form Given When Then
// Given: A driver project
// When: Default values are provided
// Then: It builds successfully
#[test]
pub fn given_a_driver_project_when_default_values_are_provided_then_it_builds_successfully() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = false;
    let sample_class = false;
    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        true,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(Some(cargo_build_output), 25100u32)
        .expect_default_package_task_steps(driver_name, target_arch, verify_signature);

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_driver_project_when_profile_is_release_then_it_builds_successfully() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = Some(Profile::Release);
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = false;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(Some(cargo_build_output), 25100u32)
        .expect_default_package_task_steps(driver_name, target_arch, verify_signature);

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_driver_project_when_target_arch_is_arm64_then_it_builds_successfully() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Arm64;
    let verify_signature = false;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        Some(&to_target_triple(target_arch)),
        profile,
        true,
    );
    let test_build_action =
        &TestBuildAction::new(cwd.clone(), profile, Some(target_arch), sample_class)
            .set_up_standalone_driver_project((workspace_member, package))
            .expect_default_build_task_steps(Some(cargo_build_output), 25100u32)
            .expect_default_package_task_steps(driver_name, target_arch, verify_signature);

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        Some(target_arch),
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_driver_project_when_profile_is_release_and_target_arch_is_arm64_then_it_builds_successfully()
 {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = Some(Profile::Release);
    let target_arch = CpuArchitecture::Arm64;
    let verify_signature = false;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        Some(&to_target_triple(target_arch)),
        profile,
        true,
    );

    let test_build_action =
        &TestBuildAction::new(cwd.clone(), profile, Some(target_arch), sample_class)
            .set_up_standalone_driver_project((workspace_member, package))
            .expect_default_build_task_steps(Some(cargo_build_output), 25100u32)
            .expect_default_package_task_steps(driver_name, target_arch, verify_signature);

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        Some(target_arch),
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_driver_project_when_built_explicitly_with_package_flag_then_it_builds_successfully()
{
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = false;
    let sample_class = false;
    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        true,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .with_packages(&[driver_name])
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(Some(cargo_build_output), 25100u32)
        .expect_default_package_task_steps(driver_name, target_arch, verify_signature);

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_sample_class_is_true_and_wdk_build_is_above_range_then_infverif_runs_with_samples_flag()
 {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = false;
    let sample_class = true;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(Some(cargo_build_output), 26101u32)
        .expect_package_task_steps_without_infverif(driver_name, target_arch, verify_signature)
        .expect_infverif(driver_name, &cwd, Some("/samples"), None)
        .expect_detect_wdk_build_number(26101u32);

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_sample_class_is_true_and_wdk_build_below_range_then_infverif_runs_with_msft_flag() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = false;
    let sample_class = true;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(Some(cargo_build_output), 25797u32)
        .expect_package_task_steps_without_infverif(driver_name, target_arch, verify_signature)
        .expect_infverif(driver_name, &cwd, Some("/msft"), None)
        .expect_detect_wdk_build_number(25797u32);

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_sample_class_is_true_and_wdk_build_within_range_then_infverif_is_skipped() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = false;
    let sample_class = true;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(Some(cargo_build_output), 26100u32)
        .expect_package_task_steps_without_infverif(driver_name, target_arch, verify_signature)
        .expect_detect_wdk_build_number(26100u32);

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_driver_project_when_verify_signature_is_true_then_it_builds_successfully() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = true;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(Some(cargo_build_output), 25100u32)
        .expect_default_package_task_steps(driver_name, target_arch, verify_signature);

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_driver_project_when_sign_mode_is_off_then_signing_and_verification_steps_are_skipped()
 {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = false;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .with_sign_mode(SignMode::Off)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(Some(cargo_build_output), 25100u32)
        .expect_package_task_steps_with_sign_mode_off(driver_name, target_arch);

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_driver_project_when_locked_is_set_then_it_is_forwarded_to_cargo_invocations() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = false;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        true,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .with_locked(true)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(Some(cargo_build_output), 25100u32)
        .expect_default_package_task_steps(driver_name, target_arch, verify_signature);

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_driver_project_when_self_signed_exists_then_it_should_skip_calling_makecert() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = true;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);
    let expected_certmgr_output = Output {
        status: ExitStatus::default(),
        stdout: r"==============Certificate # 1 ==========
                    Subject::
                    [0,0] 2.5.4.3 (CN) WDRLocalTestCert
                    Issuer::
                    [0,0] 2.5.4.3 (CN) WDRLocalTestCert
                    SerialNumber::
                    5E 04 0D 63 35 20 76 A5 4A E1 96 BF CF 01 0F 96
                    SHA1 Thumbprint::
                        FB972842 C63CD369 E07D0C71 88E17921 B5813C71
                    MD5 Thumbprint::
                        832B3F18 707EA3F6 54465207 345A93F1
                    Provider Type:: 1 Provider Name:: Microsoft Strong Cryptographic Provider Container: 68f79a6e-6afa-4ec7-be5b-16d6656edd3f KeySpec: 2
                    NotBefore::
                    Tue Jan 28 13:51:04 2025
                    NotAfter::
                    Sun Jan 01 05:29:59 2040
                    ==============No CTLs ==========
                    ==============No CRLs ==========
                    ==============================================
                    CertMgr Succeeded".as_bytes().to_vec(),
        stderr: vec![],
    };

    let expected_create_cert_output = Output {
        status: ExitStatus::default(),
        stdout: vec![],
        stderr: vec![],
    };

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        true,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(Some(cargo_build_output), 25100u32)
        .expect_read_driver_binary(driver_name, &cwd, target_arch)
        .expect_final_package_dir_created(driver_name, &cwd, true)
        .expect_inx_file_exists(driver_name, &cwd, true)
        .expect_copy_driver_binary_to_package_folder(driver_name, &cwd, true)
        .expect_copy_pdb_file_to_package_folder(driver_name, &cwd, true)
        .expect_copy_inx_file_to_package_folder(driver_name, &cwd, true, &cwd)
        .expect_stampinf(driver_name, &cwd, target_arch, None)
        .expect_inf2cat(driver_name, &cwd, target_arch, None)
        .expect_certmgr_exists_check(Some(expected_certmgr_output))
        .expect_signtool_sign_driver_binary_sys_file(driver_name, &cwd, None)
        .expect_signtool_sign_cat_file(driver_name, &cwd, None)
        .expect_certmgr_export_cert_from_store(driver_name, &cwd, Some(expected_create_cert_output))
        .expect_infverif(driver_name, &cwd, None, None)
        .expect_signtool_verify_driver_binary_sys_file(driver_name, &cwd, None)
        .expect_signtool_verify_cat_file(driver_name, &cwd, None);

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_driver_project_when_package_dir_exists_then_it_is_removed_and_recreated() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = false;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);
    let expected_certmgr_output = get_certmgr_success_output();

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        true,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(Some(cargo_build_output), 25100u32)
        .expect_read_driver_binary(driver_name, &cwd, target_arch)
        .expect_final_package_dir_created(driver_name, &cwd, true)
        .expect_inx_file_exists(driver_name, &cwd, true)
        .expect_copy_driver_binary_to_package_folder(driver_name, &cwd, true)
        .expect_copy_pdb_file_to_package_folder(driver_name, &cwd, true)
        .expect_copy_inx_file_to_package_folder(driver_name, &cwd, true, &cwd)
        .expect_stampinf(driver_name, &cwd, target_arch, None)
        .expect_inf2cat(driver_name, &cwd, target_arch, None)
        .expect_certmgr_exists_check(Some(expected_certmgr_output))
        .expect_makecert(None)
        .expect_signtool_sign_driver_binary_sys_file(driver_name, &cwd, None)
        .expect_signtool_sign_cat_file(driver_name, &cwd, None)
        .expect_certmgr_export_cert_from_store(driver_name, &cwd, None)
        .expect_infverif(driver_name, &cwd, None, None);

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_driver_project_when_inx_file_do_not_exist_then_package_should_fail() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = true;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        true,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(Some(cargo_build_output), 25100u32)
        .expect_read_driver_binary(driver_name, &cwd, target_arch)
        .expect_inx_file_exists(driver_name, &cwd, false);

    let build_action = initialize_build_action(
        &cwd,
        profile.as_ref(),
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
    assert!(build_action.is_ok());
    let run_result = build_action.expect("Failed to init build action").run();

    assert!(matches!(
        run_result.as_ref().expect_err("expected error"),
        BuildActionError::PackageTask(PackageTaskError::MissingInxSrcFile(_))
    ));
}

#[test]
pub fn given_a_driver_project_when_copy_of_an_artifact_fails_then_the_package_should_fail() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = true;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        Some(&to_target_triple(target_arch)),
        profile,
        true,
    );

    let test_build_action =
        &TestBuildAction::new(cwd.clone(), profile, Some(target_arch), sample_class)
            .set_up_standalone_driver_project((workspace_member, package))
            .expect_default_build_task_steps(Some(cargo_build_output), 25100u32)
            .expect_read_driver_binary(driver_name, &cwd, target_arch)
            .expect_final_package_dir_created(driver_name, &cwd, true)
            .expect_inx_file_exists(driver_name, &cwd, true)
            .expect_copy_driver_binary_to_package_folder(driver_name, &cwd, false);

    let build_action = initialize_build_action(
        &cwd,
        profile.as_ref(),
        Some(target_arch),
        verify_signature,
        sample_class,
        test_build_action,
    );
    assert!(build_action.is_ok());
    let run_result = build_action.expect("Failed to init build action").run();

    assert!(matches!(
        run_result.as_ref().expect_err("expected error"),
        BuildActionError::PackageTask(PackageTaskError::FileIo(_))
    ));
}

#[test]
pub fn given_a_driver_project_when_stampinf_command_execution_fails_then_package_should_fail() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = true;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    let expected_stampinf_output = Output {
        status: ExitStatus::from_raw(1),
        stdout: vec![],
        stderr: vec![],
    };

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        true,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(Some(cargo_build_output), 25100u32)
        .expect_read_driver_binary(driver_name, &cwd, target_arch)
        .expect_final_package_dir_created(driver_name, &cwd, true)
        .expect_inx_file_exists(driver_name, &cwd, true)
        .expect_copy_driver_binary_to_package_folder(driver_name, &cwd, true)
        .expect_copy_pdb_file_to_package_folder(driver_name, &cwd, true)
        .expect_copy_inx_file_to_package_folder(driver_name, &cwd, true, &cwd)
        .expect_stampinf(
            driver_name,
            &cwd,
            target_arch,
            Some(expected_stampinf_output),
        );

    let build_action = initialize_build_action(
        &cwd,
        profile.as_ref(),
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
    assert!(build_action.is_ok());
    let run_result = run_build_action(build_action);

    assert!(matches!(
        run_result.as_ref().expect_err("expected error"),
        BuildActionError::PackageTask(PackageTaskError::StampinfCommand(_))
    ));
}

#[test]
pub fn given_a_driver_project_when_inf2cat_command_execution_fails_then_package_should_fail() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = true;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    let expected_inf2cat_output = Output {
        status: ExitStatus::from_raw(1),
        stdout: vec![],
        stderr: vec![],
    };

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        true,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(Some(cargo_build_output), 25100u32)
        .expect_read_driver_binary(driver_name, &cwd, target_arch)
        .expect_final_package_dir_created(driver_name, &cwd, true)
        .expect_inx_file_exists(driver_name, &cwd, true)
        .expect_copy_driver_binary_to_package_folder(driver_name, &cwd, true)
        .expect_copy_pdb_file_to_package_folder(driver_name, &cwd, true)
        .expect_copy_inx_file_to_package_folder(driver_name, &cwd, true, &cwd)
        .expect_stampinf(driver_name, &cwd, target_arch, None)
        .expect_inf2cat(
            driver_name,
            &cwd,
            target_arch,
            Some(expected_inf2cat_output),
        );

    let build_action = initialize_build_action(
        &cwd,
        profile.as_ref(),
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
    assert!(build_action.is_ok());
    let run_result = run_build_action(build_action);

    assert!(matches!(
        run_result.as_ref().expect_err("expected error"),
        BuildActionError::PackageTask(PackageTaskError::Inf2CatCommand(_))
    ));
}

#[test]
pub fn given_a_driver_project_when_certmgr_command_execution_fails_then_package_should_fail() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = true;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    let expected_output = Output {
        status: ExitStatus::from_raw(1),
        stdout: vec![],
        stderr: vec![],
    };

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        true,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(Some(cargo_build_output), 25100u32)
        .expect_read_driver_binary(driver_name, &cwd, target_arch)
        .expect_final_package_dir_created(driver_name, &cwd, true)
        .expect_inx_file_exists(driver_name, &cwd, true)
        .expect_copy_driver_binary_to_package_folder(driver_name, &cwd, true)
        .expect_copy_pdb_file_to_package_folder(driver_name, &cwd, true)
        .expect_copy_inx_file_to_package_folder(driver_name, &cwd, true, &cwd)
        .expect_stampinf(driver_name, &cwd, target_arch, None)
        .expect_inf2cat(driver_name, &cwd, target_arch, None)
        .expect_infverif(driver_name, &cwd, None, None)
        .expect_certmgr_exists_check(Some(expected_output));

    let build_action = initialize_build_action(
        &cwd,
        profile.as_ref(),
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
    assert!(build_action.is_ok());
    let run_result = run_build_action(build_action);

    assert!(matches!(
        run_result.as_ref().expect_err("expected error"),
        BuildActionError::PackageTask(PackageTaskError::VerifyCertExistsInStoreCommand(_))
    ));
}

#[test]
pub fn given_a_driver_project_when_makecert_command_execution_fails_then_package_should_fail() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = true;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    let expected_output = Output {
        status: ExitStatus::from_raw(1),
        stdout: vec![],
        stderr: vec![],
    };

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        true,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(Some(cargo_build_output), 25100u32)
        .expect_read_driver_binary(driver_name, &cwd, target_arch)
        .expect_final_package_dir_created(driver_name, &cwd, true)
        .expect_inx_file_exists(driver_name, &cwd, true)
        .expect_copy_driver_binary_to_package_folder(driver_name, &cwd, true)
        .expect_copy_pdb_file_to_package_folder(driver_name, &cwd, true)
        .expect_copy_inx_file_to_package_folder(driver_name, &cwd, true, &cwd)
        .expect_stampinf(driver_name, &cwd, target_arch, None)
        .expect_inf2cat(driver_name, &cwd, target_arch, None)
        .expect_infverif(driver_name, &cwd, None, None)
        .expect_certmgr_exists_check(None)
        .expect_makecert(Some(expected_output));

    let build_action = initialize_build_action(
        &cwd,
        profile.as_ref(),
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
    assert!(build_action.is_ok());
    let run_result = run_build_action(build_action);

    assert!(matches!(
        run_result.as_ref().expect_err("expected error"),
        BuildActionError::PackageTask(PackageTaskError::CertGenerationInStoreCommand(_))
    ));
}

#[test]
pub fn given_a_driver_project_when_signtool_command_execution_fails_then_package_should_fail() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = true;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        true,
    );

    let expected_output = Output {
        status: ExitStatus::from_raw(1),
        stdout: vec![],
        stderr: vec![],
    };

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(Some(cargo_build_output), 25100u32)
        .expect_read_driver_binary(driver_name, &cwd, target_arch)
        .expect_final_package_dir_created(driver_name, &cwd, true)
        .expect_inx_file_exists(driver_name, &cwd, true)
        .expect_copy_driver_binary_to_package_folder(driver_name, &cwd, true)
        .expect_copy_pdb_file_to_package_folder(driver_name, &cwd, true)
        .expect_copy_inx_file_to_package_folder(driver_name, &cwd, true, &cwd)
        .expect_stampinf(driver_name, &cwd, target_arch, None)
        .expect_inf2cat(driver_name, &cwd, target_arch, None)
        .expect_infverif(driver_name, &cwd, None, None)
        .expect_certmgr_exists_check(None)
        .expect_makecert(None)
        .expect_signtool_sign_driver_binary_sys_file(driver_name, &cwd, Some(expected_output));

    let build_action = initialize_build_action(
        &cwd,
        profile.as_ref(),
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
    assert!(build_action.is_ok());
    let run_result = run_build_action(build_action);

    assert!(matches!(
        run_result.as_ref().expect_err("expected error"),
        BuildActionError::PackageTask(PackageTaskError::SigntoolSignCommand { .. })
    ));
}

#[test]
pub fn given_a_driver_project_when_infverif_command_execution_fails_then_package_should_fail() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = true;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        true,
    );

    let expected_output = Output {
        status: ExitStatus::from_raw(1),
        stdout: vec![],
        stderr: vec![],
    };

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(Some(cargo_build_output), 25100u32)
        .expect_read_driver_binary(driver_name, &cwd, target_arch)
        .expect_final_package_dir_created(driver_name, &cwd, true)
        .expect_inx_file_exists(driver_name, &cwd, true)
        .expect_copy_driver_binary_to_package_folder(driver_name, &cwd, true)
        .expect_copy_pdb_file_to_package_folder(driver_name, &cwd, true)
        .expect_copy_inx_file_to_package_folder(driver_name, &cwd, true, &cwd)
        .expect_stampinf(driver_name, &cwd, target_arch, None)
        .expect_inf2cat(driver_name, &cwd, target_arch, None)
        .expect_infverif(driver_name, &cwd, None, Some(expected_output));

    let build_action = initialize_build_action(
        &cwd,
        profile.as_ref(),
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
    assert!(build_action.is_ok());
    let run_result = run_build_action(build_action);

    assert!(matches!(
        run_result.as_ref().expect_err("expected error"),
        BuildActionError::PackageTask(PackageTaskError::InfVerificationCommand(_))
    ));
}

#[test]
pub fn given_a_non_driver_project_when_default_values_are_provided_with_no_wdk_metadata_are_provided_then_build_should_be_successful()
 {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let verify_signature = true;
    let sample_class = false;

    // Driver project data
    let driver_name = "non-driver";
    let driver_version = "0.0.1";
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, None, false);

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(None, 25100u32);

    assert_build_action_run_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_invalid_driver_project_with_partial_wdk_metadata_when_valid_default_values_are_provided_then_wdk_metadata_parse_should_fail()
 {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp\\sample-driver");
    let profile = None;
    let verify_signature = true;
    let sample_class = false;

    // Driver project data
    let cargo_toml_metadata = invalid_driver_cargo_toml();

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_with_custom_toml(&cargo_toml_metadata)
        .expect_default_build_task_steps(None, 25100u32);

    let build_action = initialize_build_action(
        &cwd,
        profile.as_ref(),
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
    assert!(build_action.is_ok());
    let run_result = build_action.expect("Failed to init build action").run();
    assert!(matches!(
        run_result.as_ref().expect_err("expected error"),
        BuildActionError::WdkMetadataParse(TryFromCargoMetadataError::WdkMetadataDeserialization {
            metadata_source: _,
            error_source: _
        })
    ));
}

#[test]
pub fn given_a_driver_project_when_driver_binary_cannot_be_read_then_packaging_should_fail() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let verify_signature = false;
    let sample_class = false;
    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    let cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        true,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(Some(cargo_build_output), 25100u32)
        .expect_read_driver_binary_returning(driver_name, &cwd, 1, |path, _, _| {
            Err(FileError::OpenError(
                path.to_owned(),
                std::io::Error::from_raw_os_error(32),
            ))
        });

    let build_action = initialize_build_action(
        &cwd,
        profile.as_ref(),
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
    assert!(build_action.is_ok());
    let run_result = build_action.expect("Failed to init build action").run();
    assert!(matches!(
        run_result.as_ref().expect_err("expected error"),
        BuildActionError::FileIo(FileError::OpenError(..))
    ));
}
#[test]
pub fn given_a_driver_project_when_build_output_has_no_dll_for_it_then_packaging_should_fail() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let verify_signature = false;
    let sample_class = false;
    // Driver project data
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    // A cdylib artifact whose files do not include the DLL
    let mut cargo_build_output = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let mut artifact_json: serde_json::Value =
        serde_json::from_slice(&cargo_build_output.stdout).expect("valid artifact json");
    artifact_json["filenames"]
        .as_array_mut()
        .expect("filenames array")
        .retain(|path| {
            path.as_str()
                .is_none_or(|path| !path.to_ascii_lowercase().ends_with(".dll"))
        });
    cargo_build_output.stdout = format!("{artifact_json}\n").into_bytes();

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(Some(cargo_build_output), 25100u32);

    let build_action = initialize_build_action(
        &cwd,
        profile.as_ref(),
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
    let run_result = run_build_action(build_action);
    assert!(
        matches!(
            run_result,
            Err(BuildActionError::CannotDetermineDriverBinary(ref package_name))
            if package_name == "sample-kmdf"
        ),
        "Expected CannotDetermineDriverBinary no-dll error, got: {run_result:?}"
    );
}

#[test]
pub fn given_a_driver_project_when_built_for_multiple_targets_then_it_is_packaged_for_each_target()
{
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let verify_signature = false;
    let sample_class = false;
    // Driver project data
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata("KMDF", 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);
    let amd64_artifact = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        Some(&to_target_triple(CpuArchitecture::Amd64)),
        profile,
        true,
    );
    let arm64_artifact = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join("Cargo.toml"),
        Some(&to_target_triple(CpuArchitecture::Arm64)),
        profile,
        true,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(
            Some(combine_cargo_build_outputs(&[
                amd64_artifact,
                arm64_artifact,
            ])),
            25100u32,
        )
        .with_target_dir_for(Some(CpuArchitecture::Amd64))
        .expect_default_package_task_steps(driver_name, CpuArchitecture::Amd64, verify_signature)
        .with_target_dir_for(Some(CpuArchitecture::Arm64))
        .expect_default_package_task_steps(driver_name, CpuArchitecture::Arm64, verify_signature);

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_driver_project_when_build_output_is_unreadable_then_it_fails() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let verify_signature = false;
    let sample_class = false;
    // Driver project data
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_metadata = get_cargo_metadata_wdk_metadata("KMDF", 1, 33);
    let (workspace_member, package) =
        get_cargo_metadata_package(&cwd, driver_name, driver_version, Some(&wdk_metadata), true);

    // Invalid UTF-8 makes reading the build output fail
    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_standalone_driver_project((workspace_member, package))
        .expect_default_build_task_steps(
            Some(Output {
                status: ExitStatus::default(),
                stdout: vec![0xFF, b'\n'],
                stderr: vec![],
            }),
            25100u32,
        );

    let build_action = initialize_build_action(
        &cwd,
        profile.as_ref(),
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
    let result = run_build_action(build_action);
    assert!(
        matches!(result, Err(BuildActionError::CargoBuildOutputParse(_))),
        "Expected CargoBuildOutputParse error, got: {result:?}"
    );
}

#[test]
pub fn given_a_driver_project_when_cargo_metadata_fails_after_the_build_then_it_fails() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let verify_signature = false;
    let sample_class = false;

    let mut test_build_action = TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .expect_default_build_task_steps(None, 25100u32);
    test_build_action
        .mock_metadata_provider
        .expect_get_cargo_metadata_at_path()
        .once()
        .return_once(|_, _, _, _| {
            Err(cargo_metadata::Error::Io(std::io::Error::other(
                "cargo metadata failed",
            )))
        });

    let build_action = initialize_build_action(
        &cwd,
        profile.as_ref(),
        None,
        verify_signature,
        sample_class,
        &test_build_action,
    );
    let result = run_build_action(build_action);
    assert!(
        matches!(result, Err(BuildActionError::CargoMetadata(_))),
        "Expected CargoMetadata error, got: {result:?}"
    );
}
////////////////////////////////////////////////////////////////////////////////
/// Workspace tests
////////////////////////////////////////////////////////////////////////////////
#[test]
pub fn given_a_workspace_with_multiple_driver_and_non_driver_projects_when_default_values_are_provided_then_it_packages_successfully()
 {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = true;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name_1 = "sample-kmdf-1";
    let driver_version_1 = "0.0.1";
    let driver_name_2 = "sample-kmdf-2";
    let driver_version_2 = "0.0.2";
    let non_driver = "non-driver";
    let non_driver_version = "0.0.3";

    // Create artifact outputs for workspace packages
    let artifact_1 = create_cargo_build_output_json(
        driver_name_1,
        driver_version_1,
        &cwd,
        &cwd.join(driver_name_1).join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let artifact_2 = create_cargo_build_output_json(
        driver_name_2,
        driver_version_2,
        &cwd,
        &cwd.join(driver_name_2).join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let artifact_non_driver = create_cargo_build_output_json(
        non_driver,
        non_driver_version,
        &cwd,
        &cwd.join(non_driver).join("Cargo.toml"),
        None,
        profile,
        false,
    );
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member_1, package_1) = get_cargo_metadata_package(
        &cwd.join(driver_name_1),
        driver_name_1,
        driver_version_1,
        Some(&wdk_metadata),
        true,
    );
    let (workspace_member_2, package_2) = get_cargo_metadata_package(
        &cwd.join(driver_name_2),
        driver_name_2,
        driver_version_2,
        Some(&wdk_metadata),
        true,
    );
    let (workspace_member_3, package_3) = get_cargo_metadata_package(
        &cwd.join(non_driver),
        non_driver,
        non_driver_version,
        None,
        false,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_workspace_with_multiple_driver_projects(
            &cwd,
            Some(wdk_metadata),
            vec![
                (workspace_member_1, package_1),
                (workspace_member_2, package_2),
                (workspace_member_3, package_3),
            ],
        )
        .expect_detect_wdk_build_number(25100u32)
        .expect_root_manifest_exists(&cwd, true)
        .expect_cargo_build(
            &cwd,
            Some(combine_cargo_build_outputs(&[
                artifact_1,
                artifact_2,
                artifact_non_driver,
            ])),
        )
        .expect_default_package_task_steps_for_workspace(
            driver_name_1,
            target_arch,
            verify_signature,
        )
        // Second driver project
        .expect_default_package_task_steps_for_workspace(
            driver_name_2,
            target_arch,
            verify_signature,
        );

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_workspace_with_multiple_driver_and_non_driver_projects_when_cwd_is_driver_project_then_it_packages_driver_project_successfully()
 {
    // Input CLI args
    let workspace_root_dir = PathBuf::from("C:\\tmp");
    let cwd = workspace_root_dir.join("sample-kmdf-1");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = true;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name_1 = "sample-kmdf-1";
    let driver_version_1 = "0.0.1";
    let driver_name_2 = "sample-kmdf-2";
    let driver_version_2 = "0.0.2";
    let non_driver = "non-driver";
    let non_driver_version = "0.0.3";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member_1, package_1) = get_cargo_metadata_package(
        &workspace_root_dir.join(driver_name_1),
        driver_name_1,
        driver_version_1,
        Some(&wdk_metadata),
        true,
    );
    let (workspace_member_2, package_2) = get_cargo_metadata_package(
        &workspace_root_dir.join(driver_name_2),
        driver_name_2,
        driver_version_2,
        Some(&wdk_metadata),
        true,
    );
    let (workspace_member_3, package_3) = get_cargo_metadata_package(
        &workspace_root_dir.join(non_driver),
        non_driver,
        non_driver_version,
        None,
        false,
    );

    let expected_certmgr_output = get_certmgr_success_output();

    let cargo_build_output = create_cargo_build_output_json(
        driver_name_1,
        driver_version_1,
        &workspace_root_dir,
        &workspace_root_dir.join(driver_name_1).join("Cargo.toml"),
        None,
        profile,
        true,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class) // Even when cwd is changed to driver project inside the workspace, cargo metadata read
        // is going to be for the whole workspace
        .set_up_workspace_with_multiple_driver_projects(
            &workspace_root_dir,
            Some(wdk_metadata),
            vec![
                (workspace_member_1, package_1),
                (workspace_member_2, package_2),
                (workspace_member_3, package_3),
            ],
        )
        .expect_detect_wdk_build_number(25100u32)
        .expect_root_manifest_exists(&cwd, true)
        .expect_cargo_build(&cwd, Some(cargo_build_output))
        .expect_read_driver_binary(driver_name_1, &workspace_root_dir, target_arch)
        .expect_final_package_dir_created(driver_name_1, &workspace_root_dir, true)
        .expect_inx_file_exists(driver_name_1, &cwd, true)
        .expect_copy_driver_binary_to_package_folder(driver_name_1, &workspace_root_dir, true)
        .expect_copy_pdb_file_to_package_folder(driver_name_1, &workspace_root_dir, true)
        .expect_copy_inx_file_to_package_folder(driver_name_1, &cwd, true, &workspace_root_dir)
        .expect_stampinf(driver_name_1, &workspace_root_dir, target_arch, None)
        .expect_inf2cat(driver_name_1, &workspace_root_dir, target_arch, None)
        .expect_certmgr_exists_check(Some(expected_certmgr_output))
        .expect_makecert(None)
        .expect_signtool_sign_driver_binary_sys_file(driver_name_1, &workspace_root_dir, None)
        .expect_signtool_sign_cat_file(driver_name_1, &workspace_root_dir, None)
        .expect_certmgr_export_cert_from_store(driver_name_1, &workspace_root_dir, None)
        .expect_signtool_verify_driver_binary_sys_file(driver_name_1, &workspace_root_dir, None)
        .expect_signtool_verify_cat_file(driver_name_1, &workspace_root_dir, None)
        .expect_infverif(driver_name_1, &workspace_root_dir, None, None);

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_workspace_with_multiple_driver_and_non_driver_projects_when_verify_signature_is_false_then_it_skips_verify_tasks()
 {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = false;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name_1 = "sample-kmdf-1";
    let driver_version_1 = "0.0.1";
    let driver_name_2 = "sample-kmdf-2";
    let driver_version_2 = "0.0.2";
    let non_driver = "non-driver";
    let non_driver_version = "0.0.3";

    // Create artifact outputs for workspace packages
    let artifact_1 = create_cargo_build_output_json(
        driver_name_1,
        driver_version_1,
        &cwd,
        &cwd.join(driver_name_1).join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let artifact_2 = create_cargo_build_output_json(
        driver_name_2,
        driver_version_2,
        &cwd,
        &cwd.join(driver_name_2).join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let artifact_non_driver = create_cargo_build_output_json(
        non_driver,
        non_driver_version,
        &cwd,
        &cwd.join(non_driver).join("Cargo.toml"),
        None,
        profile,
        false, // NOT a driver - will use "lib" instead of "cdylib"
    );
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member_1, package_1) = get_cargo_metadata_package(
        &cwd.join(driver_name_1),
        driver_name_1,
        driver_version_1,
        Some(&wdk_metadata),
        true,
    );
    let (workspace_member_2, package_2) = get_cargo_metadata_package(
        &cwd.join(driver_name_2),
        driver_name_2,
        driver_version_2,
        Some(&wdk_metadata),
        true,
    );
    let (workspace_member_3, package_3) = get_cargo_metadata_package(
        &cwd.join(non_driver),
        non_driver,
        non_driver_version,
        None,
        false,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_workspace_with_multiple_driver_projects(
            &cwd,
            Some(wdk_metadata),
            vec![
                (workspace_member_1, package_1),
                (workspace_member_2, package_2),
                (workspace_member_3, package_3),
            ],
        )
        .expect_detect_wdk_build_number(25100u32)
        .expect_root_manifest_exists(&cwd, true)
        .expect_cargo_build(
            &cwd,
            Some(combine_cargo_build_outputs(&[
                artifact_1,
                artifact_2,
                artifact_non_driver,
            ])),
        )
        .expect_default_package_task_steps_for_workspace(
            driver_name_1,
            target_arch,
            verify_signature,
        )
        // Second driver project
        .expect_default_package_task_steps_for_workspace(
            driver_name_2,
            target_arch,
            verify_signature,
        );

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_workspace_with_multiple_driver_and_non_driver_projects_when_cwd_is_non_driver_project_then_it_builds_but_skips_packaging()
 {
    // Input CLI args
    let workspace_root_dir = PathBuf::from("C:\\tmp");
    let cwd = workspace_root_dir.join("non-driver");
    let profile = None;
    let verify_signature = true;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name_1 = "sample-kmdf-1";
    let driver_version_1 = "0.0.1";
    let driver_name_2 = "sample-kmdf-2";
    let driver_version_2 = "0.0.2";
    let non_driver = "non-driver";
    let non_driver_version = "0.0.3";
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member_1, package_1) = get_cargo_metadata_package(
        &workspace_root_dir.join(driver_name_1),
        driver_name_1,
        driver_version_1,
        Some(&wdk_metadata),
        true,
    );
    let (workspace_member_2, package_2) = get_cargo_metadata_package(
        &workspace_root_dir.join(driver_name_2),
        driver_name_2,
        driver_version_2,
        Some(&wdk_metadata),
        true,
    );
    let (workspace_member_3, package_3) = get_cargo_metadata_package(
        &workspace_root_dir.join(non_driver),
        non_driver,
        non_driver_version,
        None,
        false,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class) // Even when cwd is changed to driver project inside the workspace, cargo metadata read
        // is going to be for the whole workspace
        .set_up_workspace_with_multiple_driver_projects(
            &workspace_root_dir,
            Some(wdk_metadata),
            vec![
                (workspace_member_1, package_1),
                (workspace_member_2, package_2),
                (workspace_member_3, package_3),
            ],
        )
        .expect_detect_wdk_build_number(25100u32)
        .expect_root_manifest_exists(&cwd, true)
        .expect_cargo_build(&cwd, None);

    assert_build_action_run_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_workspace_with_multiple_distinct_wdk_configurations_at_each_workspace_member_level_when_default_values_are_provided_then_wdk_metadata_parse_should_fail()
 {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let verify_signature = true;
    let sample_class = false;

    // Driver project data
    let driver_type_1 = "KMDF";
    let driver_name_1 = "sample-kmdf-1";
    let driver_type_2 = "UMDF";
    let driver_version_1 = "0.0.1";
    let driver_name_2 = "sample-kmdf-2";
    let driver_version_2 = "0.0.2";
    let wdk_metadata_1 = get_cargo_metadata_wdk_metadata(driver_type_1, 1, 33);
    let wdk_metadata_2 = get_cargo_metadata_wdk_metadata(driver_type_2, 1, 33);
    let (workspace_member_1, package_1) = get_cargo_metadata_package(
        &cwd.join(driver_name_1),
        driver_name_1,
        driver_version_1,
        Some(&wdk_metadata_1),
        true,
    );
    let (workspace_member_2, package_2) = get_cargo_metadata_package(
        &cwd.join(driver_name_2),
        driver_name_2,
        driver_version_2,
        Some(&wdk_metadata_2),
        true,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_workspace_with_multiple_driver_projects(
            &cwd,
            Some(wdk_metadata_1),
            vec![
                (workspace_member_1, package_1),
                (workspace_member_2, package_2),
            ],
        )
        .expect_detect_wdk_build_number(25100u32)
        .expect_root_manifest_exists(&cwd, true)
        .expect_cargo_build(&cwd, None);

    let build_action = initialize_build_action(
        &cwd,
        profile.as_ref(),
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
    assert!(build_action.is_ok());
    let run_result = build_action.expect("Failed to init build action").run();

    assert!(matches!(
        run_result.expect_err("run_result error in test: given_a_workspace_with_multiple_distinct_wdk_configurations_at_each_workspace_member_level_when_default_values_are_provided_then_wdk_metadata_parse_should_fail"),
        BuildActionError::WdkMetadataParse(
            TryFromCargoMetadataError::MultipleWdkConfigurationsDetected {
                wdk_metadata_configurations: _
            }
        )
    ));
}

#[test]
pub fn given_a_workspace_with_multiple_distinct_wdk_configurations_at_root_and_workspace_member_level_when_default_values_are_provided_then_wdk_metadata_parse_should_fail()
 {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let verify_signature = true;
    let sample_class = false;

    // Driver project data
    let driver_type_1 = "KMDF";
    let driver_name_1 = "sample-kmdf-1";
    let driver_type_2 = "UMDF";
    let driver_version_1 = "0.0.1";
    let driver_name_2 = "sample-kmdf-2";
    let driver_version_2 = "0.0.2";
    let wdk_metadata_1 = get_cargo_metadata_wdk_metadata(driver_type_1, 1, 33);
    let wdk_metadata_2 = get_cargo_metadata_wdk_metadata(driver_type_2, 1, 33);
    let (workspace_member_1, package_1) = get_cargo_metadata_package(
        &cwd.join(driver_name_1),
        driver_name_1,
        driver_version_1,
        Some(&wdk_metadata_1),
        true,
    );
    let (workspace_member_2, package_2) = get_cargo_metadata_package(
        &cwd.join(driver_name_2),
        driver_name_2,
        driver_version_2,
        Some(&wdk_metadata_1),
        true,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_workspace_with_multiple_driver_projects(
            &cwd,
            Some(wdk_metadata_2),
            vec![
                (workspace_member_1, package_1),
                (workspace_member_2, package_2),
            ],
        )
        .expect_root_manifest_exists(&cwd, true)
        .expect_detect_wdk_build_number(25100u32)
        .expect_cargo_build(&cwd, None);

    let build_action = initialize_build_action(
        &cwd,
        profile.as_ref(),
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
    assert!(build_action.is_ok());
    let run_result = build_action.expect("Failed to init build action").run();

    assert!(matches!(
        run_result.expect_err("run_result error in test: given_a_workspace_with_multiple_distinct_wdk_configurations_at_root_and_workspace_member_level_when_default_values_are_provided_then_wdk_metadata_parse_should_fail"),
        BuildActionError::WdkMetadataParse(
            TryFromCargoMetadataError::MultipleWdkConfigurationsDetected {
                wdk_metadata_configurations: _
            }
        )
    ));
}

#[test]
pub fn given_a_workspace_only_with_non_driver_projects_when_cwd_is_workspace_root_then_build_should_be_successful()
 {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let verify_signature = true;
    let sample_class = false;

    // Driver project data
    let non_driver = "non-driver";
    let non_driver_version = "0.0.3";
    let (workspace_member_3, package_3) = get_cargo_metadata_package(
        &cwd.join(non_driver),
        non_driver,
        non_driver_version,
        None,
        false,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class) // Even when cwd is changed to driver project inside the workspace, cargo metadata read
        // is going to be for the whole workspace
        .set_up_workspace_with_multiple_driver_projects(
            &cwd,
            None,
            vec![(workspace_member_3, package_3)],
        )
        .expect_root_manifest_exists(&cwd, true)
        .expect_detect_wdk_build_number(25100u32)
        .expect_cargo_build(&cwd, None);

    assert_build_action_run_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_workspace_only_with_non_driver_projects_when_cwd_is_workspace_member_then_build_should_be_successful()
 {
    // Input CLI args
    let workspace_root_dir = PathBuf::from("C:\\tmp");
    let cwd = workspace_root_dir.join("non-driver");
    let profile = None;
    let verify_signature = true;
    let sample_class = false;

    // Driver project data
    let non_driver = "non-driver";
    let non_driver_version = "0.0.3";
    let (workspace_member_3, package_3) = get_cargo_metadata_package(
        &workspace_root_dir.join(non_driver),
        non_driver,
        non_driver_version,
        None,
        false,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class) // Even when cwd is changed to driver project inside the workspace, cargo metadata read
        // is going to be for the whole workspace
        .set_up_workspace_with_multiple_driver_projects(
            &workspace_root_dir,
            None,
            vec![(workspace_member_3, package_3)],
        )
        .expect_root_manifest_exists(&cwd, true)
        .expect_detect_wdk_build_number(25100u32)
        .expect_cargo_build(&cwd, None);

    assert_build_action_run_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_workspace_when_workspace_flag_is_set_then_all_driver_members_are_packaged() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = false;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name_1 = "sample-kmdf-1";
    let driver_version_1 = "0.0.1";
    let driver_name_2 = "sample-kmdf-2";
    let driver_version_2 = "0.0.2";
    let artifact_1 = create_cargo_build_output_json(
        driver_name_1,
        driver_version_1,
        &cwd,
        &cwd.join(driver_name_1).join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let artifact_2 = create_cargo_build_output_json(
        driver_name_2,
        driver_version_2,
        &cwd,
        &cwd.join(driver_name_2).join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member_1, package_1) = get_cargo_metadata_package(
        &cwd.join(driver_name_1),
        driver_name_1,
        driver_version_1,
        Some(&wdk_metadata),
        true,
    );
    let (workspace_member_2, package_2) = get_cargo_metadata_package(
        &cwd.join(driver_name_2),
        driver_name_2,
        driver_version_2,
        Some(&wdk_metadata),
        true,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .with_workspace(true)
        .set_up_workspace_with_multiple_driver_projects(
            &cwd,
            Some(wdk_metadata),
            vec![
                (workspace_member_1, package_1),
                (workspace_member_2, package_2),
            ],
        )
        .expect_detect_wdk_build_number(25100u32)
        .expect_root_manifest_exists(&cwd, true)
        .expect_cargo_build(
            &cwd,
            Some(combine_cargo_build_outputs(&[artifact_1, artifact_2])),
        )
        .expect_default_package_task_steps_for_workspace(
            driver_name_1,
            target_arch,
            verify_signature,
        )
        .expect_default_package_task_steps_for_workspace(
            driver_name_2,
            target_arch,
            verify_signature,
        );

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_workspace_when_one_driver_member_is_selected_with_package_flag_then_only_that_member_is_packaged()
 {
    assert_workspace_with_explicit_package_selection(
        None,
        None,
        &["sample-kmdf-1"],
        &["sample-kmdf-1"],
    );
}

#[test]
pub fn given_a_workspace_when_multiple_driver_members_are_selected_with_package_flag_then_only_those_members_are_packaged()
 {
    assert_workspace_with_explicit_package_selection(
        None,
        None,
        &["sample-kmdf-1", "sample-kmdf-2"],
        &["sample-kmdf-1", "sample-kmdf-2"],
    );
}

#[test]
pub fn given_a_workspace_when_a_non_default_driver_member_is_selected_with_package_flag_then_only_that_member_is_packaged()
 {
    assert_workspace_with_explicit_package_selection(
        None,
        Some("sample-kmdf-1"),
        &["sample-kmdf-2"],
        &["sample-kmdf-2"],
    );
}

#[test]
pub fn given_a_workspace_when_a_driver_member_is_selected_twice_with_package_flag_then_that_member_is_packaged_only_once()
 {
    assert_workspace_with_explicit_package_selection(
        None,
        None,
        &["sample-kmdf-1", "sample-kmdf-1"],
        &["sample-kmdf-1"],
    );
}

#[test]
pub fn given_a_workspace_when_a_sibling_driver_member_is_selected_with_package_flag_from_inside_a_member_then_it_is_packaged()
 {
    assert_workspace_with_explicit_package_selection(
        Some("sample-kmdf-1"),
        Some("sample-kmdf-1"),
        &["sample-kmdf-2"],
        &["sample-kmdf-2"],
    );
}

#[test]
pub fn given_a_workspace_when_a_non_driver_member_is_selected_with_package_flag_then_it_is_built_but_not_packaged()
 {
    assert_workspace_with_explicit_package_selection(None, None, &["non-driver"], &[]);
}

#[test]
pub fn given_a_workspace_when_a_nonexistent_member_is_selected_with_package_flag_then_build_fails_and_packaging_is_skipped()
 {
    let cwd = PathBuf::from("C:\\tmp");

    let mut action = set_up_build_action_with_package_flag(&cwd, &["missing-driver"]);
    action
        .mock_run_command
        .expect_run()
        .withf(|_, args, _, _| {
            args.first() == Some(&StringArg::Plain("build".to_string()))
                && args.windows(2).any(|pair| {
                    pair == [
                        StringArg::Plain("--package".to_string()),
                        StringArg::Plain("missing-driver".to_string()),
                    ]
                })
        })
        .once()
        .returning(|_, args, _, _| {
            Err(CommandError::from_output(
                "cargo",
                &args.iter().map(StringArg::as_str).collect::<Vec<_>>(),
                &Output {
                    status: ExitStatus::from_raw(101),
                    stdout: vec![],
                    stderr: b"error: package ID specification `missing-driver` did not match \
                              any packages"
                        .to_vec(),
                },
            ))
        });

    let build_action = initialize_build_action(&cwd, None, None, false, false, &action);

    assert!(matches!(
        run_build_action(build_action),
        Err(BuildActionError::BuildTask(BuildTaskError::CargoBuild(_)))
    ));
}

fn set_up_build_action_with_package_flag(cwd: &Path, selected: &[&str]) -> TestBuildAction {
    TestBuildAction::new(cwd.to_path_buf(), None, None, false)
        .with_packages(selected)
        .expect_detect_wdk_build_number(25100)
        .expect_root_manifest_exists(cwd, true)
}

fn assert_workspace_with_explicit_package_selection(
    cwd_member: Option<&str>,
    default_member: Option<&str>,
    selected: &[&str],
    expected_packaged_members: &[&str],
) {
    let root = PathBuf::from("C:\\tmp");
    let cwd = cwd_member.map_or_else(|| root.clone(), |member| root.join(member));
    let wdk_metadata = get_cargo_metadata_wdk_metadata("KMDF", 1, 33);
    let mut action = set_up_build_action_with_package_flag(&cwd, selected);
    let mut package_metadata = Vec::new();
    let mut expected_artifacts = Vec::new();

    for (name, metadata) in [
        ("sample-kmdf-1", Some(&wdk_metadata)),
        ("sample-kmdf-2", Some(&wdk_metadata)),
        ("sample-kmdf-3", Some(&wdk_metadata)),
        ("non-driver", None),
    ] {
        let dir = root.join(name);
        let is_cdylib = metadata.is_some();
        let (id, package) = get_cargo_metadata_package(&dir, name, "0.0.1", metadata, is_cdylib);

        if default_member == Some(name) {
            action = action.with_workspace_default_members(vec![id.clone()]);
        }

        package_metadata.push((id, package));
        expected_artifacts.push(create_cargo_build_output_json(
            name,
            "0.0.1",
            &root,
            &dir.join("Cargo.toml"),
            None,
            None,
            is_cdylib,
        ));
    }

    action = action
        .set_up_workspace_with_multiple_driver_projects(&root, Some(wdk_metadata), package_metadata)
        .expect_cargo_build(&cwd, Some(combine_cargo_build_outputs(&expected_artifacts)));

    for member in expected_packaged_members {
        action = action.expect_default_package_task_steps_for_workspace_at(
            &root,
            member,
            CpuArchitecture::Amd64,
            false,
        );
    }

    assert_build_action_run_with_env_is_success(&cwd, None, None, false, false, &action);
}

#[test]
pub fn given_a_workspace_when_both_workspace_and_package_flags_are_set_then_all_driver_members_are_packaged()
 {
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = false;
    let sample_class = false;

    let driver_name_1 = "sample-kmdf-1";
    let driver_name_2 = "sample-kmdf-2";
    let driver_dir_1 = cwd.join(driver_name_1);
    let driver_dir_2 = cwd.join(driver_name_2);
    let wdk_metadata = get_cargo_metadata_wdk_metadata("KMDF", 1, 33);
    let (workspace_member_1, package_1) = get_cargo_metadata_package(
        &driver_dir_1,
        driver_name_1,
        "0.0.1",
        Some(&wdk_metadata),
        true,
    );
    let (workspace_member_2, package_2) = get_cargo_metadata_package(
        &driver_dir_2,
        driver_name_2,
        "0.0.2",
        Some(&wdk_metadata),
        true,
    );
    let artifact_1 = create_cargo_build_output_json(
        driver_name_1,
        "0.0.1",
        &cwd,
        &driver_dir_1.join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let artifact_2 = create_cargo_build_output_json(
        driver_name_2,
        "0.0.2",
        &cwd,
        &driver_dir_2.join("Cargo.toml"),
        None,
        profile,
        true,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .with_workspace(true)
        .with_packages(&[driver_name_1])
        .with_workspace_default_members(vec![workspace_member_1.clone()])
        .set_up_workspace_with_multiple_driver_projects(
            &cwd,
            Some(wdk_metadata),
            vec![
                (workspace_member_1, package_1),
                (workspace_member_2, package_2),
            ],
        )
        .expect_detect_wdk_build_number(25100u32)
        .expect_root_manifest_exists(&cwd, true)
        .expect_cargo_build(
            &cwd,
            Some(combine_cargo_build_outputs(&[artifact_1, artifact_2])),
        )
        .expect_default_package_task_steps_for_workspace(
            driver_name_1,
            target_arch,
            verify_signature,
        )
        .expect_default_package_task_steps_for_workspace(
            driver_name_2,
            target_arch,
            verify_signature,
        );

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_workspace_when_workspace_flag_is_set_from_a_member_then_all_driver_members_are_packaged()
 {
    // Input CLI args
    let workspace_root_dir = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = false;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name_1 = "sample-kmdf-1";
    let driver_version_1 = "0.0.1";
    let driver_name_2 = "sample-kmdf-2";
    let driver_version_2 = "0.0.2";
    let cwd = workspace_root_dir.join(driver_name_1);
    let artifact_1 = create_cargo_build_output_json(
        driver_name_1,
        driver_version_1,
        &workspace_root_dir,
        &workspace_root_dir.join(driver_name_1).join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let artifact_2 = create_cargo_build_output_json(
        driver_name_2,
        driver_version_2,
        &workspace_root_dir,
        &workspace_root_dir.join(driver_name_2).join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member_1, package_1) = get_cargo_metadata_package(
        &workspace_root_dir.join(driver_name_1),
        driver_name_1,
        driver_version_1,
        Some(&wdk_metadata),
        true,
    );
    let (workspace_member_2, package_2) = get_cargo_metadata_package(
        &workspace_root_dir.join(driver_name_2),
        driver_name_2,
        driver_version_2,
        Some(&wdk_metadata),
        true,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .with_workspace(true)
        .set_up_workspace_with_multiple_driver_projects(
            &workspace_root_dir,
            Some(wdk_metadata),
            vec![
                (workspace_member_1, package_1),
                (workspace_member_2, package_2),
            ],
        )
        .expect_detect_wdk_build_number(25100u32)
        .expect_root_manifest_exists(&cwd, true)
        .expect_cargo_build(
            &cwd,
            Some(combine_cargo_build_outputs(&[artifact_1, artifact_2])),
        )
        .expect_default_package_task_steps_for_workspace_at(
            &workspace_root_dir,
            driver_name_1,
            target_arch,
            verify_signature,
        )
        .expect_default_package_task_steps_for_workspace_at(
            &workspace_root_dir,
            driver_name_2,
            target_arch,
            verify_signature,
        );

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_workspace_when_a_cdylib_member_has_no_wdk_metadata_then_it_is_not_packaged() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = false;
    let sample_class = false;

    // Driver project data: `helper-dll` is a selected cdylib member without WDK
    // metadata
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let helper = "helper-dll";
    let helper_version = "0.0.3";
    let driver_artifact = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join(driver_name).join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let helper_artifact = create_cargo_build_output_json(
        helper,
        helper_version,
        &cwd,
        &cwd.join(helper).join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (driver_member, driver_package) = get_cargo_metadata_package(
        &cwd.join(driver_name),
        driver_name,
        driver_version,
        Some(&wdk_metadata),
        true,
    );
    let (helper_member, helper_package) =
        get_cargo_metadata_package(&cwd.join(helper), helper, helper_version, None, true);

    // Only the driver has packaging expectations, so packaging `helper-dll`
    // fails the test
    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_workspace_with_multiple_driver_projects(
            &cwd,
            Some(wdk_metadata),
            vec![
                (driver_member, driver_package),
                (helper_member, helper_package),
            ],
        )
        .expect_detect_wdk_build_number(25100u32)
        .expect_root_manifest_exists(&cwd, true)
        .expect_cargo_build(
            &cwd,
            Some(combine_cargo_build_outputs(&[
                driver_artifact,
                helper_artifact,
            ])),
        )
        .expect_default_package_task_steps_for_workspace(
            driver_name,
            target_arch,
            verify_signature,
        );

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_workspace_when_cargo_build_fails_then_no_driver_is_packaged() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let verify_signature = false;
    let sample_class = false;

    // No metadata or packaging expectations are set, so reading metadata or
    // running any packaging step after the failed build fails the test
    let mut test_build_action = TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .expect_detect_wdk_build_number(25100u32)
        .expect_root_manifest_exists(&cwd, true);
    test_build_action
        .mock_run_command
        .expect_run()
        .withf(|_, args, _, _| args.first() == Some(&StringArg::Plain("build".to_string())))
        .once()
        .returning(|_, _, _, _| {
            Err(CommandError::from_output(
                "cargo",
                &["build"],
                &Output {
                    status: ExitStatus::from_raw(101),
                    stdout: vec![],
                    stderr: vec![],
                },
            ))
        });

    let build_action = initialize_build_action(
        &cwd,
        profile.as_ref(),
        None,
        verify_signature,
        sample_class,
        &test_build_action,
    );
    assert!(matches!(
        run_build_action(build_action),
        Err(BuildActionError::BuildTask(_))
    ));
}

#[test]
pub fn given_a_workspace_when_a_driver_fails_to_package_then_remaining_drivers_are_not_packaged() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = false;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let driver_name_1 = "sample-kmdf-1";
    let driver_version_1 = "0.0.1";
    let driver_name_2 = "sample-kmdf-2";
    let driver_version_2 = "0.0.2";
    let artifact_1 = create_cargo_build_output_json(
        driver_name_1,
        driver_version_1,
        &cwd,
        &cwd.join(driver_name_1).join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let artifact_2 = create_cargo_build_output_json(
        driver_name_2,
        driver_version_2,
        &cwd,
        &cwd.join(driver_name_2).join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (workspace_member_1, package_1) = get_cargo_metadata_package(
        &cwd.join(driver_name_1),
        driver_name_1,
        driver_version_1,
        Some(&wdk_metadata),
        true,
    );
    let (workspace_member_2, package_2) = get_cargo_metadata_package(
        &cwd.join(driver_name_2),
        driver_name_2,
        driver_version_2,
        Some(&wdk_metadata),
        true,
    );
    let failed_stampinf_output = Output {
        status: ExitStatus::from_raw(1),
        stdout: vec![],
        stderr: vec![],
    };

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_workspace_with_multiple_driver_projects(
            &cwd,
            Some(wdk_metadata),
            vec![
                (workspace_member_1, package_1),
                (workspace_member_2, package_2),
            ],
        )
        .expect_detect_wdk_build_number(25100u32)
        .expect_root_manifest_exists(&cwd, true)
        .expect_cargo_build(
            &cwd,
            Some(combine_cargo_build_outputs(&[artifact_1, artifact_2])),
        )
        .expect_read_driver_binary(driver_name_1, &cwd, target_arch)
        .expect_final_package_dir_created(driver_name_1, &cwd, false)
        .expect_inx_file_exists(driver_name_1, &cwd.join(driver_name_1), true)
        .expect_copy_driver_binary_to_package_folder(driver_name_1, &cwd, true)
        .expect_copy_pdb_file_to_package_folder(driver_name_1, &cwd, true)
        .expect_copy_inx_file_to_package_folder(driver_name_1, &cwd.join(driver_name_1), true, &cwd)
        .expect_stampinf(
            driver_name_1,
            &cwd,
            target_arch,
            Some(failed_stampinf_output),
        );

    let build_action = initialize_build_action(
        &cwd,
        profile.as_ref(),
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
    let run_result = run_build_action(build_action);
    assert!(
        matches!(
            run_result,
            Err(BuildActionError::PackageTask(
                PackageTaskError::StampinfCommand(_)
            ))
        ),
        "Expected stampinf error, got: {run_result:?}"
    );
}

#[test]
pub fn given_a_workspace_when_a_wdk_member_is_not_a_cdylib_then_it_is_skipped() {
    // Input CLI args
    let cwd = PathBuf::from("C:\\tmp");
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = false;
    let sample_class = false;

    // Driver project data: `wdk-lib` has WDK metadata but is a lib crate
    let driver_type = "KMDF";
    let driver_name = "sample-kmdf";
    let driver_version = "0.0.1";
    let wdk_lib = "wdk-lib";
    let wdk_lib_version = "0.0.3";
    let driver_artifact = create_cargo_build_output_json(
        driver_name,
        driver_version,
        &cwd,
        &cwd.join(driver_name).join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let wdk_lib_artifact = create_cargo_build_output_json(
        wdk_lib,
        wdk_lib_version,
        &cwd,
        &cwd.join(wdk_lib).join("Cargo.toml"),
        None,
        profile,
        false,
    );
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (driver_member, driver_package) = get_cargo_metadata_package(
        &cwd.join(driver_name),
        driver_name,
        driver_version,
        Some(&wdk_metadata),
        true,
    );
    let (wdk_lib_member, wdk_lib_package) = get_cargo_metadata_package(
        &cwd.join(wdk_lib),
        wdk_lib,
        wdk_lib_version,
        Some(&wdk_metadata),
        false,
    );

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .set_up_workspace_with_multiple_driver_projects(
            &cwd,
            Some(wdk_metadata),
            vec![
                (driver_member, driver_package),
                (wdk_lib_member, wdk_lib_package),
            ],
        )
        .expect_detect_wdk_build_number(25100u32)
        .expect_root_manifest_exists(&cwd, true)
        .expect_cargo_build(
            &cwd,
            Some(combine_cargo_build_outputs(&[
                wdk_lib_artifact,
                driver_artifact,
            ])),
        )
        .expect_default_package_task_steps_for_workspace(
            driver_name,
            target_arch,
            verify_signature,
        );

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_workspace_member_depending_on_a_driver_member_when_cwd_is_that_member_then_the_dependency_is_not_packaged()
 {
    // Input CLI args
    let workspace_root_dir = PathBuf::from("C:\\tmp");
    let client = "client";
    let cwd = workspace_root_dir.join(client);
    let profile = None;
    let verify_signature = false;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let wdk_dep = "wdk-dep";
    let wdk_dep_version = "0.0.1";
    let client_version = "0.0.2";
    let wdk_dep_artifact = create_cargo_build_output_json(
        wdk_dep,
        wdk_dep_version,
        &workspace_root_dir,
        &workspace_root_dir.join(wdk_dep).join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let client_artifact = create_cargo_build_output_json(
        client,
        client_version,
        &workspace_root_dir,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        false,
    );
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (wdk_dep_member, wdk_dep_package) = get_cargo_metadata_package(
        &workspace_root_dir.join(wdk_dep),
        wdk_dep,
        wdk_dep_version,
        Some(&wdk_metadata),
        true,
    );
    let (client_member, client_package) =
        get_cargo_metadata_package(&cwd, client, client_version, None, false);

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .with_workspace_default_members(vec![client_member.clone()])
        .set_up_workspace_with_multiple_driver_projects(
            &workspace_root_dir,
            Some(wdk_metadata),
            vec![
                (wdk_dep_member, wdk_dep_package),
                (client_member, client_package),
            ],
        )
        .expect_detect_wdk_build_number(25100u32)
        .expect_root_manifest_exists(&cwd, true)
        .expect_cargo_build(
            &cwd,
            Some(combine_cargo_build_outputs(&[
                wdk_dep_artifact,
                client_artifact,
            ])),
        );

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

#[test]
pub fn given_a_workspace_member_depending_on_a_driver_member_when_workspace_flag_is_set_then_the_driver_member_is_packaged()
 {
    // Input CLI args
    let workspace_root_dir = PathBuf::from("C:\\tmp");
    let client = "client";
    let cwd = workspace_root_dir.join(client);
    let profile = None;
    let target_arch = CpuArchitecture::Amd64;
    let verify_signature = false;
    let sample_class = false;

    // Driver project data
    let driver_type = "KMDF";
    let wdk_dep = "wdk-dep";
    let wdk_dep_version = "0.0.1";
    let client_version = "0.0.2";
    let wdk_dep_artifact = create_cargo_build_output_json(
        wdk_dep,
        wdk_dep_version,
        &workspace_root_dir,
        &workspace_root_dir.join(wdk_dep).join("Cargo.toml"),
        None,
        profile,
        true,
    );
    let client_artifact = create_cargo_build_output_json(
        client,
        client_version,
        &workspace_root_dir,
        &cwd.join("Cargo.toml"),
        None,
        profile,
        false,
    );
    let wdk_metadata = get_cargo_metadata_wdk_metadata(driver_type, 1, 33);
    let (wdk_dep_member, wdk_dep_package) = get_cargo_metadata_package(
        &workspace_root_dir.join(wdk_dep),
        wdk_dep,
        wdk_dep_version,
        Some(&wdk_metadata),
        true,
    );
    let (client_member, client_package) =
        get_cargo_metadata_package(&cwd, client, client_version, None, false);

    let test_build_action = &TestBuildAction::new(cwd.clone(), profile, None, sample_class)
        .with_workspace(true)
        .with_workspace_default_members(vec![client_member.clone()])
        .set_up_workspace_with_multiple_driver_projects(
            &workspace_root_dir,
            Some(wdk_metadata),
            vec![
                (wdk_dep_member, wdk_dep_package),
                (client_member, client_package),
            ],
        )
        .expect_detect_wdk_build_number(25100u32)
        .expect_root_manifest_exists(&cwd, true)
        .expect_cargo_build(
            &cwd,
            Some(combine_cargo_build_outputs(&[
                wdk_dep_artifact,
                client_artifact,
            ])),
        )
        .expect_default_package_task_steps_for_workspace_at(
            &workspace_root_dir,
            wdk_dep,
            target_arch,
            verify_signature,
        );

    assert_build_action_run_with_env_is_success(
        &cwd,
        profile,
        None,
        verify_signature,
        sample_class,
        test_build_action,
    );
}

////////////////////////////////////////////////////////////////////////////////
/// Metadata error tests
////////////////////////////////////////////////////////////////////////////////
#[test]
fn given_a_metadata_io_error_when_getting_metadata_then_cargo_metadata_error_is_preserved() {
    let cwd = PathBuf::from(r"C:\tmp");
    let mut test_build_action = TestBuildAction::new(cwd.clone(), None, None, false);
    test_build_action
        .mock_metadata_provider
        .expect_get_cargo_metadata_at_path()
        .once()
        .return_once(|_, _, _, _| {
            Err(cargo_metadata::Error::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "selected Cargo executable is missing",
            )))
        });
    let action =
        initialize_build_action(&cwd, None, None, false, false, &test_build_action).unwrap();

    let error = action.get_cargo_metadata(&cwd).unwrap_err();

    let BuildActionError::CargoMetadata(ref source) = error else {
        panic!("expected CargoMetadata error, got: {error:?}");
    };
    assert!(matches!(
        source.downcast_ref::<cargo_metadata::Error>(),
        Some(cargo_metadata::Error::Io(io_error)) if io_error.kind() == std::io::ErrorKind::NotFound
    ));
    assert_eq!(
        error.to_string(),
        "Failed to read Cargo metadata for the project/workspace"
    );
    assert!(
        format!("{:#}", anyhow::Error::new(error)).contains("selected Cargo executable is missing")
    );
}

fn assert_build_action_run_is_success(
    cwd: &PathBuf,
    profile: Option<Profile>,
    target_arch: Option<CpuArchitecture>,
    verify_signature: bool,
    sample_class: bool,
    test_build_action: &TestBuildAction,
) {
    let build_action = initialize_build_action(
        cwd,
        profile.as_ref(),
        target_arch,
        verify_signature,
        sample_class,
        test_build_action,
    );
    assert!(build_action.is_ok());
    let run_result = build_action.expect("Failed to init build action").run();
    assert!(
        run_result.is_ok(),
        "build action failed unexpectedly: {run_result:?}"
    );
}

/// Builds the minimal bytes of a PE image for `machine`: the `MZ` signature,
/// `e_lfanew` = 0x80, the `PE\0\0` signature and `Machine`.
fn pe_image(machine: u16) -> Vec<u8> {
    let mut data = vec![0; 0x86];
    data[..2].copy_from_slice(b"MZ");
    data[0x3C..0x40].copy_from_slice(&0x80_u32.to_le_bytes());
    data[0x80..0x84].copy_from_slice(b"PE\0\0");
    data[0x84..0x86].copy_from_slice(&machine.to_le_bytes());
    data
}

/// Returns a mock implementation of `Fs::seek_read_exact` that serves reads
/// from the contents of `file`, failing with `UnexpectedEof` like a real file
/// when a read goes past its end.
fn seek_read_exact(
    file: Vec<u8>,
) -> impl Fn(&Path, &mut [u8], u64) -> Result<(), FileError> + Send + 'static {
    move |path, buf, offset| {
        let bytes = usize::try_from(offset)
            .ok()
            .and_then(|start| file.get(start..start.checked_add(buf.len())?));
        bytes.map_or_else(
            || {
                Err(FileError::ReadError(
                    path.to_owned(),
                    std::io::ErrorKind::UnexpectedEof.into(),
                ))
            },
            |bytes| {
                buf.copy_from_slice(bytes);
                Ok(())
            },
        )
    }
}

fn initialize_build_action<'a>(
    cwd: &'a PathBuf,
    profile: Option<&'a Profile>,
    target_arch: Option<CpuArchitecture>,
    verify_signature: bool,
    sample_class: bool,
    test_build_action: &'a TestBuildAction,
) -> Result<BuildAction<'a>, anyhow::Error> {
    let sign_mode = match &test_build_action.sign_mode {
        SignMode::Off => SignMode::Off,
        SignMode::Test { signtool_args, .. } => SignMode::Test {
            verify_signature,
            signtool_args: signtool_args.clone(),
        },
    };
    BuildAction::new(
        &BuildActionParams {
            working_dir: cwd,
            profile,
            target_arch,
            sign_mode,
            inf2cat_args: None,
            stampinf_args: None,
            infverif_args: None,
            is_sample_class: sample_class,
            locked: test_build_action.locked,
            workspace: test_build_action.workspace,
            packages: &test_build_action.packages,
            target_platform: TargetPlatform::Universal,
            features: &test_build_action.features,
            verbosity_level: clap_verbosity_flag::Verbosity::new(1, 0),
        },
        test_build_action.mock_wdk_build_provider(),
        test_build_action.mock_run_command(),
        test_build_action.mock_fs_provider(),
        test_build_action.mock_metadata_provider(),
    )
}

fn get_certmgr_success_output() -> Output {
    Output {
        status: ExitStatus::default(),
        stdout: r"==============No Certificates ==========
                            ==============No CTLs ==========
                            ==============No CRLs ==========
                            ==============================================
                            CertMgr Succeeded"
            .as_bytes()
            .to_vec(),
        stderr: vec![],
    }
}

fn assert_build_action_run_with_env_is_success(
    cwd: &PathBuf,
    profile: Option<Profile>,
    target_arch: Option<CpuArchitecture>,
    verify_signature: bool,
    sample_class: bool,
    test_build_action: &TestBuildAction,
) {
    let build_action = initialize_build_action(
        cwd,
        profile.as_ref(),
        target_arch,
        verify_signature,
        sample_class,
        test_build_action,
    );
    assert!(build_action.is_ok());
    let run_result = run_build_action(build_action);
    assert!(
        run_result.is_ok(),
        "build action with env failed unexpectedly: {run_result:?}"
    );
}

fn run_build_action(
    build_action: Result<BuildAction<'_>, anyhow::Error>,
) -> Result<(), BuildActionError> {
    let build_action = build_action.expect("Failed to init build action");
    crate::test_utils::with_env::<&str, &str, _, _>(&[], || build_action.run())
}

/// Helper functions
////////////////////////////////////////////////////////////////////////////////
struct TestBuildAction {
    cwd: PathBuf,
    profile: Option<Profile>,
    target_arch: Option<CpuArchitecture>,
    sample_class: bool,
    sign_mode: SignMode,
    locked: bool,
    workspace: bool,
    packages: Vec<String>,
    features: Features,
    workspace_default_members: Option<Vec<TestMetadataWorkspaceMemberId>>,

    cargo_metadata: Option<CargoMetadata>,
    // mocks
    mock_run_command: CommandExec,
    mock_wdk_build_provider: WdkBuild,
    mock_fs_provider: Fs,
    mock_metadata_provider: MetadataProvider,
}

impl TestBuildAction {
    fn new(
        cwd: PathBuf,
        profile: Option<Profile>,
        target_arch: Option<CpuArchitecture>,
        sample_class: bool,
    ) -> Self {
        let mock_run_command = CommandExec::default();
        let mock_wdk_build_provider = WdkBuild::default();
        let mock_fs_provider = Fs::default();
        let mock_metadata_provider = MetadataProvider::default();

        Self {
            cwd,
            profile,
            target_arch,
            sample_class,
            sign_mode: SignMode::Test {
                verify_signature: false,
                signtool_args: None,
            },
            locked: false,
            workspace: false,
            packages: Vec::new(),
            features: Features::default(),
            workspace_default_members: None,
            mock_run_command,
            mock_wdk_build_provider,
            mock_fs_provider,
            mock_metadata_provider,
            cargo_metadata: None,
        }
    }

    fn with_sign_mode(mut self, sign_mode: SignMode) -> Self {
        self.sign_mode = sign_mode;
        self
    }

    fn with_locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    fn with_packages(mut self, packages: &[&str]) -> Self {
        self.packages = packages.iter().map(ToString::to_string).collect();
        self
    }

    fn with_workspace(mut self, workspace: bool) -> Self {
        self.workspace = workspace;
        self
    }

    fn with_workspace_default_members(
        mut self,
        workspace_default_members: Vec<TestMetadataWorkspaceMemberId>,
    ) -> Self {
        self.workspace_default_members = Some(workspace_default_members);
        self
    }

    fn with_target_dir_for(mut self, target_arch: Option<CpuArchitecture>) -> Self {
        self.target_arch = target_arch;
        self
    }

    fn set_up_standalone_driver_project(
        mut self,
        package_metadata: (TestMetadataWorkspaceMemberId, TestMetadataPackage),
    ) -> Self {
        let cargo_toml_metadata = get_cargo_metadata(
            &self.cwd,
            vec![package_metadata.1],
            &[package_metadata.0],
            None,
            None,
        );
        let cargo_toml_metadata =
            serde_json::from_str::<cargo_metadata::Metadata>(&cargo_toml_metadata)
                .expect("Failed to parse cargo metadata in set_up_standalone_driver_project");
        let cargo_toml_metadata_clone = cargo_toml_metadata.clone();
        let expected_options: Vec<String> = if self.locked {
            vec!["--locked".to_string()]
        } else {
            vec![]
        };
        let expected_features = self.features.clone();
        let expected_cargo = std::env::var_os("CARGO").expect("run tests through cargo test");
        self.mock_metadata_provider
            .expect_get_cargo_metadata_at_path()
            .withf(move |cargo, _working_dir, other_options, features| {
                cargo == Path::new(&expected_cargo)
                    && *other_options == expected_options
                    && *features == expected_features
            })
            .once()
            .returning(move |_, _, _, _| Ok(cargo_toml_metadata_clone.clone()));
        self.cargo_metadata = Some(cargo_toml_metadata);
        self
    }

    fn set_up_workspace_with_multiple_driver_projects(
        mut self,
        workspace_root_dir: &Path,
        workspace_additional_metadata: Option<TestWdkMetadata>,
        package_metadata_list: Vec<(TestMetadataWorkspaceMemberId, TestMetadataPackage)>,
    ) -> Self {
        let (workspace_members, packages): (Vec<_>, Vec<_>) =
            package_metadata_list.into_iter().unzip();
        let cargo_toml_metadata = get_cargo_metadata(
            workspace_root_dir,
            packages,
            &workspace_members,
            self.workspace_default_members.as_deref(),
            workspace_additional_metadata,
        );
        let cargo_toml_metadata = serde_json::from_str::<cargo_metadata::Metadata>(
            &cargo_toml_metadata,
        )
        .expect("Failed to parse cargo metadata in set_up_workspace_with_multiple_driver_projects");
        let cargo_toml_metadata_clone = cargo_toml_metadata.clone();
        let expected_options: Vec<String> = if self.locked {
            vec!["--locked".to_string()]
        } else {
            vec![]
        };
        let expected_features = self.features.clone();
        let expected_cargo = std::env::var_os("CARGO").expect("run tests through cargo test");
        self.mock_metadata_provider
            .expect_get_cargo_metadata_at_path()
            .withf(move |cargo, _working_dir, other_options, features| {
                cargo == Path::new(&expected_cargo)
                    && *other_options == expected_options
                    && *features == expected_features
            })
            .once()
            .returning(move |_, _, _, _| Ok(cargo_toml_metadata_clone.clone()));
        self.cargo_metadata = Some(cargo_toml_metadata);
        self
    }

    fn set_up_with_custom_toml(mut self, cargo_toml_metadata: &str) -> Self {
        let cargo_toml_metadata =
            serde_json::from_str::<cargo_metadata::Metadata>(cargo_toml_metadata)
                .expect("Failed to parse cargo metadata in set_up_with_custom_toml");
        let cargo_toml_metadata_clone = cargo_toml_metadata.clone();
        let expected_options: Vec<String> = if self.locked {
            vec!["--locked".to_string()]
        } else {
            vec![]
        };
        let expected_features = self.features.clone();
        let expected_cargo = std::env::var_os("CARGO").expect("run tests through cargo test");
        self.mock_metadata_provider
            .expect_get_cargo_metadata_at_path()
            .withf(move |cargo, _working_dir, other_options, features| {
                cargo == Path::new(&expected_cargo)
                    && *other_options == expected_options
                    && *features == expected_features
            })
            .once()
            .returning(move |_, _, _, _| Ok(cargo_toml_metadata_clone.clone()));
        self.cargo_metadata = Some(cargo_toml_metadata);
        self
    }

    fn setup_target_dir(&self, dir_path: &Path) -> PathBuf {
        let mut base = dir_path.join("target");
        let profile_dir_name = match self.profile {
            Some(Profile::Release) => "release",
            _ => "debug",
        };
        if let Some(target_arch) = self.target_arch {
            let triple = to_target_triple(target_arch);
            base = base.join(triple);
        }
        base.join(profile_dir_name)
    }
}

// Presence of method ensures specific mock expectation is set
// Dir argument in any method means to operate on the relevant dir
// Output argument in any method means to override return output from default
// is_success boolean means success result of copy operation
// does_exist boolean means existence of the file or dir
// is_created boolean means whether the dir was created or not
impl TestBuildAction {
    fn expect_default_build_task_steps(
        self,
        cargo_build_output: Option<Output>,
        wdk_build_number: u32,
    ) -> Self {
        let cwd = self.cwd.clone();
        self.expect_detect_wdk_build_number(wdk_build_number)
            .expect_root_manifest_exists(&cwd, true)
            .expect_cargo_build(&cwd, cargo_build_output)
    }

    fn expect_default_package_task_steps(
        self,
        driver_name: &str,
        target_arch: CpuArchitecture,
        verify_signature: bool,
    ) -> Self {
        let cwd = self.cwd.clone();
        self.expect_package_task_steps_without_infverif(driver_name, target_arch, verify_signature)
            .expect_infverif(driver_name, &cwd, None, None)
    }

    fn expect_package_task_steps_without_infverif(
        self,
        driver_name: &str,
        target_arch: CpuArchitecture,
        verify_signature: bool,
    ) -> Self {
        let cwd = self.cwd.clone();
        let expected_certmgr_output = get_certmgr_success_output();
        let expectations = self
            .expect_read_driver_binary(driver_name, &cwd, target_arch)
            .expect_final_package_dir_created(driver_name, &cwd, false)
            .expect_inx_file_exists(driver_name, &cwd, true)
            .expect_copy_driver_binary_to_package_folder(driver_name, &cwd, true)
            .expect_copy_pdb_file_to_package_folder(driver_name, &cwd, true)
            .expect_copy_inx_file_to_package_folder(driver_name, &cwd, true, &cwd)
            .expect_stampinf(driver_name, &cwd, target_arch, None)
            .expect_inf2cat(driver_name, &cwd, target_arch, None)
            .expect_certmgr_exists_check(Some(expected_certmgr_output))
            .expect_makecert(None)
            .expect_signtool_sign_driver_binary_sys_file(driver_name, &cwd, None)
            .expect_signtool_sign_cat_file(driver_name, &cwd, None)
            .expect_certmgr_export_cert_from_store(driver_name, &cwd, None);
        if !verify_signature {
            return expectations;
        }
        expectations
            .expect_signtool_verify_driver_binary_sys_file(driver_name, &cwd, None)
            .expect_signtool_verify_cat_file(driver_name, &cwd, None)
    }

    /// Sets up package-task expectations for `SignMode::Off`: stampinf,
    /// inf2cat, and infverif are still expected, but all certificate
    /// generation, signing, and signature-verification steps are skipped.
    fn expect_package_task_steps_with_sign_mode_off(
        self,
        driver_name: &str,
        target_arch: CpuArchitecture,
    ) -> Self {
        let cwd = self.cwd.clone();
        self.expect_read_driver_binary(driver_name, &cwd, target_arch)
            .expect_final_package_dir_created(driver_name, &cwd, false)
            .expect_inx_file_exists(driver_name, &cwd, true)
            .expect_copy_driver_binary_to_package_folder(driver_name, &cwd, true)
            .expect_copy_pdb_file_to_package_folder(driver_name, &cwd, true)
            .expect_copy_inx_file_to_package_folder(driver_name, &cwd, true, &cwd)
            .expect_stampinf(driver_name, &cwd, target_arch, None)
            .expect_inf2cat(driver_name, &cwd, target_arch, None)
            .expect_infverif(driver_name, &cwd, None, None)
    }

    fn expect_default_package_task_steps_for_workspace(
        self,
        driver_name: &str,
        target_arch: CpuArchitecture,
        verify_signature: bool,
    ) -> Self {
        let workspace_root_dir = self.cwd.clone();
        self.expect_default_package_task_steps_for_workspace_at(
            &workspace_root_dir,
            driver_name,
            target_arch,
            verify_signature,
        )
    }

    fn expect_default_package_task_steps_for_workspace_at(
        self,
        workspace_root_dir: &Path,
        driver_name: &str,
        target_arch: CpuArchitecture,
        verify_signature: bool,
    ) -> Self {
        let cwd = workspace_root_dir;
        let expected_certmgr_output = get_certmgr_success_output();
        let expectations = self
            .expect_read_driver_binary(driver_name, cwd, target_arch)
            .expect_final_package_dir_created(driver_name, cwd, false)
            .expect_inx_file_exists(driver_name, &cwd.join(driver_name), true)
            .expect_copy_driver_binary_to_package_folder(driver_name, cwd, true)
            .expect_copy_pdb_file_to_package_folder(driver_name, cwd, true)
            .expect_copy_inx_file_to_package_folder(driver_name, &cwd.join(driver_name), true, cwd)
            .expect_stampinf(driver_name, cwd, target_arch, None)
            .expect_inf2cat(driver_name, cwd, target_arch, None)
            .expect_certmgr_exists_check(Some(expected_certmgr_output))
            .expect_makecert(None)
            .expect_signtool_sign_driver_binary_sys_file(driver_name, cwd, None)
            .expect_signtool_sign_cat_file(driver_name, cwd, None)
            .expect_certmgr_export_cert_from_store(driver_name, cwd, None)
            .expect_infverif(driver_name, cwd, None, None);
        if !verify_signature {
            return expectations;
        }
        expectations
            .expect_signtool_verify_driver_binary_sys_file(driver_name, cwd, None)
            .expect_signtool_verify_cat_file(driver_name, cwd, None)
    }

    fn expect_root_manifest_exists(mut self, root_dir: &Path, does_exist: bool) -> Self {
        self.mock_fs_provider
            .expect_exists()
            .with(eq(root_dir.join("Cargo.toml")))
            .once()
            .returning(move |_| does_exist);
        self
    }

    fn expect_final_package_dir_created(
        mut self,
        driver_name: &str,
        cwd: &Path,
        removes_existing: bool,
    ) -> Self {
        let expected_driver_name_underscored = driver_name.replace('-', "_");
        let expected_target_dir = self.setup_target_dir(cwd);
        let expected_package_dir =
            expected_target_dir.join(format!("{expected_driver_name_underscored}_package"));

        // `run()` checks existence, removes any stale dir, then creates a fresh
        // one. The Sequence asserts this exists -> remove -> create ordering,
        // not just the per-method call counts.
        let mut seq = Sequence::new();
        self.mock_fs_provider
            .expect_exists()
            .with(eq(expected_package_dir.clone()))
            .once()
            .in_sequence(&mut seq)
            .returning(move |_| removes_existing);
        if removes_existing {
            self.mock_fs_provider
                .expect_remove_dir_all()
                .with(eq(expected_package_dir.clone()))
                .once()
                .in_sequence(&mut seq)
                .returning(move |_| Ok(()));
        }
        self.mock_fs_provider
            .expect_create_dir()
            .with(eq(expected_package_dir))
            .once()
            .in_sequence(&mut seq)
            .returning(move |_| Ok(()));
        self
    }

    fn expect_cargo_build(mut self, cwd: &Path, override_output: Option<Output>) -> Self {
        let manifest_path = cwd
            .join("Cargo.toml")
            .to_string_lossy()
            .trim_start_matches("\\\\?\\")
            .to_string();
        let target_triple = self.target_arch.map(to_target_triple);
        let mut expected_args = vec![
            "build",
            "--message-format=json-render-diagnostics",
            "--manifest-path",
            &manifest_path,
        ];
        if self.workspace {
            expected_args.push("--workspace");
        }
        for package in &self.packages {
            expected_args.push("--package");
            expected_args.push(package);
        }

        let profile_str = self.profile.as_ref().map(ToString::to_string);
        if let Some(profile) = &profile_str {
            expected_args.extend(["--profile", profile]);
        }

        if let Some(target) = &target_triple {
            expected_args.extend(["--target", target]);
        }
        if self.locked {
            expected_args.push("--locked");
        }
        expected_args.push("-v");
        let expected_cargo_build_args: Vec<StringArg> = expected_args
            .into_iter()
            .map(|arg| StringArg::Plain(arg.to_string()))
            .collect();
        let expected_output = override_output.unwrap_or_else(|| Output {
            status: ExitStatus::default(),
            stdout: vec![],
            stderr: vec![],
        });
        let expected_cargo = std::env::var_os("CARGO").expect("run tests through cargo test");
        let expected_working_dir = cwd.to_path_buf();
        self.mock_run_command
            .expect_run()
            .withf(move |command, args, _env, working_dir| {
                command.as_ref() == Path::new(&expected_cargo)
                    && *working_dir == Some(expected_working_dir.as_path())
                    && args == expected_cargo_build_args
            })
            .once()
            .returning(move |_, _, _, _| Ok(expected_output.clone()));
        self
    }

    fn expect_read_driver_binary(
        self,
        driver_name: &str,
        cwd: &Path,
        built_arch: CpuArchitecture,
    ) -> Self {
        let machine = match built_arch {
            CpuArchitecture::Amd64 => PE_FILE_MACHINE_AMD64,
            CpuArchitecture::Arm64 => PE_FILE_MACHINE_ARM64,
        };
        self.expect_read_driver_binary_returning(
            driver_name,
            cwd,
            2,
            seek_read_exact(pe_image(machine)),
        )
    }

    fn expect_read_driver_binary_returning(
        mut self,
        driver_name: &str,
        cwd: &Path,
        times: usize,
        result: impl Fn(&Path, &mut [u8], u64) -> Result<(), FileError> + Send + 'static,
    ) -> Self {
        let expected_driver_binary = self
            .setup_target_dir(cwd)
            .join(format!("{}.dll", driver_name.replace('-', "_")));
        self.mock_fs_provider
            .expect_seek_read_exact()
            .withf(move |path, _, _| path == expected_driver_binary)
            .times(times)
            .returning(result);
        self
    }

    fn expect_inx_file_exists(
        mut self,
        driver_name: &str,
        driver_dir: &Path,
        does_exist: bool,
    ) -> Self {
        let expected_driver_name_underscored = driver_name.replace('-', "_");
        let expected_inx_file_path =
            driver_dir.join(format!("{expected_driver_name_underscored}.inx"));
        self.mock_fs_provider
            .expect_exists()
            .with(eq(expected_inx_file_path))
            .once()
            .returning(move |_| does_exist);
        self
    }

    fn expect_copy_driver_binary_to_package_folder(
        mut self,
        driver_name: &str,
        driver_dir: &Path,
        is_success: bool,
    ) -> Self {
        let expected_driver_name_underscored = driver_name.replace('-', "_");
        let expected_target_dir = self.setup_target_dir(driver_dir);
        let expected_final_package_dir_path =
            expected_target_dir.join(format!("{expected_driver_name_underscored}_package"));
        let mock_non_zero_bytes_copied_size = 1000u64;

        let expected_src_driver_binary_path =
            expected_target_dir.join(format!("{expected_driver_name_underscored}.dll"));
        let expected_dest_driver_binary_path =
            expected_final_package_dir_path.join(format!("{expected_driver_name_underscored}.sys"));
        self.mock_fs_provider
            .expect_copy()
            .with(
                eq(expected_src_driver_binary_path.clone()),
                eq(expected_dest_driver_binary_path.clone()),
            )
            .once()
            .returning(move |_, _| {
                if is_success {
                    Ok(mock_non_zero_bytes_copied_size)
                } else {
                    Err(FileError::CopyError(
                        expected_src_driver_binary_path.clone(),
                        expected_dest_driver_binary_path.clone(),
                        std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "copy error"),
                    ))
                }
            });
        self
    }

    fn expect_copy_pdb_file_to_package_folder(
        mut self,
        driver_name: &str,
        driver_dir: &Path,
        is_success: bool,
    ) -> Self {
        let expected_driver_name_underscored = driver_name.replace('-', "_");
        let expected_target_dir = self.setup_target_dir(driver_dir);
        let expected_final_package_dir_path =
            expected_target_dir.join(format!("{expected_driver_name_underscored}_package"));
        let mock_non_zero_bytes_copied_size = 1000u64;

        // copy pdb file to package directory
        let expected_src_driver_pdb_path =
            expected_target_dir.join(format!("{expected_driver_name_underscored}.pdb"));
        let expected_dest_driver_pdb_path =
            expected_final_package_dir_path.join(format!("{expected_driver_name_underscored}.pdb"));
        self.mock_fs_provider
            .expect_copy()
            .with(
                eq(expected_src_driver_pdb_path.clone()),
                eq(expected_dest_driver_pdb_path.clone()),
            )
            .once()
            .returning(move |_, _| {
                if is_success {
                    Ok(mock_non_zero_bytes_copied_size)
                } else {
                    Err(FileError::CopyError(
                        expected_src_driver_pdb_path.clone(),
                        expected_dest_driver_pdb_path.clone(),
                        std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "copy error"),
                    ))
                }
            });
        self
    }

    fn expect_copy_inx_file_to_package_folder(
        mut self,
        driver_name: &str,
        driver_dir: &Path,
        is_success: bool,
        workspace_root_dir: &Path,
    ) -> Self {
        let expected_driver_name_underscored = driver_name.replace('-', "_");
        let expected_target_dir = self.setup_target_dir(workspace_root_dir);
        let expected_final_package_dir_path =
            expected_target_dir.join(format!("{expected_driver_name_underscored}_package"));
        let mock_non_zero_bytes_copied_size = 1000u64;

        // copy inx file to package directory
        let expected_src_driver_inx_path =
            driver_dir.join(format!("{expected_driver_name_underscored}.inx"));
        let expected_dest_driver_inf_path =
            expected_final_package_dir_path.join(format!("{expected_driver_name_underscored}.inf"));
        self.mock_fs_provider
            .expect_copy()
            .with(
                eq(expected_src_driver_inx_path.clone()),
                eq(expected_dest_driver_inf_path.clone()),
            )
            .once()
            .returning(move |_, _| {
                if is_success {
                    Ok(mock_non_zero_bytes_copied_size)
                } else {
                    Err(FileError::CopyError(
                        expected_src_driver_inx_path.clone(),
                        expected_dest_driver_inf_path.clone(),
                        std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "copy error"),
                    ))
                }
            });
        self
    }

    fn expect_stampinf(
        mut self,
        driver_name: &str,
        driver_dir: &Path,
        target_arch: CpuArchitecture,
        override_output: Option<Output>,
    ) -> Self {
        // Run stampinf command
        let expected_driver_name_underscored = driver_name.replace('-', "_");
        let expected_target_dir = self.setup_target_dir(driver_dir);
        let expected_final_package_dir_path =
            expected_target_dir.join(format!("{expected_driver_name_underscored}_package"));
        let expected_dest_driver_inf_path =
            expected_final_package_dir_path.join(format!("{expected_driver_name_underscored}.inf"));

        let expected_stampinf_command: &'static str = "stampinf";
        let wdk_metadata = Wdk::try_from(
            self.cargo_metadata
                .as_ref()
                .expect("cargo metadata must be available"),
        )
        .expect("Wdk metadata must be available");

        if let DriverConfig::Kmdf(kmdf_config) = wdk_metadata.driver_model {
            let expected_cat_file_name = format!("{expected_driver_name_underscored}.cat");
            let expected_stampinf_args: Vec<StringArg> = [
                "-f",
                &expected_dest_driver_inf_path.to_string_lossy(),
                "-d",
                "*",
                "-a",
                &target_arch.to_string(),
                "-c",
                &expected_cat_file_name,
                "-v",
                "*",
                "-k",
                &format!(
                    "{}.{}",
                    kmdf_config.kmdf_version_major, kmdf_config.target_kmdf_version_minor
                ),
            ]
            .into_iter()
            .map(|s| StringArg::Plain(s.to_string()))
            .collect();

            self.mock_run_command
                .expect_run()
                .withf(
                    move |command: &dyn AsRef<Path>,
                          args: &[StringArg],
                          _env_vars: &Option<&HashMap<&str, &str>>,
                          _working_dir: &Option<&Path>|
                          -> bool {
                        let command = command.as_ref();
                        println!("command: {command:?}, args: {args:?}");
                        println!(
                            "expected_command: {expected_stampinf_command}, expected_args: \
                             {expected_stampinf_args:?}"
                        );
                        command == Path::new(expected_stampinf_command)
                            && args == expected_stampinf_args.as_slice()
                    },
                )
                .once()
                .returning(move |_, _, _, _| match override_output.clone() {
                    Some(output) => match output.status.code() {
                        Some(0) => Ok(Output {
                            status: ExitStatus::from_raw(0),
                            stdout: vec![],
                            stderr: vec![],
                        }),
                        _ => Err(CommandError::from_output("stampinf", &[], &output)),
                    },
                    None => Ok(Output {
                        status: ExitStatus::default(),
                        stdout: vec![],
                        stderr: vec![],
                    }),
                });
        }
        self
    }

    fn expect_inf2cat(
        mut self,
        driver_name: &str,
        driver_dir: &Path,
        target_arch: CpuArchitecture,
        override_output: Option<Output>,
    ) -> Self {
        // Run inf2cat command
        let expected_driver_name_underscored = driver_name.replace('-', "_");
        let expected_target_dir = self.setup_target_dir(driver_dir);
        let expected_final_package_dir_path =
            expected_target_dir.join(format!("{expected_driver_name_underscored}_package"));

        let expected_inf2cat_command: &'static str = "inf2cat";

        let expected_inf2cat_arg = match target_arch {
            CpuArchitecture::Amd64 => "10_x64",
            CpuArchitecture::Arm64 => "Server10_arm64",
        };
        let expected_inf2cat_args: Vec<StringArg> = [
            format!(
                "/driver:{}",
                expected_final_package_dir_path.to_string_lossy()
            ),
            format!("/os:{expected_inf2cat_arg}"),
            "/uselocaltime".to_string(),
        ]
        .into_iter()
        .map(StringArg::Plain)
        .collect();

        self.mock_run_command
            .expect_run()
            .withf(
                move |command: &dyn AsRef<Path>,
                      args: &[StringArg],
                      _env_vars: &Option<&HashMap<&str, &str>>,
                      _working_dir: &Option<&Path>|
                      -> bool {
                    let command = command.as_ref();
                    println!("command: {command:?}, args: {args:?}");
                    println!(
                        "expected_command: {expected_inf2cat_command}, expected_args: \
                         {expected_inf2cat_args:?}"
                    );
                    command == Path::new(expected_inf2cat_command)
                        && args == expected_inf2cat_args.as_slice()
                },
            )
            .once()
            .returning(move |_, _, _, _| match override_output.clone() {
                Some(output) => match output.status.code() {
                    Some(0) => Ok(Output {
                        status: ExitStatus::from_raw(0),
                        stdout: vec![],
                        stderr: vec![],
                    }),
                    _ => Err(CommandError::from_output("inf2cat", &[], &output)),
                },
                None => Ok(Output {
                    status: ExitStatus::default(),
                    stdout: vec![],
                    stderr: vec![],
                }),
            });
        self
    }

    fn expect_certmgr_exists_check(mut self, override_output: Option<Output>) -> Self {
        // check for cert in cert store using certmgr
        let expected_certmgr_command: &'static str = "certmgr.exe";
        let expected_certmgr_args =
            ["-s", "WDRTestCertStore"].map(|arg| StringArg::Plain(arg.to_string()));
        self.mock_run_command
            .expect_run()
            .withf(
                move |command: &dyn AsRef<Path>,
                      args: &[StringArg],
                      _env_vars: &Option<&HashMap<&str, &str>>,
                      _working_dir: &Option<&Path>|
                      -> bool {
                    command.as_ref() == Path::new(expected_certmgr_command)
                        && args == expected_certmgr_args
                },
            )
            .returning(move |_, _, _, _| match override_output.clone() {
                Some(output) => match output.status.code() {
                    Some(0) => Ok(Output {
                        status: ExitStatus::from_raw(0),
                        stdout: output.stdout,
                        stderr: output.stderr,
                    }),
                    _ => Err(CommandError::from_output("certmgr", &[], &output)),
                },
                None => Ok(Output {
                    status: ExitStatus::default(),
                    stdout: vec![],
                    stderr: vec![],
                }),
            });
        self
    }

    fn expect_certmgr_export_cert_from_store(
        mut self,
        driver_name: &str,
        driver_dir: &Path,
        override_output: Option<Output>,
    ) -> Self {
        // export cert from store directly to package folder using certmgr
        let expected_driver_name_underscored = driver_name.replace('-', "_");
        let expected_target_dir = self.setup_target_dir(driver_dir);
        let expected_self_signed_cert_file_path = expected_target_dir
            .join(format!("{expected_driver_name_underscored}_package"))
            .join("WDRLocalTestCert.cer");

        let expected_certmgr_command: &'static str = "certmgr.exe";
        let expected_certmgr_args = [
            "-put",
            "-s",
            "WDRTestCertStore",
            "-c",
            "-n",
            "WDRLocalTestCert",
            &expected_self_signed_cert_file_path.to_string_lossy(),
        ]
        .map(|arg| StringArg::Plain(arg.to_string()));
        self.mock_run_command
            .expect_run()
            .withf(
                move |command: &dyn AsRef<Path>,
                      args: &[StringArg],
                      _env_vars: &Option<&HashMap<&str, &str>>,
                      _working_dir: &Option<&Path>|
                      -> bool {
                    command.as_ref() == Path::new(expected_certmgr_command)
                        && args == expected_certmgr_args
                },
            )
            .once()
            .returning(move |_, _, _, _| match override_output.clone() {
                Some(output) => match output.status.code() {
                    Some(0) => Ok(Output {
                        status: ExitStatus::from_raw(0),
                        stdout: vec![],
                        stderr: vec![],
                    }),
                    _ => Err(CommandError::from_output("certmgr", &[], &output)),
                },
                None => Ok(Output {
                    status: ExitStatus::default(),
                    stdout: vec![],
                    stderr: vec![],
                }),
            });
        self
    }

    fn expect_makecert(mut self, override_output: Option<Output>) -> Self {
        // create self signed certificate in store using makecert
        let expected_makecert_command: &'static str = "makecert";
        let expected_makecert_args = [
            "-r",
            "-pe",
            "-a",
            "SHA256",
            "-eku",
            "1.3.6.1.5.5.7.3.3",
            "-ss",
            "WDRTestCertStore",
            "-n",
            "CN=WDRLocalTestCert",
        ]
        .map(|arg| StringArg::Plain(arg.to_string()));

        self.mock_run_command
            .expect_run()
            .withf(
                move |command: &dyn AsRef<Path>,
                      args: &[StringArg],
                      _env_vars: &Option<&HashMap<&str, &str>>,
                      _working_dir: &Option<&Path>|
                      -> bool {
                    command.as_ref() == Path::new(expected_makecert_command)
                        && args == expected_makecert_args
                },
            )
            .once()
            .returning(move |_, _, _, _| match override_output.clone() {
                Some(output) => match output.status.code() {
                    Some(0) => Ok(Output {
                        status: ExitStatus::from_raw(0),
                        stdout: vec![],
                        stderr: vec![],
                    }),
                    _ => Err(CommandError::from_output("makecert", &[], &output)),
                },
                None => Ok(Output {
                    status: ExitStatus::default(),
                    stdout: vec![],
                    stderr: vec![],
                }),
            });
        self
    }

    fn expect_signtool_sign_driver_binary_sys_file(
        mut self,
        driver_name: &str,
        driver_dir: &Path,
        override_output: Option<Output>,
    ) -> Self {
        let expected_driver_name_underscored = driver_name.replace('-', "_");
        let expected_target_dir = self.setup_target_dir(driver_dir);
        let expected_final_package_dir_path =
            expected_target_dir.join(format!("{expected_driver_name_underscored}_package"));
        let expected_signtool_command: &'static str = "signtool";

        // sign driver binary using signtool
        let expected_dest_driver_binary_path =
            expected_final_package_dir_path.join(format!("{expected_driver_name_underscored}.sys"));
        let expected_signtool_args: Vec<StringArg> = [
            "sign",
            "/v",
            "/s",
            "WDRTestCertStore",
            "/n",
            "WDRLocalTestCert",
            "/t",
            "http://timestamp.digicert.com",
            "/fd",
            "SHA256",
            &expected_dest_driver_binary_path.to_string_lossy(),
        ]
        .into_iter()
        .map(|s| StringArg::Plain(s.to_string()))
        .collect();

        self.mock_run_command
            .expect_run()
            .withf(
                move |command: &dyn AsRef<Path>,
                      args: &[StringArg],
                      _env_vars: &Option<&HashMap<&str, &str>>,
                      _working_dir: &Option<&Path>|
                      -> bool {
                    command.as_ref() == Path::new(expected_signtool_command)
                        && args == expected_signtool_args.as_slice()
                },
            )
            .once()
            .returning(move |_, _, _, _| match override_output.clone() {
                Some(output) => match output.status.code() {
                    Some(0) => Ok(Output {
                        status: ExitStatus::from_raw(0),
                        stdout: vec![],
                        stderr: vec![],
                    }),
                    _ => Err(CommandError::from_output("signtool", &[], &output)),
                },
                None => Ok(Output {
                    status: ExitStatus::default(),
                    stdout: vec![],
                    stderr: vec![],
                }),
            });
        self
    }

    fn expect_signtool_sign_cat_file(
        mut self,
        driver_name: &str,
        driver_dir: &Path,
        override_output: Option<Output>,
    ) -> Self {
        let expected_driver_name_underscored = driver_name.replace('-', "_");
        let expected_target_dir = self.setup_target_dir(driver_dir);
        let expected_final_package_dir_path =
            expected_target_dir.join(format!("{expected_driver_name_underscored}_package"));
        let expected_signtool_command: &'static str = "signtool";

        // sign driver cat file using signtool
        let expected_dest_driver_cat_file_path =
            expected_final_package_dir_path.join(format!("{expected_driver_name_underscored}.cat"));
        let expected_signtool_args: Vec<StringArg> = [
            "sign",
            "/v",
            "/s",
            "WDRTestCertStore",
            "/n",
            "WDRLocalTestCert",
            "/t",
            "http://timestamp.digicert.com",
            "/fd",
            "SHA256",
            &expected_dest_driver_cat_file_path.to_string_lossy(),
        ]
        .into_iter()
        .map(|s| StringArg::Plain(s.to_string()))
        .collect();

        self.mock_run_command
            .expect_run()
            .withf(
                move |command: &dyn AsRef<Path>,
                      args: &[StringArg],
                      _env_vars: &Option<&HashMap<&str, &str>>,
                      _working_dir: &Option<&Path>|
                      -> bool {
                    command.as_ref() == Path::new(expected_signtool_command)
                        && args == expected_signtool_args.as_slice()
                },
            )
            .once()
            .returning(move |_, _, _, _| match override_output.clone() {
                Some(output) => match output.status.code() {
                    Some(0) => Ok(Output {
                        status: ExitStatus::from_raw(0),
                        stdout: vec![],
                        stderr: vec![],
                    }),
                    _ => Err(CommandError::from_output("signtool", &[], &output)),
                },
                None => Ok(Output {
                    status: ExitStatus::default(),
                    stdout: vec![],
                    stderr: vec![],
                }),
            });
        self
    }

    fn expect_signtool_verify_driver_binary_sys_file(
        mut self,
        driver_name: &str,
        driver_dir: &Path,
        override_output: Option<Output>,
    ) -> Self {
        let expected_driver_name_underscored = driver_name.replace('-', "_");
        let expected_target_dir = self.setup_target_dir(driver_dir);
        let expected_final_package_dir_path =
            expected_target_dir.join(format!("{expected_driver_name_underscored}_package"));
        let expected_signtool_command: &'static str = "signtool";

        // verify signed driver binary using signtool
        let expected_dest_driver_binary_path =
            expected_final_package_dir_path.join(format!("{expected_driver_name_underscored}.sys"));
        let expected_signtool_verify_args = [
            "verify",
            "/v",
            "/pa",
            &expected_dest_driver_binary_path.to_string_lossy(),
        ]
        .map(|arg| StringArg::Plain(arg.to_string()));
        self.mock_run_command
            .expect_run()
            .withf(
                move |command: &dyn AsRef<Path>,
                      args: &[StringArg],
                      _env_vars: &Option<&HashMap<&str, &str>>,
                      _working_dir: &Option<&Path>|
                      -> bool {
                    command.as_ref() == Path::new(expected_signtool_command)
                        && args == expected_signtool_verify_args
                },
            )
            .once()
            .returning(move |_, _, _, _| match override_output.clone() {
                Some(output) => match output.status.code() {
                    Some(0) => Ok(Output {
                        status: ExitStatus::from_raw(0),
                        stdout: vec![],
                        stderr: vec![],
                    }),
                    _ => Err(CommandError::from_output("signtool", &[], &output)),
                },
                None => Ok(Output {
                    status: ExitStatus::default(),
                    stdout: vec![],
                    stderr: vec![],
                }),
            });
        self
    }

    fn expect_signtool_verify_cat_file(
        mut self,
        driver_name: &str,
        driver_dir: &Path,
        override_output: Option<Output>,
    ) -> Self {
        let expected_driver_name_underscored = driver_name.replace('-', "_");
        let expected_target_dir = self.setup_target_dir(driver_dir);
        let expected_final_package_dir_path =
            expected_target_dir.join(format!("{expected_driver_name_underscored}_package"));
        let expected_signtool_command: &'static str = "signtool";

        // verify signed driver cat file using signtool
        let expected_dest_driver_cat_file_path =
            expected_final_package_dir_path.join(format!("{expected_driver_name_underscored}.cat"));
        let expected_signtool_verify_args = [
            "verify",
            "/v",
            "/pa",
            &expected_dest_driver_cat_file_path.to_string_lossy(),
        ]
        .map(|arg| StringArg::Plain(arg.to_string()));
        self.mock_run_command
            .expect_run()
            .withf(
                move |command: &dyn AsRef<Path>,
                      args: &[StringArg],
                      _env_vars: &Option<&HashMap<&str, &str>>,
                      _working_dir: &Option<&Path>|
                      -> bool {
                    command.as_ref() == Path::new(expected_signtool_command)
                        && args == expected_signtool_verify_args
                },
            )
            .once()
            .returning(move |_, _, _, _| match override_output.clone() {
                Some(output) => match output.status.code() {
                    Some(0) => Ok(Output {
                        status: ExitStatus::from_raw(0),
                        stdout: vec![],
                        stderr: vec![],
                    }),
                    _ => Err(CommandError::from_output("stampinf", &[], &output)),
                },
                None => Ok(Output {
                    status: ExitStatus::default(),
                    stdout: vec![],
                    stderr: vec![],
                }),
            });
        self
    }

    fn expect_detect_wdk_build_number(mut self, expected_wdk_build_number: u32) -> Self {
        self.mock_wdk_build_provider
            .expect_detect_wdk_build_number()
            .once()
            .returning(move || Ok(expected_wdk_build_number));
        self
    }

    fn expect_infverif(
        mut self,
        driver_name: &str,
        driver_dir: &Path,
        expected_sample_flag: Option<&str>,
        override_output: Option<Output>,
    ) -> Self {
        let mut expected_infverif_args = vec!["/v".to_string(), "/u".to_string()];
        if self.sample_class
            && let Some(sample_flag) = expected_sample_flag
        {
            expected_infverif_args.push(sample_flag.to_string());
        }
        let expected_infverif_command: &'static str = "infverif";
        let expected_driver_name_underscored = driver_name.replace('-', "_");
        let expected_target_dir = self.setup_target_dir(driver_dir);
        let expected_final_package_dir_path =
            expected_target_dir.join(format!("{expected_driver_name_underscored}_package"));
        let expected_dest_inf_file_path =
            expected_final_package_dir_path.join(format!("{expected_driver_name_underscored}.inf"));
        expected_infverif_args.push(expected_dest_inf_file_path.to_string_lossy().into_owned());
        let expected_infverif_args: Vec<StringArg> = expected_infverif_args
            .into_iter()
            .map(StringArg::Plain)
            .collect();

        self.mock_run_command
            .expect_run()
            .withf(
                move |command: &dyn AsRef<Path>,
                      args: &[StringArg],
                      _env_vars: &Option<&HashMap<&str, &str>>,
                      _working_dir: &Option<&Path>|
                      -> bool {
                    command.as_ref() == Path::new(expected_infverif_command)
                        && args == expected_infverif_args.as_slice()
                },
            )
            .once()
            .returning(move |_, _, _, _| match override_output.clone() {
                Some(output) => match output.status.code() {
                    Some(0) => Ok(Output {
                        status: ExitStatus::from_raw(0),
                        stdout: vec![],
                        stderr: vec![],
                    }),
                    _ => Err(CommandError::from_output("infverif", &[], &output)),
                },
                None => Ok(Output {
                    status: ExitStatus::default(),
                    stdout: vec![],
                    stderr: vec![],
                }),
            });
        self
    }

    const fn mock_wdk_build_provider(&self) -> &WdkBuild {
        &self.mock_wdk_build_provider
    }

    const fn mock_run_command(&self) -> &CommandExec {
        &self.mock_run_command
    }

    const fn mock_fs_provider(&self) -> &Fs {
        &self.mock_fs_provider
    }

    const fn mock_metadata_provider(&self) -> &MetadataProvider {
        &self.mock_metadata_provider
    }
}

fn invalid_driver_cargo_toml() -> String {
    r#"
        {
            "packages": [
                {
                    "name": "sample-driver",
                    "version": "0.0.1",
                    "id": "path+file:///C:/tmp/sample-driver#0.0.1",
                    "license": "MIT OR Apache-2.0",
                    "license_file": null,
                    "description": null,
                    "source": null,
                    "dependencies": [],
                    "targets": [
                        {
                            "kind": [
                                "cdylib"
                            ],
                            "crate_types": [
                                "cdylib"
                            ],
                            "name": "sample_driver",
                            "src_path": "C:\\tmp\\sample-driver\\src\\lib.rs",
                            "edition": "2021",
                            "doc": true,
                            "doctest": false,
                            "test": false
                        },
                        {
                            "kind": [
                                "custom-build"
                            ],
                            "crate_types": [
                                "bin"
                            ],
                            "name": "build-script-build",
                            "src_path": "C:\\tmp\\sample-driver\\build.rs",
                            "edition": "2021",
                            "doc": false,
                            "doctest": false,
                            "test": false
                        }
                    ],
                    "features": {
                        "default": [],
                        "nightly": [
                            "wdk/nightly",
                            "wdk-sys/nightly"
                        ]
                    },
                    "manifest_path": "C:\\tmp\\sample-driver\\Cargo.toml",
                    "metadata": {
                        "wdk": {}
                    },
                    "publish": [],
                    "authors": [],
                    "categories": [],
                    "keywords": [],
                    "readme": null,
                    "repository": null,
                    "homepage": null,
                    "documentation": null,
                    "edition": "2021",
                    "links": null,
                    "default_run": null,
                    "rust_version": null
                }
            ],
            "workspace_members": [
                "path+file:///C:/tmp/sample-driver#0.0.1"
            ],
            "workspace_default_members": [
                "path+file:///C:/tmp/sample-driver#0.0.1"
            ],
            "target_directory": "C:\\tmp\\sample-driver\\target",
            "version": 1,
            "workspace_root": "C:\\tmp\\sample-driver",
            "metadata": {
                "wdk": {
                    "driver-model": {
                        "driver-type": "KMDF"
                    }
                }
            }
        }
    "#
    .to_string()
}

#[derive(Clone)]
struct TestMetadataPackage(String);
#[derive(Clone)]
struct TestMetadataWorkspaceMemberId(String);
#[derive(Clone)]
struct TestWdkMetadata(String);

fn get_cargo_metadata(
    root_dir: &Path,
    package_list: Vec<TestMetadataPackage>,
    workspace_member_list: &[TestMetadataWorkspaceMemberId],
    workspace_default_member_list: Option<&[TestMetadataWorkspaceMemberId]>,
    metadata: Option<TestWdkMetadata>,
) -> String {
    let metadata_section = match metadata {
        Some(metadata) => metadata.0,
        None => String::from("null"),
    };
    let quoted = |list: &[TestMetadataWorkspaceMemberId]| {
        list.iter()
            .map(|s| format!("\"{}\"", s.0))
            .collect::<Vec<String>>()
            .join(", ")
    };
    let members = quoted(workspace_member_list);
    let default_members = quoted(workspace_default_member_list.unwrap_or(workspace_member_list));
    format!(
        r#"
    {{
        "target_directory": "{}",
        "workspace_root": "{}",
        "packages": [
            {}
            ],
        "workspace_members": [{}],
        "workspace_default_members": [{}],
        "metadata": {},
        "version": 1
    }}"#,
        root_dir.join("target").to_string_lossy().escape_default(),
        root_dir.to_string_lossy().escape_default(),
        package_list
            .into_iter()
            .map(|p| p.0)
            .collect::<Vec<String>>()
            .join(", "),
        members,
        default_members,
        metadata_section
    )
}

fn get_cargo_metadata_package(
    root_dir: &Path,
    default_package_name: &str,
    default_package_version: &str,
    metadata: Option<&TestWdkMetadata>,
    is_cdylib: bool,
) -> (TestMetadataWorkspaceMemberId, TestMetadataPackage) {
    let normalized_root = root_dir.to_string_lossy().replace('\\', "/");
    let normalized_root = normalized_root.trim_start_matches("//?/");
    let package_id =
        format!("path+file:///{normalized_root}#{default_package_name}@{default_package_version}");
    let metadata_section =
        metadata.map_or_else(|| String::from("null"), |metadata| (metadata.0).clone());
    let (target_kind, crate_type, source_file) = if is_cdylib {
        ("cdylib", "cdylib", "main.rs")
    } else {
        ("lib", "lib", "lib.rs")
    };
    let manifest_path = root_dir
        .join("Cargo.toml")
        .to_string_lossy()
        .escape_default()
        .to_string();
    let source_path = root_dir
        .join("src")
        .join(source_file)
        .to_string_lossy()
        .escape_default()
        .to_string();
    (
        TestMetadataWorkspaceMemberId(package_id.clone()),
        TestMetadataPackage(format!(
            r#"
            {{
            "name": "{default_package_name}",
            "version": "{default_package_version}",
            "id": "{package_id}",
            "dependencies": [],
            "targets": [
                {{
                    "kind": [
                        "{target_kind}"
                    ],
                    "crate_types": [
                        "{crate_type}"
                    ],
                    "name": "{default_package_name}",
                    "src_path": "{source_path}",
                    "edition": "2021",
                    "doc": true,
                    "doctest": false,
                    "test": true
                }}
            ],
            "features": {{}},
            "manifest_path": "{manifest_path}",
            "authors": [],
            "categories": [],
            "keywords": [],
            "edition": "2021",
            "metadata": {metadata_section}
        }}
        "#
        )),
    )
}

fn get_cargo_metadata_wdk_metadata(
    driver_type: &str,
    kmdf_version_major: u8,
    target_kmdf_version_minor: u8,
) -> TestWdkMetadata {
    TestWdkMetadata(format!(
        r#"
        {{
            "wdk": {{
                "driver-model": {{
                    "driver-type": "{}",
                    "{}-version-major": {},
                    "target-{}-version-minor": {}
                }}
            }}
        }}
    "#,
        driver_type,
        driver_type.to_ascii_lowercase(),
        kmdf_version_major,
        driver_type.to_ascii_lowercase(),
        target_kmdf_version_minor
    ))
}

/// Concatenates the stdout of multiple cargo build outputs, as produced by a
/// single cargo build of multiple packages.
fn combine_cargo_build_outputs(outputs: &[Output]) -> Output {
    Output {
        status: ExitStatus::default(),
        stdout: outputs.iter().flat_map(|o| o.stdout.clone()).collect(),
        stderr: vec![],
    }
}

fn strip_windows_extended_prefix(path: &Path) -> String {
    let path_str = path.to_string_lossy();
    let Some(without_prefix) = path_str.strip_prefix(r"\\?\") else {
        return path_str.into_owned();
    };

    // Handle UNC paths
    without_prefix.strip_prefix("UNC\\").map_or_else(
        || without_prefix.to_string(),
        |unc_rest| format!(r"\\{unc_rest}"),
    )
}

/// Creates a valid cargo compiler-artifact JSON message for testing.
/// This simulates the JSON output that `cargo build --message-format=json`
/// produces.
fn create_cargo_build_output_json(
    package_name: &str,
    package_version: &str,
    workspace_root: &Path,
    manifest_path: &Path,
    target_triple: Option<&str>,
    profile: Option<Profile>,
    is_cdylib: bool,
) -> Output {
    let normalized_name = package_name.replace('-', "_");

    // Determine profile directory name
    let profile_dir = match profile {
        Some(Profile::Release) => "release",
        _ => "debug",
    };

    // For non-cdylib packages, use "lib" instead of "cdylib" to ensure
    // BuildTask returns DllNotFound
    let (kind, crate_types, file_ext) = if is_cdylib {
        ("cdylib", "cdylib", "dll")
    } else {
        ("lib", "lib", "rlib")
    };

    // Build the artifact path based on target_triple and profile
    let mut artifact_path = workspace_root.join("target");
    if let Some(target) = target_triple {
        artifact_path = artifact_path.join(target);
    }
    artifact_path = artifact_path
        .join(profile_dir)
        .join(format!("{normalized_name}.{file_ext}"));

    let package_dir = manifest_path.parent().unwrap_or(workspace_root);
    let package_dir = strip_windows_extended_prefix(package_dir).replace('\\', "/");
    let package_id = format!("path+file:///{package_dir}#{package_name}@{package_version}");
    let manifest_path = strip_windows_extended_prefix(manifest_path);
    let artifact_path = strip_windows_extended_prefix(&artifact_path);

    let pdb_path = Path::new(&artifact_path)
        .with_extension("pdb")
        .to_string_lossy()
        .to_string();
    let filenames = vec![artifact_path, pdb_path];

    let artifact_json = serde_json::json!({
        "reason": "compiler-artifact",
        "package_id": package_id,
        "manifest_path": manifest_path,
        "target": {
            "kind": [kind],
            "crate_types": [crate_types],
            "name": normalized_name,
            "src_path": "src/lib.rs",
            "edition": "2021",
            "doc": false,
            "doctest": false,
            "test": false
        },
        "profile": {
            "opt_level": "0",
            "debuginfo": 2,
            "debug_assertions": true,
            "overflow_checks": true,
            "test": false
        },
        "features": [],
        "filenames": filenames,
        "executable": null,
        "fresh": false
    });

    Output {
        status: ExitStatus::default(),
        stdout: format!("{artifact_json}\n").into_bytes(),
        stderr: vec![],
    }
}

mod get_arch_from_pe {
    use std::path::{Path, PathBuf};

    use wdk_build::CpuArchitecture;

    use super::{
        BuildActionError,
        PE_FILE_MACHINE_AMD64,
        TestBuildAction,
        pe_image,
        seek_read_exact,
    };

    const DRIVER_BINARY: &str = r"C:\tmp\target\debug\sample_kmdf_driver.dll";

    fn run(image: Vec<u8>, reads: usize) -> Result<CpuArchitecture, BuildActionError> {
        let cwd = PathBuf::from(r"C:\tmp");
        let mut test_build_action = TestBuildAction::new(cwd.clone(), None, None, false);
        test_build_action
            .mock_fs_provider
            .expect_seek_read_exact()
            .withf(|path, _, _| path == Path::new(DRIVER_BINARY))
            .times(reads)
            .returning(seek_read_exact(image));

        let build_action =
            super::initialize_build_action(&cwd, None, None, true, false, &test_build_action)
                .expect("Failed to init build action");
        build_action.get_arch_from_pe(Path::new(DRIVER_BINARY))
    }

    fn assert_not_pe(result: &Result<CpuArchitecture, BuildActionError>, expected_reason: &str) {
        assert!(
            matches!(
                result,
                Err(BuildActionError::CannotDetectTargetArch(path, reason))
                    if path == Path::new(DRIVER_BINARY) && reason == expected_reason
            ),
            "expected CannotDetectTargetArch({expected_reason:?}), got {result:?}"
        );
    }

    #[test]
    fn unsupported_machines_return_error() {
        // I386, ARMNT, ARM64EC, ARM64X, RISCV64 and UNKNOWN
        for machine in [0x014C, 0x01C4, 0xA641, 0xA64E, 0x5064, 0x0000] {
            let err = run(pe_image(machine), 2).expect_err("Expected UnsupportedArchitecture");
            assert!(
                matches!(err, BuildActionError::UnsupportedArchitecture(ref path, ref a) if path == Path::new(DRIVER_BINARY) && *a == format!("{machine:#06x}")),
                "{err:?}"
            );
        }
    }

    #[test]
    fn invalid_signatures_return_error() {
        let mut bad_mz = pe_image(PE_FILE_MACHINE_AMD64);
        bad_mz[0] = b'X';
        assert_not_pe(&run(bad_mz, 1), "missing MZ signature");

        let mut bad_pe = pe_image(PE_FILE_MACHINE_AMD64);
        bad_pe[0x80] = b'X';
        assert_not_pe(&run(bad_pe, 2), "missing PE signature");
    }
}
