use std::env;
use std::path::{PathBuf, Path};
use std::process::Command;
use std::fs;

fn main() {
    println!("cargo:rerun-if-changed=src/*");
    println!("cargo:rerun-if-changed=build.rs");

    setup_environment();
    compile_python_extensions();
    build_rust_dependencies();
    generate_code();
    custom_setup_tasks();
    validate_setup();
}

/// Set up required environment variables
fn setup_environment() {
    let python_path = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("python");
    env::set_var("PYTHONPATH", python_path.display().to_string());
    println!("cargo:warning=Python path set to {:?}", python_path);

    let kernel_path = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("src/kernel");
    env::set_var("KERNEL_PATH", kernel_path.display().to_string());
    println!("cargo:warning=Kernel path set to {:?}", kernel_path);
}

/// Compile Python extensions
fn compile_python_extensions() {
    let python_path = env::var("PYTHONPATH").unwrap();
    let setup_path = Path::new(&python_path).join("setup.py");
    if setup_path.exists() {
        println!("cargo:warning=Compiling Python extensions...");
        let status = Command::new("python")
            .args(&[setup_path.to_str().unwrap(), "build_ext", "--inplace"])
            .current_dir(python_path)
            .status()
            .expect("Failed to compile Python extensions");

        if !status.success() {
            panic!("Python extension compilation failed.");
        }
    } else {
        println!("cargo:warning=No setup.py found, skipping Python compilation.");
    }
}

/// Build/check Rust dependencies
fn build_rust_dependencies() {
    println!("cargo:warning=Building/checking Rust dependencies...");
    let status = Command::new("cargo")
        .args(&["check"])
        .status()
        .expect("Failed to check Rust dependencies");

    if !status.success() {
        panic!("Rust dependency check failed.");
    }
}

/// Generate code or configurations
fn generate_code() {
    println!("cargo:warning=Generating necessary code...");
    fs::read_dir(Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("scripts")).ok()
        .and_then(|entries| entries.filter_map(Result::ok).find(|e| e.path().extension().map(|ext| ext == "sh").unwrap_or(false))
            .map(|entry| run_script(entry.path())))
        .or_else(|| {
            println!("cargo:warning=No code generation scripts found.");
            None
        });
}

fn run_script(script_path: PathBuf) {
    println!("cargo:warning=Running script {:?}", script_path);
    let status = Command::new("bash")
        .arg(script_path)
        .status()
        .expect("Script execution failed");

    if !status.success() {
        panic!("Script execution failed.");
    }
}

/// Custom setup tasks for the project
fn custom_setup_tasks() {
    println!("cargo:warning=Setting up custom project tasks...");
    // Add any project-specific logic here
}

/// Validate the setup
fn validate_setup() {
    println!("cargo:warning=Validating the setup...");
    assert!(env::var("PYTHONPATH").is_ok(), "PYTHONPATH environment variable is not set.");
    assert!(env::var("KERNEL_PATH").is_ok(), "KERNEL_PATH environment variable is not set.");
    check_tool_versions();
    check_service_connectivity();
}

fn check_tool_versions() {
    // Example: Validate Rust toolchain version
    println!("cargo:warning=Validating Rust toolchain version...");
    let output = Command::new("rustc")
        .args(&["--version"])
        .output()
        .expect("Failed to fetch Rust version.");

    if !output.status.success() || !String::from_utf8_lossy(&output.stdout).starts_with("rustc 1.") {
        panic!("Incompatible Rust version.");
    }
}

/// Checks the connectivity to crucial services, e.g., database or external APIs
fn check_service_connectivity() {
    // Example: Check database connectivity
    println!("cargo:warning=Checking database connectivity...");
    let status = Command::new("curl")
        .args(&["http://localhost:5432"]) // Assuming PostgreSQL default port
        .status()
        .expect("Failed to check database connectivity");

    if !status.success() {
        panic!("Database connectivity check failed.");
    }
}
