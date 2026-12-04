# SephOS: Advanced AI-Driven Operating System

![SephOS](https://github.com/HermiTech-LLC/Seph-OS/blob/main/SephOS.PNG)

SephOS redefines the landscape of operating systems by integrating the robust and secure capabilities of Rust with the flexibility and dynamism of Python. This hybrid operating system is designed to optimize complex operations in environments that benefit from the accelerated processing power of FPGAs, such as the ZedBoard equipped with the Xilinx Zynq-7000 SoC.

## Core Features

- **AI-Driven Core**: Leverages advanced AI algorithms to enhance operational efficiency and decision-making, ensuring optimal system performance.
- **Dual-Layer Architecture**: Combines a Python-based OS kernel wrapper for high-level operations with a Rust-based interaction layer for secure, low-level hardware interfacing.
- **FPGA Integration**: Facilitates direct FPGA integrations through automated Python scripts, enhancing the system’s ability to handle performance-critical tasks.
- **Comprehensive Error Handling and Logging**: Utilizes detailed logging and robust error management strategies to maintain system reliability and simplify troubleshooting.
- **Extensible and Scalable**: Designed to be highly modular, allowing for easy enhancements and scalability to meet evolving technological demands.

## Installation

### Prerequisites

Ensure you have the latest stable versions of the following:
- **Rust**
- **Python** (version 3.6 or higher)
- **Cargo** (typically included with Rust)

> [!IMPORTANT]  
> This project is currently in a very early development/experimental stage. There are a lot of unimplemented/broken features at the moment. Contributions are welcome to help out with the progress!

### Setup

1. **Clone the Repository**:
   ```bash
   git clone https://github.com/LoQiseaking69/SephOS.git
   cd SephOS
   ```

2. **Set Up the Python Environment**:
   - It's recommended to use a virtual environment.
   - Install required Python packages:
     ```bash
     pip install -r requirements.txt
     ```

3. **Compile the Rust Components**:
   - Navigate to the Rust project directory.
   - Compile the components:
     ```bash
     cargo build --release
     ```

### Configuration

- **Environment Variables**:
  - `SEPHOS_PATH`: Set to the directory where `SephOS.py` is located.
  - `KERNEL_LOG_PATH`: Specify a path for kernel operation logs (optional).

### Custom FPGA Configuration for ZedBoard

- **U-Boot Configuration**: Detailed instructions are available in `/docs/uboot_setup.md` to customize U-Boot for the ZedBoard.

## Contributing

Contributions to SephOS are welcome! Please refer to `CONTRIBUTING.md` for guidelines on how to contribute effectively, report issues, and submit pull requests.

## Versioning

SephOS follows [Semantic Versioning (SemVer)](http://semver.org/). Visit our [tags section](https://example.com/sephos/tags) for a list of available versions.

## Tulpa integration branch

- [TULPA_INTEGRATION.md](TULPA_INTEGRATION.md): how SephOS runs the Tulpa 3.6 toolchain under policy
- [ENGINEERING_REPORT.md](ENGINEERING_REPORT.md): audit, decisions, commands and QEMU/VirtualBox results
- [evidence/](evidence/): serial logs and screenshots from the verification runs
