# SephOS -AI-driven operating system
____________________________________________________________________
![img](https://github.com/LoQiseaking69/SephOS/blob/main/SephOS.PNG)
____________________________________________________________________
SephOS is designed with a focus on robust and efficient system-level operations. It features a Python-based OS kernel wrapper and a Rust-based interaction layer, leveraging the strengths of both languages to deliver a unique operating system experience.

SephOS is designed with a focus on robust and efficient system-level operations, leveraging the strengths of Python and Rust to deliver a unique operating system experience. This includes support for ZedBoard with the Xilinx Zynq-7000 SoC, facilitating FPGA and CPU integrated functionalities.

## Features
- **AI-Driven Core**: Utilizes advanced AI algorithms for system operations.
- **Python OS Kernel Wrapper**: Simulates OS kernel functionalities.
- **Rust Interaction Layer**: Interfaces with the Python wrapper efficiently.
- **Extensible Architecture**: Ready for scalability and integration with FPGA.
- **Rich Logging and Error Handling**: For reliable operation and ease of debugging.

## Getting Started
### Prerequisites
- Rust (latest stable version)
- Python (version 3.6 or higher)
- Cargo (included with Rust installation)
- ZedBoard with Xilinx Zynq-7000 SoC

### Installation
1. **Clone the Repository**
   ```bash
   git clone https://github.com/LoQiseaking69/SephOS.git
   cd SephOS
   ```
2. **Set Up the Python Environment**
   - Use a virtual environment.
   - Install required Python packages.
3. **Compile the Rust Project**
   - Navigate to the Rust project directory.
   - Run `cargo build --release`.

### Configuration
- Set `SEPHOS_PATH` to the location of `SephOS.py`.
- Optional: Set `KERNEL_LOG_PATH` to specify the log file location.

### Custom Bootloader Setup for ZedBoard
- **U-Boot Configuration**: Compile and configure U-Boot for ZedBoard.


## Contributing
Contributions are welcome! Check our contributing guidelines for more details.

## Versioning
We use [SemVer](http://semver.org/). For versions available, see the [tags on this repository](https://example.com/sephos/tags).
