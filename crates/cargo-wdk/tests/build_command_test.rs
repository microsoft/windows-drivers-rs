//! System level tests for cargo wdk build flow
mod test_utils;
use std::{
    env,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use assert_cmd::prelude::*;
use assert_fs::TempDir;
use sha2::{Digest, Sha256};
use test_utils::{create_cargo_wdk_cmd, with_mutex};

const STAMPINF_VERSION_ENV_VAR: &str = "STAMPINF_VERSION";
const WDK_CONTENT_ROOT_ENV_VAR: &str = "WDKContentRoot";
const NUGET_PACKAGES_ROOT_ENV_VAR: &str = "NugetPackagesRoot";
const FULL_VERSION_NUMBER_ENV_VAR: &str = "FullVersionNumber";
const X86_64_TARGET_TRIPLE_NAME: &str = "x86_64-pc-windows-msvc";
const AARCH64_TARGET_TRIPLE_NAME: &str = "aarch64-pc-windows-msvc";

#[test]
fn build_fails_when_cargo_path_does_not_exist() {
    let project_path = "tests/kmdf-driver";
    with_mutex(project_path, || {
        Command::new(
            env::var_os("CARGO").expect("CARGO is not set; run tests through `cargo test`"),
        )
        .args(["metadata", "--no-deps", "--format-version", "1", "--locked"])
        .current_dir(project_path)
        .assert()
        .success();

        let cargo = Path::new("nonexistent-cargo.exe");
        let mut cmd = create_cargo_wdk_cmd("build", Some(&["--locked"]), None, Some(project_path));
        cmd.env("CARGO", cargo);

        let assertion = cmd.assert().failure();
        let stderr = String::from_utf8_lossy(&assertion.get_output().stderr);
        assert!(
            stderr.contains("Error running cargo build command"),
            "expected a cargo build error, got: {stderr}"
        );
        assert!(
            stderr.contains("Command 'nonexistent-cargo.exe'") && stderr.contains("IO error"),
            "expected a launch failure for the selected Cargo executable, got: {stderr}"
        );
    });
}

#[test]
fn mixed_package_kmdf_workspace_builds_successfully() {
    clean_build_and_verify_project(
        "kmdf",
        "driver",
        Some("tests/mixed-package-kmdf-workspace"),
        None,
        None,
        None,
        None,
        None,
        None,
    );
}

#[test]
fn workspace_flag_from_member_builds_whole_workspace_once_and_packages_driver() {
    let workspace = "tests/mixed-package-kmdf-workspace";
    with_mutex(workspace, || {
        run_clean_cmd(workspace);

        let stderr = run_build_cmd(
            &format!("{workspace}/crates/non_driver_crate"),
            Some(&["--workspace", "--sign-mode", "off", "-v"]),
            None,
        );

        let builds = stderr
            .lines()
            .filter(|line| line.contains("Running: ") && line.contains("[\"build\""))
            .collect::<Vec<_>>();
        assert_eq!(builds.len(), 1, "{stderr}");
        assert!(builds[0].contains("\"--workspace\""), "{stderr}");
        assert!(stderr.contains("Packaging driver driver"), "{stderr}");
        for extension in ["cat", "inf", "pdb", "sys"] {
            assert_file_exists(&format!(
                "{workspace}/target/debug/driver_package/driver.{extension}"
            ));
        }

        run_clean_cmd(workspace);
    });
}

#[test]
fn without_workspace_flag_when_invoked_from_a_member_dir_only_that_member_is_built() {
    let workspace = "tests/mixed-package-kmdf-workspace";
    with_mutex(workspace, || {
        run_clean_cmd(workspace);

        let stderr = run_build_cmd(
            &format!("{workspace}/crates/non_driver_crate"),
            Some(&["--sign-mode", "off", "-v"]),
            None,
        );

        let builds = stderr
            .lines()
            .filter(|line| line.contains("Running: ") && line.contains("[\"build\""))
            .collect::<Vec<_>>();
        assert_eq!(builds.len(), 1, "{stderr}");
        assert!(!builds[0].contains("\"--workspace\""), "{stderr}");
        assert!(!stderr.contains("Packaging driver"), "{stderr}");
        assert!(stderr.contains("Compiling non_driver_crate v"), "{stderr}");
        assert!(!stderr.contains("Compiling driver v"), "{stderr}");
        assert_package_dir_does_not_exist(workspace, "driver", None, "debug");

        run_clean_cmd(workspace);
    });
}

#[test]
fn kmdf_driver_builds_successfully() {
    // Setup for executables
    wdk_build::cargo_make::setup_path().expect("failed to set up paths for executables");
    let driver = "kmdf-driver";
    // Create a self signed certificate in store if not already present
    let output = Command::new("certmgr.exe")
        .args(["-s", "WDRTestCertStore"])
        .output()
        .expect("failed to check for certificates in store");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);

    if !stdout.contains("WDRLocalTestCert") {
        let args = [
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
        ];

        let output = Command::new("makecert").args(args).output().unwrap();
        assert!(output.status.success());
    }

    clean_build_and_verify_project("kmdf", driver, None, None, None, None, None, None, None);
}

#[test]
fn kmdf_driver_builds_successfully_with_locked_flag() {
    clean_build_and_verify_project(
        "kmdf",
        "kmdf-driver",
        None,
        None,
        None,
        None,
        None,
        None,
        Some(&["--locked"]),
    );
}

#[test]
fn kmdf_driver_builds_successfully_with_windows_target_platform() {
    let stderr = clean_build_and_verify_project(
        "kmdf",
        "kmdf-driver",
        None,
        None,
        None,
        None,
        None,
        None,
        Some(&["--target-platform", "windows", "-v"]),
    );
    assert!(
        stderr.contains("Running: infverif [\"/v\", \"/w\""),
        "expected infverif to run with the Windows Driver mode flag (/w); stderr:\n{stderr}"
    );
}

#[test]
fn kmdf_driver_cross_compiles_with_cli_option_successfully() {
    let driver = "kmdf-driver";
    let target_arch = cross_compile_target_arch();
    let env = nuget_wdk_content_root_path(target_arch)
        .map(|path| vec![(WDK_CONTENT_ROOT_ENV_VAR, Some(path))]);
    clean_build_and_verify_project(
        "kmdf",
        driver,
        None,
        None,
        Some(target_arch),
        None,
        env.as_deref(),
        Some(target_arch),
        None,
    );
}

#[test]
fn umdf_driver_builds_successfully() {
    let driver = "umdf-driver";
    clean_build_and_verify_project("umdf", driver, None, None, None, None, None, None, None);
}

#[test]
fn umdf_driver_cross_compiles_with_cli_option_successfully() {
    let driver = "umdf-driver";
    let target_arch = cross_compile_target_arch();
    let env = nuget_wdk_content_root_path(target_arch)
        .map(|path| vec![(WDK_CONTENT_ROOT_ENV_VAR, Some(path))]);
    clean_build_and_verify_project(
        "umdf",
        driver,
        None,
        None,
        Some(target_arch),
        None,
        env.as_deref(),
        Some(target_arch),
        None,
    );
}

#[test]
fn umdf_driver_with_target_arch_cli_option_and_release_profile_builds_successfully() {
    let driver = "umdf-driver";
    let target_arch = "ARM64";
    let profile = "release";
    let env = nuget_wdk_content_root_path(target_arch)
        .map(|path| vec![(WDK_CONTENT_ROOT_ENV_VAR, Some(path))]);
    clean_build_and_verify_project(
        "umdf",
        driver,
        None,
        None,
        Some(target_arch),
        Some(profile),
        env.as_deref(),
        Some(target_arch),
        None,
    );
}

#[test]
fn wdm_driver_builds_successfully() {
    let driver = "wdm-driver";
    clean_build_and_verify_project("wdm", driver, None, None, None, None, None, None, None);
}

#[test]
fn wdm_driver_builds_successfully_with_given_version() {
    let driver = "wdm-driver";
    let env = [(STAMPINF_VERSION_ENV_VAR, Some("5.1.0".to_string()))];
    clean_build_and_verify_project(
        "wdm",
        driver,
        None,
        Some("5.1.0.0"),
        None,
        None,
        Some(&env),
        None,
        None,
    );
}

#[test]
fn wdm_driver_cross_compiles_with_cli_option_successfully() {
    let driver = "wdm-driver";
    let target_arch = cross_compile_target_arch();
    let env = nuget_wdk_content_root_path(target_arch)
        .map(|path| vec![(WDK_CONTENT_ROOT_ENV_VAR, Some(path))]);
    clean_build_and_verify_project(
        "wdm",
        driver,
        None,
        None,
        Some(target_arch),
        None,
        env.as_deref(),
        Some(target_arch),
        None,
    );
}

mod package_flag {
    use super::*;

    #[test]
    fn selected_member_in_workspace_builds_successfully() {
        let workspace = "tests/mixed-package-kmdf-workspace";

        with_mutex(workspace, || {
            run_clean_cmd(workspace);
            run_build_cmd(workspace, Some(&["-p", "driver"]), None);

            verify_only_driver_built(workspace);

            run_clean_cmd(workspace);
        });
    }

    #[test]
    fn with_workspace_flag_all_members_in_workspace_build_successfully() {
        let workspace = "tests/mixed-package-kmdf-workspace";

        with_mutex(workspace, || {
            run_clean_cmd(workspace);
            run_build_cmd(
                workspace,
                Some(&["--workspace", "--package", "non_driver_crate"]),
                None,
            );

            assert_file_exists(&format!("{workspace}/target/debug/non_driver_crate.exe"));
            assert_file_exists(&format!("{workspace}/target/debug/driver.dll"));
            verify_driver_package_files(workspace, "driver", "sys", None, None, None);
            assert_package_dir_does_not_exist(workspace, "non_driver_crate", None, "debug");

            run_clean_cmd(workspace);
        });
    }

    #[test]
    fn invoked_from_a_workspace_sibling_builds_successfully() {
        let workspace = "tests/mixed-package-kmdf-workspace";

        with_mutex(workspace, || {
            run_clean_cmd(workspace);

            run_build_cmd(
                &format!("{workspace}/crates/non_driver_crate"),
                Some(&["--package", "driver"]),
                None,
            );

            verify_only_driver_built(workspace);

            run_clean_cmd(workspace);
        });
    }

    #[test]
    fn is_rejected_for_emulated_workspace() {
        let root = "tests/emulated-workspace";

        with_mutex(root, || {
            let mut cmd =
                create_cargo_wdk_cmd("build", Some(&["-p", "driver_1"]), None, Some(root));
            let result = cmd.assert().failure();
            let stderr = String::from_utf8_lossy(&result.get_output().stderr);
            assert!(
                stderr.contains("--package is not supported in emulated workspaces"),
                "{stderr}"
            );
        });
    }

    fn verify_only_driver_built(workspace: &str) {
        assert_file_exists(&format!("{workspace}/target/debug/driver.dll"));
        verify_driver_package_files(workspace, "driver", "sys", None, None, None);

        // Assert non-driver is neither compiled nor packaged
        assert!(
            !Path::new(workspace)
                .join("target/debug/non_driver_crate.exe")
                .exists()
        );
        assert_package_dir_does_not_exist(workspace, "non_driver_crate", None, "debug");
    }
}

#[test]
fn emulated_workspace_builds_successfully() {
    let emulated_workspace_path = "tests/emulated-workspace";
    let umdf_driver_workspace_path = format!("{emulated_workspace_path}/umdf-driver-workspace");
    with_mutex(emulated_workspace_path, || {
        run_clean_cmd(emulated_workspace_path);
        assert_target_dir_does_not_exist(&umdf_driver_workspace_path);
        assert_target_dir_does_not_exist(&format!("{emulated_workspace_path}/rust-project"));

        let stderr = run_build_cmd(emulated_workspace_path, None, None);
        assert!(stderr.contains("Packaging driver driver_1"));
        assert!(stderr.contains("Packaging driver driver_2"));
        assert!(stderr.contains("Build completed successfully"));

        verify_driver_package_files(
            &umdf_driver_workspace_path,
            "driver_1",
            "dll",
            None,
            None,
            None,
        );
        verify_driver_package_files(
            &umdf_driver_workspace_path,
            "driver_2",
            "dll",
            None,
            None,
            None,
        );

        run_clean_cmd(emulated_workspace_path);
        assert_target_dir_does_not_exist(&umdf_driver_workspace_path);
        assert_target_dir_does_not_exist(&format!("{emulated_workspace_path}/rust-project"));
        assert_package_dir_does_not_exist(&umdf_driver_workspace_path, "driver_1", None, "debug");
        assert_package_dir_does_not_exist(&umdf_driver_workspace_path, "driver_2", None, "debug");
    });
}

mod kmdf_driver_with_target_override {
    use super::*;

    const DRIVER_PROJECT: &str = "kmdf-driver-with-target-override";
    const CARGO_BUILD_TARGET_ENV_VAR: &str = "CARGO_BUILD_TARGET";

    fn configure_env(
        wdk_target_arch: &str,
        cargo_build_target: Option<&str>,
    ) -> Vec<(&'static str, Option<String>)> {
        let mut env: Vec<(&'static str, Option<String>)> = Vec::new();

        if let Some(target_triple) = cargo_build_target {
            env.push((CARGO_BUILD_TARGET_ENV_VAR, Some(target_triple.to_string())));
        }

        if let Some(path) = nuget_wdk_content_root_path(wdk_target_arch) {
            env.push((WDK_CONTENT_ROOT_ENV_VAR, Some(path)));
        }
        env
    }

    // `config.toml` with `build.target` = "x86_64-pc-windows-msvc"
    #[test]
    fn via_config_toml_builds_successfully() {
        let target_arch = "x64";
        let env = configure_env(target_arch, None);
        clean_build_and_verify_project(
            "kmdf",
            DRIVER_PROJECT,
            None,
            None,
            None,
            None,
            Some(env.as_slice()),
            Some(target_arch),
            None,
        );
    }

    #[test]
    fn via_env_wins_over_config_toml() {
        let target_arch = "ARM64";
        let env = configure_env(target_arch, Some(AARCH64_TARGET_TRIPLE_NAME));
        clean_build_and_verify_project(
            "kmdf",
            DRIVER_PROJECT,
            None,
            None,
            None,
            None,
            Some(env.as_slice()),
            Some(target_arch),
            None,
        );
    }

    #[test]
    fn via_cli_wins_over_env() {
        let target_arch = "x64";
        let cli_target_arch = "amd64";
        let env = configure_env(target_arch, Some(AARCH64_TARGET_TRIPLE_NAME));
        clean_build_and_verify_project(
            "kmdf",
            DRIVER_PROJECT,
            None,
            None,
            Some(cli_target_arch),
            None,
            Some(env.as_slice()),
            Some(cli_target_arch),
            None,
        );
    }

    #[test]
    fn via_cli_wins_over_env_and_config() {
        let target_arch = "ARM64";
        let env = configure_env(target_arch, Some(X86_64_TARGET_TRIPLE_NAME));
        clean_build_and_verify_project(
            "kmdf",
            DRIVER_PROJECT,
            None,
            None,
            Some(target_arch),
            None,
            Some(env.as_slice()),
            Some(target_arch),
            None,
        );
    }
}

#[test]
fn kmdf_driver_with_multiple_target_kinds_and_archs_builds_successfully() {
    let project_path = "tests/kmdf-driver-multi-target-kind-and-arch";
    let package_name = "kmdf-driver-multi-target-kind-and-arch";
    let driver_name = package_name.replace('-', "_");
    with_mutex(project_path, || {
        run_clean_cmd(project_path);

        let nuget_wdk_content_root = nuget_multi_arch_wdk_content_root();
        let env = nuget_wdk_content_root.as_ref().map(|root| {
            vec![(
                WDK_CONTENT_ROOT_ENV_VAR,
                Some(root.path().to_string_lossy().into_owned()),
            )]
        });
        let stderr = run_build_cmd(project_path, Some(&["-v"]), env.as_deref());

        let builds = stderr
            .lines()
            .filter(|line| line.contains("Running: ") && line.contains("[\"build\""))
            .count();
        assert_eq!(builds, 1, "{stderr}");

        let skipped_bin =
            format!("Skipping packaging of {package_name}: target kind is bin not cdylib");
        assert_eq!(stderr.matches(&skipped_bin).count(), 2, "{stderr}");

        for (target_arch, target_triple, inf_arch) in [
            ("amd64", X86_64_TARGET_TRIPLE_NAME, "NTamd64"),
            ("arm64", AARCH64_TARGET_TRIPLE_NAME, "NTarm64"),
        ] {
            assert!(
                stderr.contains(&format!("Packaging driver {package_name} ({target_arch})")),
                "{stderr}"
            );
            verify_driver_package_files(
                project_path,
                package_name,
                "sys",
                None,
                Some(target_triple),
                None,
            );
            let package_path =
                format!("{project_path}/target/{target_triple}/debug/{driver_name}_package");
            let inf = read_inf_file(&package_path, &driver_name);
            assert!(
                inf.contains(inf_arch),
                "expected {inf_arch} in the {target_triple} INF:\n{inf}"
            );
        }

        run_clean_cmd(project_path);
        assert_target_dir_does_not_exist(project_path);
    });
}

/// Functional tests for the `--sign-mode` flag.
mod sign_mode {
    use super::*;

    #[test]
    fn kmdf_driver_builds_successfully_with_sign_mode_off() {
        let driver = "kmdf-driver";
        let project_path = format!("tests/{driver}");
        with_mutex(&project_path, || {
            run_clean_cmd(&project_path);

            let stderr = run_build_cmd(&project_path, Some(&["--sign-mode", "off"]), None);
            assert!(stderr.contains(&format!("Packaging driver {driver}")));
            assert!(stderr.contains(&format!("Finished packaging driver {driver}")));

            let driver_name = driver.replace('-', "_");
            let target_dir = format!("{project_path}/target/debug");
            let package_dir = format!("{target_dir}/{driver_name}_package");

            assert_dir_exists(&package_dir);
            for ext in ["cat", "inf", "pdb", "sys"] {
                assert_file_exists(&format!("{package_dir}/{driver_name}.{ext}"));
            }

            let cert_in_package = PathBuf::from(format!("{package_dir}/WDRLocalTestCert.cer"));
            assert!(
                !cert_in_package.exists(),
                "Cert file must not be present in the final package folder when --sign-mode=off, \
                 but found {}",
                cert_in_package.display()
            );

            let staged_cert = PathBuf::from(format!("{target_dir}/WDRLocalTestCert.cer"));
            assert!(
                !staged_cert.exists(),
                "Cert file must not be present in the `target` dir when --sign-mode=off, but \
                 found {}",
                staged_cert.display()
            );
        });
    }

    #[test]
    fn rebuild_with_sign_mode_off_drops_stale_test_cert() {
        let driver = "kmdf-driver";
        let project_path = format!("tests/{driver}");
        with_mutex(&project_path, || {
            run_clean_cmd(&project_path);

            let driver_name = driver.replace('-', "_");
            let package_dir = format!("{project_path}/target/debug/{driver_name}_package");
            let cert_in_package = PathBuf::from(format!("{package_dir}/WDRLocalTestCert.cer"));

            // First build test-signs, so the package folder contains the cert.
            run_build_cmd(&project_path, Some(&["--sign-mode", "test"]), None);
            assert!(
                cert_in_package.exists(),
                "test-sign build should place the cert in the package folder: {}",
                cert_in_package.display()
            );

            // Rebuild with signing off (no clean in between). The package
            // folder is reassembled fresh, so the stale cert must
            // not be present.
            run_build_cmd(&project_path, Some(&["--sign-mode", "off"]), None);
            assert!(
                !cert_in_package.exists(),
                "stale cert must be removed after rebuilding with --sign-mode=off, but found {}",
                cert_in_package.display()
            );

            assert_dir_exists(&package_dir);
            for ext in ["cat", "inf", "pdb", "sys"] {
                assert_file_exists(&format!("{package_dir}/{driver_name}.{ext}"));
            }
        });
    }

    #[test]
    fn sign_mode_off_with_verify_signature_is_rejected() {
        let driver = "kmdf-driver";
        let project_path = format!("tests/{driver}");
        let mut cmd = create_cargo_wdk_cmd(
            "build",
            Some(&["--sign-mode", "off", "--verify-signature"]),
            None,
            Some(&project_path),
        );
        let assertion = cmd.assert().failure();
        let stderr = String::from_utf8_lossy(&assertion.get_output().stderr).to_string();
        assert!(
            stderr.contains("`--verify-signature` cannot be used with `--sign-mode=off`."),
            "expected validation error mentioning both flags, got: {stderr}"
        );
    }
}

/// Functional tests for the `--signtool-args` passthrough.
mod signtool_args {
    use super::*;

    #[test]
    fn kmdf_driver_signs_with_custom_store_and_cert_via_signtool_args() {
        let driver = "kmdf-driver";
        let project_path = format!("tests/{driver}");
        with_mutex(&project_path, || {
            setup_wdk_tool_path();
            ensure_cert_in_store("WDRCustomTestStore", "WDRCustomTestCert");
            run_clean_cmd(&project_path);

            let stderr = run_build_cmd(
                &project_path,
                Some(&[
                    "--signtool-args",
                    "-s WDRCustomTestStore /n WDRCustomTestCert -fd SHA256",
                ]),
                None,
            );
            assert!(stderr.contains(&format!("Finished packaging driver {driver}")));

            let driver_name = driver.replace('-', "_");
            let package_dir = format!("{project_path}/target/debug/{driver_name}_package");
            assert_dir_exists(&package_dir);
            for ext in ["cat", "inf", "sys"] {
                assert_file_exists(&format!("{package_dir}/{driver_name}.{ext}"));
            }
            assert!(
                !PathBuf::from(format!("{package_dir}/WDRLocalTestCert.cer")).exists(),
                "passthrough signing should not emit WDRLocalTestCert.cer"
            );

            let sys = format!("{package_dir}/{driver_name}.sys");
            let signer = authenticode_signer_subject(Path::new(&sys))
                .expect("driver binary should be signed");
            assert!(
                signer.contains("WDRCustomTestCert"),
                "driver binary signed by unexpected cert: {signer}"
            );
        });
    }

    #[test]
    fn umdf_driver_signs_extra_file_operand_via_signtool_args() {
        let driver = "umdf-driver";
        let project_path = format!("tests/{driver}");
        with_mutex(&project_path, || {
            setup_wdk_tool_path();
            ensure_cert_in_store("WDRTestCertStore", "WDRLocalTestCert");
            run_clean_cmd(&project_path);

            let driver_name = driver.replace('-', "_");
            let common_args = "/s WDRTestCertStore /n WDRLocalTestCert /fd SHA256";

            // The build copies the driver binary into the package folder and
            // signs the copy, leaving the original under
            // `target/debug` unsigned. We pass that unsigned
            // original as an extra signtool operand and assert the
            // build signs it too.
            let extra = env::current_dir()
                .expect("cwd")
                .join(&project_path)
                .join(format!("target/debug/{driver_name}.dll"));

            let args_with_extra = format!("{common_args} \"{}\"", extra.to_string_lossy());
            let stderr = run_build_cmd(
                &project_path,
                Some(&["--signtool-args", &args_with_extra]),
                None,
            );
            assert!(stderr.contains(&format!("Finished packaging driver {driver}")));

            let signer = authenticode_signer_subject(&extra)
                .expect("extra file operand should be signed after build");
            assert!(
                signer.contains("WDRLocalTestCert"),
                "extra file operand signed by unexpected cert: {signer}"
            );
        });
    }

    #[test]
    fn wdm_driver_build_fails_when_signtool_args_select_unknown_cert() {
        let driver = "wdm-driver";
        let project_path = format!("tests/{driver}");
        with_mutex(&project_path, || {
            setup_wdk_tool_path();
            run_clean_cmd(&project_path);

            let mut cmd = create_cargo_wdk_cmd(
                "build",
                Some(&[
                    "--signtool-args",
                    "/s WDRTestCertStore /n NoSuchCert /fd SHA256",
                ]),
                None,
                Some(&project_path),
            );
            let assertion = cmd.assert().failure();
            let stderr = String::from_utf8_lossy(&assertion.get_output().stderr).to_string();
            let signed_file = std::path::absolute(PathBuf::from(format!(
                "{project_path}/target/debug/wdm_driver_package/wdm_driver.sys"
            )))
            .expect("absolute signed file path");
            assert_message_occurs_once(
                &stderr,
                &format!("Error signing {} using signtool", signed_file.display()),
            );
            assert_message_occurs_once(
                &stderr,
                "SignTool Error: No certificates were found that met all the given criteria.",
            );
        });
    }

    #[test]
    fn kmdf_driver_build_fails_with_duplicate_sign_verb_in_signtool_args() {
        let driver = "kmdf-driver";
        let project_path = format!("tests/{driver}");
        with_mutex(&project_path, || {
            setup_wdk_tool_path();
            ensure_cert_in_store("WDRTestCertStore", "WDRLocalTestCert");
            run_clean_cmd(&project_path);

            let mut cmd = create_cargo_wdk_cmd(
                "build",
                Some(&[
                    "--signtool-args",
                    "sign /s WDRTestCertStore /n WDRLocalTestCert /fd SHA256",
                ]),
                None,
                Some(&project_path),
            );
            let assertion = cmd.assert().failure();
            let stderr = String::from_utf8_lossy(&assertion.get_output().stderr).to_string();
            let signed_file = std::path::absolute(PathBuf::from(format!(
                "{project_path}/target/debug/kmdf_driver_package/kmdf_driver.sys"
            )))
            .expect("absolute signed file path");
            assert_message_occurs_once(
                &stderr,
                &format!("Error signing {} using signtool", signed_file.display()),
            );
            assert_message_occurs_once(
                &stderr,
                "SignTool Error: No file digest algorithm specified.",
            );
        });
    }

    #[test]
    fn mixed_package_kmdf_workspace_signs_driver_member_via_signtool_args() {
        let project_path = "tests/mixed-package-kmdf-workspace";
        with_mutex(project_path, || {
            setup_wdk_tool_path();
            ensure_cert_in_store("WDRTestCertStore", "WDRLocalTestCert");
            run_clean_cmd(project_path);

            run_build_cmd(
                project_path,
                Some(&[
                    "--signtool-args",
                    "/s WDRTestCertStore /n WDRLocalTestCert /fd SHA256",
                ]),
                None,
            );

            let package_dir = format!("{project_path}/target/debug/driver_package");
            assert_dir_exists(&package_dir);
            for ext in ["cat", "inf", "sys"] {
                assert_file_exists(&format!("{package_dir}/driver.{ext}"));
            }
            // Passthrough signing does not generate/copy the WDR test cert
            // file.
            assert!(
                !PathBuf::from(format!("{package_dir}/WDRLocalTestCert.cer")).exists(),
                "passthrough signing should not emit WDRLocalTestCert.cer"
            );

            let signer =
                authenticode_signer_subject(Path::new(&format!("{package_dir}/driver.sys")))
                    .expect("workspace driver member should be signed");
            assert!(
                signer.contains("WDRLocalTestCert"),
                "workspace driver member signed by unexpected cert: {signer}"
            );
        });
    }

    #[test]
    fn wdm_driver_verbose_build_redacts_signtool_password() {
        let driver = "wdm-driver";
        let project_path = format!("tests/{driver}");
        let password = "DummySignToolPassword123";
        with_mutex(&project_path, || {
            setup_wdk_tool_path();
            run_clean_cmd(&project_path);

            let signtool_args = format!("/f nonexistent.pfx /p {password} /fd SHA256");
            let mut cmd = create_cargo_wdk_cmd(
                "build",
                Some(&["-v", "--signtool-args", &signtool_args]),
                None,
                Some(&project_path),
            );
            let assertion = cmd.assert().failure();
            let output = assertion.get_output();
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);

            assert!(
                stderr.lines().any(
                    |line| line.contains("Package task params:") && line.contains("<redacted>")
                ),
                "expected redacted password in PackageTask::new debug log; stderr:\n{stderr}"
            );
            assert!(
                stderr
                    .lines()
                    .any(|line| line.contains("Running: signtool") && line.contains("<redacted>")),
                "expected redacted password in CommandExec::run debug log; stderr:\n{stderr}"
            );
            assert!(
                stderr
                    .lines()
                    .any(|line| line.contains("Error signing") && line.contains("<redacted>")),
                "expected redacted password in signtool failure error; stderr:\n{stderr}"
            );
            assert!(
                !stderr.contains(password),
                "password leaked into stderr:\n{stderr}"
            );
            assert!(
                !stdout.contains(password),
                "password leaked into stdout:\n{stdout}"
            );
        });
    }

    fn setup_wdk_tool_path() {
        wdk_build::cargo_make::setup_path().expect("failed to set up WDK tool paths");
    }

    fn assert_message_occurs_once(output: &str, expected_message: &str) {
        let occurrence_count = output.matches(expected_message).count();
        assert_eq!(
            occurrence_count, 1,
            "expected `{expected_message}` to occur exactly once, but found {occurrence_count} \
             occurrences in output: {output}"
        );
    }

    fn ensure_cert_in_store(store: &str, cn: &str) {
        let output = Command::new("certmgr.exe")
            .args(["-s", store])
            .output()
            .expect("failed to query certificate store");
        assert!(output.status.success(), "certmgr query failed for {store}");

        if !String::from_utf8_lossy(&output.stdout).contains(cn) {
            let subject = format!("CN={cn}");
            let out = Command::new("makecert")
                .args([
                    "-r",
                    "-pe",
                    "-a",
                    "SHA256",
                    "-eku",
                    "1.3.6.1.5.5.7.3.3",
                    "-ss",
                    store,
                    "-n",
                    &subject,
                ])
                .output()
                .expect("failed to run makecert");
            assert!(
                out.status.success(),
                "makecert failed for {store}/{cn}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
    }

    fn authenticode_signer_subject(path: &Path) -> Option<String> {
        // Escape single quotes for the PowerShell single-quoted string literal
        // so paths containing `'` don't break the generated `-Command`
        // script.
        let literal_path = path.display().to_string().replace('\'', "''");
        let script = format!(
            "$s = Get-AuthenticodeSignature -LiteralPath '{literal_path}'; if \
             ($s.SignerCertificate) {{ Write-Output $s.SignerCertificate.Subject }}",
        );
        let out = Command::new("powershell")
            // Clear PSModulePath so Windows PowerShell uses its default module path.
            // When the test runner is launched from PowerShell 7 (pwsh), the child
            // Windows PowerShell inherits pwsh's PSModulePath and fails to load
            // `Microsoft.PowerShell.Security` (which provides Get-AuthenticodeSignature).
            .env_remove("PSModulePath")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .output()
            .expect("failed to run Get-AuthenticodeSignature");
        assert!(
            out.status.success(),
            "Get-AuthenticodeSignature failed for {} (exit {:?}): {}",
            path.display(),
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        );
        let subject = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if subject.is_empty() {
            None
        } else {
            Some(subject)
        }
    }
}

#[test]
fn kmdf_driver_with_custom_inf2cat_args_builds_successfully() {
    let driver = "kmdf-driver";
    let host_os_ids = match env::consts::ARCH {
        "x86_64" => "10_x64,10_CO_X64",
        "aarch64" => "Server10_arm64,10_CO_ARM64",
        other => panic!("Unsupported host architecture '{other}'. Expected 'x86_64' or 'aarch64'."),
    };
    let inf2cat_args = format!("/os:{host_os_ids} /uselocaltime /verbose /pageHashes");
    clean_build_and_verify_project(
        "kmdf",
        driver,
        None,
        None,
        None,
        None,
        None,
        None,
        Some(&["--inf2cat-args", inf2cat_args.as_str()]),
    );
}

/// Functional tests for the `--stampinf-args` passthrough.
mod stampinf_args {
    use super::*;

    #[test]
    fn kmdf_driver_with_custom_date_and_version_builds_successfully() {
        let driver = "kmdf-driver";
        clean_build_and_verify_project(
            "kmdf",
            driver,
            None,
            Some("01/01/2026,4.3.2.1"),
            None,
            None,
            None,
            None,
            Some(&["--stampinf-args", "-d 01/01/2026 /v 4.3.2.1"]),
        );
    }

    #[test]
    fn custom_version_wins_over_stampinf_version_env_var() {
        let driver = "kmdf-driver";
        let env = [(STAMPINF_VERSION_ENV_VAR, Some("9.9.9.9".to_string()))];
        clean_build_and_verify_project(
            "kmdf",
            driver,
            None,
            Some("4.3.2.1"),
            None,
            None,
            Some(&env),
            None,
            Some(&["--stampinf-args", "/v 4.3.2.1"]),
        );
    }
}

#[test]
fn kmdf_driver_with_custom_infverif_args_builds_successfully() {
    let stderr = clean_build_and_verify_project(
        "kmdf",
        "kmdf-driver",
        None,
        None,
        None,
        None,
        None,
        None,
        Some(&["--infverif-args", "-info /stampinf", "-v"]),
    );
    assert!(
        stderr.contains("\"-info\", \"/stampinf\""),
        "expected `--infverif-args` to be forwarded to `infverif`; stderr:\n{stderr}"
    );
}

#[allow(clippy::too_many_arguments)]
fn clean_build_and_verify_project(
    driver_type: &str,
    driver_name: &str,
    project_path: Option<&str>,
    driver_version: Option<&str>,
    input_target_arch: Option<&str>,
    profile: Option<&str>,
    env_overrides: Option<&[(&str, Option<String>)]>,
    target_arch_for_verification: Option<&str>,
    additional_build_args: Option<&[&str]>,
) -> String {
    let project_path =
        project_path.map_or_else(|| format!("tests/{driver_name}"), ToString::to_string);
    let mutex_name = project_path.clone();
    with_mutex(&mutex_name, || {
        run_clean_cmd(&project_path);
        assert_target_dir_does_not_exist(&project_path);

        let mut args: Vec<&str> = Vec::new();
        if let Some(target_arch) = input_target_arch {
            args.push("--target-arch");
            args.push(target_arch);
        }
        if let Some(profile) = profile {
            args.push("--profile");
            args.push(profile);
        }
        if let Some(additional_args) = additional_build_args {
            args.extend_from_slice(additional_args);
        }
        let cmd_args = if args.is_empty() {
            None
        } else {
            Some(args.as_slice())
        };
        let stderr = run_build_cmd(&project_path, cmd_args, env_overrides);

        assert!(stderr.contains(&format!("Packaging driver {driver_name}")));
        assert!(stderr.contains(&format!("Finished packaging driver {driver_name}")));

        let driver_binary_extension = match driver_type {
            "kmdf" | "wdm" => "sys",
            "umdf" => "dll",
            _ => panic!("Unsupported driver type: {driver_type}"),
        };

        let target_triple = target_arch_for_verification.and_then(to_target_triple);

        verify_driver_package_files(
            &project_path,
            driver_name,
            driver_binary_extension,
            driver_version,
            target_triple,
            profile,
        );

        run_clean_cmd(&project_path);
        assert_target_dir_does_not_exist(&project_path);
        assert_package_dir_does_not_exist(
            &project_path,
            driver_name,
            target_triple,
            profile.unwrap_or("debug"),
        );
        stderr
    })
}

fn to_target_triple(target_arch: &str) -> Option<&'static str> {
    match target_arch.to_ascii_lowercase().as_str() {
        "x64" | "amd64" => Some(X86_64_TARGET_TRIPLE_NAME),
        "arm64" | "aarch64" => Some(AARCH64_TARGET_TRIPLE_NAME),
        _ => None,
    }
}

fn run_clean_cmd(path: &str) {
    let mut cmd = create_cargo_wdk_cmd("clean", None, None, Some(path));
    cmd.assert().success();
}

fn assert_target_dir_does_not_exist(project_path: &str) {
    let target_dir = Path::new(project_path).join("target");
    assert!(
        !target_dir.exists(),
        "Expected target directory to not exist after clean: {}",
        target_dir.display()
    );
}

fn assert_package_dir_does_not_exist(
    project_path: &str,
    driver_name: &str,
    target_triple: Option<&str>,
    profile: &str,
) {
    let driver_name = driver_name.replace('-', "_");
    let target_folder_path = target_triple.map_or_else(
        || format!("{project_path}/target/{profile}"),
        |triple| format!("{project_path}/target/{triple}/{profile}"),
    );
    let package_dir = PathBuf::from(&target_folder_path).join(format!("{driver_name}_package"));
    assert!(
        !package_dir.exists(),
        "Expected package directory to not exist after clean: {}",
        package_dir.display()
    );
}

fn run_build_cmd(
    working_dir: &str,
    args: Option<&[&str]>,
    env_vars: Option<&[(&str, Option<String>)]>,
) -> String {
    // assert command output
    let mut cmd = create_cargo_wdk_cmd("build", args, env_vars, Some(working_dir));
    let cmd_assertion = cmd.assert().success();
    let output = cmd_assertion.get_output();

    String::from_utf8_lossy(&output.stderr).to_string()
}

fn verify_driver_package_files(
    driver_or_workspace_path: &str,
    driver_name: &str,
    driver_binary_extension: &str,
    driver_version: Option<&str>,
    target_triple: Option<&str>,
    profile: Option<&str>,
) {
    let driver_name = driver_name.replace('-', "_");
    let profile = profile.unwrap_or("debug");
    let target_folder_path = target_triple.map_or_else(
        || format!("{driver_or_workspace_path}/target/{profile}"),
        |target_triple| format!("{driver_or_workspace_path}/target/{target_triple}/{profile}"),
    );
    let package_path = PathBuf::from(&target_folder_path)
        .join(format!("{driver_name}_package"))
        .to_string_lossy()
        .to_string();

    // Verify files exist in package folder
    assert_dir_exists(&package_path);

    for ext in ["cat", "inf", "pdb", driver_binary_extension] {
        assert_file_exists(&format!("{package_path}/{driver_name}.{ext}"));
    }

    assert_file_exists(&format!("{package_path}/WDRLocalTestCert.cer"));

    // Verify hashes of files copied from debug to package folder
    assert_file_hash(
        &format!("{package_path}/{driver_name}.pdb"),
        &format!("{target_folder_path}/{driver_name}.pdb"),
    );

    assert_driver_ver(&package_path, &driver_name, driver_version);
}

fn assert_dir_exists(path: &str) {
    let path = PathBuf::from(path);
    assert!(path.exists(), "Expected {} to exist", path.display());
    assert!(
        path.is_dir(),
        "Expected {} to be a directory",
        path.display()
    );
}

fn assert_file_exists(path: &str) {
    let path = PathBuf::from(path);
    assert!(path.exists(), "Expected {} to exist", path.display());
    assert!(path.is_file(), "Expected {} to be a file", path.display());
}

fn assert_file_hash(path1: &str, path2: &str) {
    assert_file_exists(path1);
    assert_file_exists(path2);

    assert_eq!(
        digest_file(PathBuf::from(path1)),
        digest_file(PathBuf::from(path2)),
        "Hash mismatch between {path1} and {path2}"
    );
}

fn assert_driver_ver(package_path: &str, driver_name: &str, driver_version: Option<&str>) {
    let file_content = read_inf_file(package_path, driver_name);

    // Example: DriverVer = 09/13/2023,1.0.0.0
    let (driver_date, driver_version) = match driver_version {
        Some(val) if val.contains(',') => {
            let (d, v) = val.split_once(',').unwrap();
            let d = (!d.is_empty()).then_some(d);
            let v = (!v.is_empty()).then_some(v);
            (d, v)
        }
        _ => (None, driver_version),
    };

    let driver_date_regex = driver_date.map_or_else(|| r"\d+/\d+/\d+".to_string(), regex::escape);
    let driver_version_regex =
        driver_version.map_or_else(|| r"\d+\.\d+\.\d+\.\d+".to_string(), regex::escape);
    let re = regex::Regex::new(&format!(
        r"^DriverVer\s+=\s+{driver_date_regex},{driver_version_regex}$"
    ))
    .unwrap();

    let line = file_content
        .lines()
        .find(|line| line.starts_with("DriverVer"))
        .expect("DriverVer line not found in inf file");
    assert!(re.captures(line).is_some());
}

fn read_inf_file(package_path: &str, driver_name: &str) -> String {
    let file_content =
        fs::read(format!("{package_path}/{driver_name}.inf")).expect("Unable to read inf file");
    if file_content.starts_with(&[0xFF, 0xFE]) {
        // Handle UTF-16 LE (BOM 0xFF 0xFE).
        let file_content = file_content
            .chunks(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect::<Vec<u16>>();
        String::from_utf16_lossy(&file_content)
    } else {
        // Otherwise, treat the content as UTF-8; our test setups do not include
        // UTF16-BE encoded .inx files.
        String::from_utf8_lossy(&file_content).to_string()
    }
}

fn digest_file<P: AsRef<Path>>(path: P) -> String {
    let file_contents = fs::read(&path)
        .unwrap_or_else(|e| panic!("Failed to read file at {}: {}", path.as_ref().display(), e));

    Sha256::digest(&file_contents)
        .into_iter()
        .fold(String::from("0x"), |mut hex_digest, byte| {
            write!(&mut hex_digest, "{byte:02x}").expect("writing to a String should succeed");
            hex_digest
        })
}

/// Returns the `WDKContentRoot` path derived from the Nuget WDK package, if the
/// Nuget WDK and Full Version Number env vars are present.
///
/// Behavior:
/// - If `NugetPackagesRoot` and `FullVersionNumber` are set, returns
///   `Some(path)`.
/// - Otherwise, returns `None` so tests do not override (or remove)
///   `WDKContentRoot` in non-Nuget environments.
///
/// # Panics:
/// - If the Nuget env vars are set but the expected WDK package folder cannot
///   be found.
fn nuget_wdk_content_root_path(target_arch: &str) -> Option<String> {
    let Ok(nuget_packages_root) = std::env::var(NUGET_PACKAGES_ROOT_ENV_VAR) else {
        return None;
    };
    let Ok(full_version_number) = std::env::var(FULL_VERSION_NUMBER_ENV_VAR) else {
        return None;
    };

    // NuGet WDK package folder names use `x64` (lowercase and not `amd64`) and
    // `ARM64` (uppercase) whereas `cargo-wdk` CLI uses `amd64` / `arm64`
    // (case-insensitive), so we normalize here in order to locate the right
    // package folder during tests.
    let target_arch_lower = target_arch.to_ascii_lowercase();
    let nuget_arch = match target_arch_lower.as_str() {
        "amd64" | "x64" | "x86_64" => "x64",
        "arm64" | "aarch64" => "ARM64",
        other => other,
    };

    let expected_wdk_package_dir_name =
        format!("Microsoft.Windows.WDK.{nuget_arch}.{full_version_number}");

    let wdk_package_dir = fs::read_dir(Path::new(&nuget_packages_root))
        .unwrap_or_else(|err| {
            panic!("Failed to read Nuget package root '{nuget_packages_root}': {err}")
        })
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| {
            path.is_dir()
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name == expected_wdk_package_dir_name)
        })
        .unwrap_or_else(|| {
            panic!(
                "Unable to locate WDK package for target architecture {target_arch} (NuGet arch: \
                 {nuget_arch}) under '{nuget_packages_root}'"
            )
        });

    let wdk_content_root_path = wdk_package_dir.join("c");
    assert!(
        wdk_content_root_path.is_dir(),
        "Expected WDK content root '{}' to exist",
        wdk_content_root_path.display()
    );
    Some(wdk_content_root_path.to_string_lossy().into_owned())
}

fn nuget_multi_arch_wdk_content_root() -> Option<TempDir> {
    let x64_root = PathBuf::from(nuget_wdk_content_root_path("x64")?);
    let arm64_root = PathBuf::from(nuget_wdk_content_root_path("ARM64")?);
    let full_version_number = env::var(FULL_VERSION_NUMBER_ENV_VAR).ok()?;
    let (sdk_version, _qfe) = full_version_number
        .rsplit_once('.')
        .expect("FullVersionNumber has 4 parts");
    let sdk_version = format!("{sdk_version}.0");

    let root = TempDir::new().expect("failed to create combined WDK content root");

    let mut junctions = vec![(root.path().join("Include"), x64_root.join("Include"))];
    for (package_root, arch) in [(&x64_root, "x64"), (&arm64_root, "ARM64")] {
        for lib_dir in [
            Path::new(&sdk_version).join("km").join(arch),
            Path::new("wdf").join("kmdf").join(arch),
        ] {
            junctions.push((
                root.path().join("Lib").join(&lib_dir),
                package_root.join("Lib").join(&lib_dir),
            ));
        }
    }

    for (link, target) in junctions {
        fs::create_dir_all(link.parent().expect("link has a parent"))
            .expect("failed to create combined WDK content root directory");
        let output = Command::new("cmd")
            .arg("/C")
            .arg("mklink")
            .arg("/J")
            .arg(&link)
            .arg(&target)
            .output()
            .expect("failed to run mklink");
        assert!(
            output.status.success(),
            "mklink /J {} {} failed: {}",
            link.display(),
            target.display(),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Some(root)
}

/// Returns the cross-compilation target architecture for the current host.
///
/// - If host is `x86_64`, we cross-compile to `ARM64`.
/// - If host is `aarch64`, we cross-compile to `AMD64`.
fn cross_compile_target_arch() -> &'static str {
    match env::consts::ARCH {
        "x86_64" => "ARM64",
        "aarch64" => "AMD64",
        other => panic!(
            "Unsupported host architecture '{other}' for cross-compilation tests. Expected \
             'x86_64' or 'aarch64'."
        ),
    }
}
