# SephOS - AI-driven Operating System

![SephOS](https://github.com/HermiTech-LLC/Seph-OS/blob/main/media/SephOS.PNG)

SephOS is an advanced, AI-driven operating system meticulously designed to harness the strengths of both Python and Rust, offering a dual-layer architecture that prioritizes efficiency and robust system-level operations. The system features a Python-based OS kernel wrapper that simulates kernel functionalities and interfaces dynamically with a Rust-based interaction layer. This interaction layer efficiently manages low-level operations and hardware interfacing, making SephOS ideal for environments like the ZedBoard equipped with the Xilinx Zynq-7000 SoC, which demands tight integration between FPGA and CPU functionalities.

## Features

- **AI-Driven Core**: Incorporates advanced AI algorithms to optimize system operations and decision-making.
- **Python OS Kernel Wrapper**: Provides a flexible and scriptable interface to simulate kernel functionalities.
- **Rust Interaction Layer**: Ensures efficient and safe system interactions, bridging the high-level Python scripts with low-level hardware operations.
- **Extensible Architecture**: Designed for scalability and ready for enhancements, including direct FPGA integrations for specialized processing tasks.
- **Comprehensive Logging and Error Handling**: Facilitates debugging and ensures reliable operations through detailed logs and proactive error management.

## Getting Started

### Prerequisites

- **Rust**: Latest stable version.
- **Python**: Version 3.6 or higher.
- **Cargo**: Included with Rust installation.
- **ZedBoard with Xilinx Zynq-7000 SoC**.

### Installation

1. **Clone the Repository**:
   ```bash
   git clone https://github.com/LoQiseaking69/SephOS.git
   cd SephOS
   ```

2. **Set Up the Python Environment**:
   - Recommend using a virtual environment.
   - Install required Python packages using `pip install -r requirements.txt` (ensure this file is complete).

3. **Compile the Rust Project**:
   - Navigate to the Rust directory.
   - Execute `cargo build --release` to compile the modules.

### Configuration

- **Environment Variables**:
  - `SEPHOS_PATH`: Set to the directory containing `SephOS.py`.
  - `KERNEL_LOG_PATH`: Optional, specifies the path for kernel operation logs.

### Custom Bootloader Setup for ZedBoard

- **U-Boot Configuration**: Follow the detailed instructions provided in `/docs/uboot_setup.md` to compile and configure U-Boot specifically for ZedBoard.

## Contributing

We encourage contributions! Please refer to `CONTRIBUTING.md` for detailed instructions on how to contribute, report issues, and submit pull requests.

## Versioning

SephOS adheres to [Semantic Versioning (SemVer)](http://semver.org/). For a list of available versions, see the [tags on this repository](https://example.com/sephos/tags).
