use std::env;
use std::path::PathBuf;
use std::process::Command;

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
    println!("cargo:warning=Compiling Python extensions...");
    let status = Command::new("python")
        .args(&["setup.py", "build_ext", "--inplace"])
        .current_dir(env::var("PYTHONPATH").unwrap())
        .status()
        .expect("Failed to compile Python extensions");

    if !status.success() {
        panic!("Python extension compilation failed.");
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
    // Implement your code generation logic here, possibly including protobuf or other generators
}

/// Custom setup tasks for the project
fn custom_setup_tasks() {
    println!("cargo:warning=Setting up custom project tasks...");
    // Placeholder for any specific setup tasks, such as configuring databases or other services
}

/// Validate the setup
fn validate_setup() {
    println!("cargo:warning=Validating the setup...");
    // Check if essential environment variables and paths are set
    if env::var("PYTHONPATH").is_err() {
        panic!("Required PYTHONPATH environment variable is not set.");
    }
    if env::var("KERNEL_PATH").is_err() {
        panic!("Required KERNEL_PATH environment variable is not set.");
    }
    // Additional validations can be added here to ensure that all components are ready
}
