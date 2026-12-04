//! SephOS Track B — freestanding x86-64 kernel, early-init milestone.
//!
//! Booted by GRUB (Multiboot2). The boot stage (boot.S) enters long mode with the first 1 GiB
//! identity-mapped; `kmain` then brings up the COM1 serial console and the VGA text console,
//! validates the Multiboot2 handoff, walks the firmware memory map, self-tests a physical frame
//! allocator and prints `SEPHOS-TRACKB-BOOT-OK`. Interrupts, scheduling and drivers are later
//! milestones (docs/ROADMAP.md). The host-side reference backends in src/rust/Kernel define the
//! behaviour those milestones must match.

#![no_std]
#![no_main]

use core::arch::{asm, global_asm};
use core::fmt::{self, Write};

global_asm!(include_str!("boot.S"), options(att_syntax));

pub const BOOT_OK: &str = "SEPHOS-TRACKB-BOOT-OK";
const MB2_LOADER_MAGIC: u64 = 0x36d7_6289;

// ------------------------------------------------------------------ port I/O + serial

unsafe fn outb(port: u16, v: u8) {
    asm!("out dx, al", in("dx") port, in("al") v, options(nomem, nostack, preserves_flags));
}

unsafe fn inb(port: u16) -> u8 {
    let v: u8;
    asm!("in al, dx", out("al") v, in("dx") port, options(nomem, nostack, preserves_flags));
    v
}

const COM1: u16 = 0x3F8;

struct Serial;

impl Serial {
    fn init() -> bool {
        unsafe {
            outb(COM1 + 1, 0x00); // interrupts off
            outb(COM1 + 3, 0x80); // DLAB
            outb(COM1, 0x01); // 115200 baud
            outb(COM1 + 1, 0x00);
            outb(COM1 + 3, 0x03); // 8N1
            outb(COM1 + 2, 0xC7); // FIFO
            outb(COM1 + 4, 0x0B);
            // loopback self-test
            outb(COM1 + 4, 0x1E);
            outb(COM1, 0xAE);
            let ok = inb(COM1) == 0xAE;
            outb(COM1 + 4, 0x0F);
            ok
        }
    }

    fn put(b: u8) {
        unsafe {
            let mut spins = 0u32;
            while inb(COM1 + 5) & 0x20 == 0 && spins < 100_000 {
                spins += 1;
            }
            outb(COM1, b);
        }
    }
}

// ------------------------------------------------------------------ VGA text console

struct Vga {
    row: usize,
    col: usize,
}

static mut VGA: Vga = Vga { row: 0, col: 0 };
const VGA_BUF: *mut u16 = 0xB8000 as *mut u16;
const COLS: usize = 80;
const ROWS: usize = 25;

impl Vga {
    fn clear(&mut self) {
        for i in 0..COLS * ROWS {
            unsafe { VGA_BUF.add(i).write_volatile(0x0F20) };
        }
        self.row = 0;
        self.col = 0;
    }

    fn put(&mut self, b: u8) {
        if b == b'\n' {
            self.col = 0;
            self.row += 1;
        } else {
            if self.col >= COLS {
                self.col = 0;
                self.row += 1;
            }
            if self.row >= ROWS {
                self.scroll();
            }
            unsafe { VGA_BUF.add(self.row * COLS + self.col).write_volatile(0x0A00 | b as u16) };
            self.col += 1;
        }
        if self.row >= ROWS {
            self.scroll();
        }
    }

    fn scroll(&mut self) {
        for i in 0..COLS * (ROWS - 1) {
            unsafe { VGA_BUF.add(i).write_volatile(VGA_BUF.add(i + COLS).read_volatile()) };
        }
        for i in COLS * (ROWS - 1)..COLS * ROWS {
            unsafe { VGA_BUF.add(i).write_volatile(0x0F20) };
        }
        self.row = ROWS - 1;
    }
}

struct Console;

impl Write for Console {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for &b in s.as_bytes() {
            if b == b'\n' {
                Serial::put(b'\r');
            }
            Serial::put(b);
            unsafe { (*core::ptr::addr_of_mut!(VGA)).put(b) };
        }
        Ok(())
    }
}

macro_rules! kprintln {
    ($($arg:tt)*) => {{ let _ = writeln!(Console, $($arg)*); }};
}

// ------------------------------------------------------------------ Multiboot2

#[derive(Clone, Copy)]
struct Region {
    base: u64,
    len: u64,
}

const MAX_REGIONS: usize = 32;

struct BootInfo {
    loader: &'static str,
    cmdline: &'static str,
    usable: [Region; MAX_REGIONS],
    n_usable: usize,
    total_usable: u64,
    regions_seen: usize,
}

unsafe fn cstr(p: *const u8, max: usize) -> &'static str {
    let mut n = 0;
    while n < max && *p.add(n) != 0 {
        n += 1;
    }
    core::str::from_utf8(core::slice::from_raw_parts(p, n)).unwrap_or("<non-utf8>")
}

unsafe fn parse_mb2(mbi: u64) -> BootInfo {
    let mut info = BootInfo {
        loader: "",
        cmdline: "",
        usable: [Region { base: 0, len: 0 }; MAX_REGIONS],
        n_usable: 0,
        total_usable: 0,
        regions_seen: 0,
    };
    let total = (mbi as *const u32).read() as u64;
    let mut tag = mbi + 8;
    while tag + 8 <= mbi + total {
        let ty = (tag as *const u32).read();
        let size = (tag as *const u32).add(1).read() as u64;
        if ty == 0 || size < 8 {
            break;
        }
        match ty {
            1 => info.cmdline = cstr((tag + 8) as *const u8, size as usize - 8),
            2 => info.loader = cstr((tag + 8) as *const u8, size as usize - 8),
            6 => {
                let entry_size = (tag as *const u32).add(2).read() as u64;
                let mut e = tag + 16;
                while entry_size >= 24 && e + entry_size <= tag + size {
                    let base = (e as *const u64).read_unaligned();
                    let len = (e as *const u64).add(1).read_unaligned();
                    let kind = ((e + 16) as *const u32).read_unaligned();
                    info.regions_seen += 1;
                    if kind == 1 {
                        info.total_usable += len;
                        if info.n_usable < MAX_REGIONS {
                            info.usable[info.n_usable] = Region { base, len };
                            info.n_usable += 1;
                        }
                    }
                    e += entry_size;
                }
            }
            _ => {}
        }
        tag += (size + 7) & !7;
    }
    info
}

// ------------------------------------------------------------------ frame allocator

extern "C" {
    static __kernel_end: u8;
}

const FRAME: u64 = 4096;
const IDENTITY_LIMIT: u64 = 1 << 30;

/// Bump allocator over usable memory above the kernel image and inside the identity map.
struct FrameAllocator<'a> {
    regions: &'a [Region],
    idx: usize,
    next: u64,
    floor: u64,
}

impl<'a> FrameAllocator<'a> {
    fn new(regions: &'a [Region], floor: u64) -> Self {
        Self { regions, idx: 0, next: 0, floor: (floor + FRAME - 1) & !(FRAME - 1) }
    }

    fn alloc(&mut self) -> Option<u64> {
        while self.idx < self.regions.len() {
            let r = self.regions[self.idx];
            let start = ((r.base.max(self.floor)) + FRAME - 1) & !(FRAME - 1);
            let end = (r.base + r.len).min(IDENTITY_LIMIT);
            let cand = self.next.max(start);
            if cand + FRAME <= end {
                self.next = cand + FRAME;
                return Some(cand);
            }
            self.idx += 1;
            self.next = 0;
        }
        None
    }
}

// ------------------------------------------------------------------ entry

#[no_mangle]
pub extern "C" fn kmain(mbi: u64, magic: u64) -> ! {
    unsafe { (*core::ptr::addr_of_mut!(VGA)).clear() };
    // The loopback probe is diagnostic only: VirtualBox's emulated 16550 does not implement
    // loopback mode, yet transmits normally (verified: the host captures this output).
    let loopback = Serial::init();
    kprintln!("SephOS Track B kernel {} (x86-64, long mode)", env!("CARGO_PKG_VERSION"));
    kprintln!(
        "early-init: serial COM1 up (loopback probe {})",
        if loopback { "ok" } else { "unsupported by this UART" }
    );

    if magic != MB2_LOADER_MAGIC {
        kprintln!("early-init: FATAL bad Multiboot2 magic {:#x}", magic);
        halt();
    }
    let info = unsafe { parse_mb2(mbi) };
    kprintln!("early-init: loader '{}' cmdline '{}'", info.loader, info.cmdline);
    kprintln!(
        "early-init: memory map {} regions, {} usable, {} MiB usable",
        info.regions_seen,
        info.n_usable,
        info.total_usable >> 20
    );
    if info.n_usable == 0 {
        kprintln!("early-init: FATAL no usable memory reported");
        halt();
    }

    let kend = core::ptr::addr_of!(__kernel_end) as u64;
    let mut fa = FrameAllocator::new(&info.usable[..info.n_usable], kend.max(0x20_0000));
    let mut last = 0;
    let mut ok = true;
    for _ in 0..64 {
        match fa.alloc() {
            Some(f) => {
                ok &= f % FRAME == 0 && f > last && f >= kend;
                // write/read-back through the identity map
                unsafe {
                    let p = f as *mut u64;
                    p.write_volatile(0x5E9_0505_DEAD_BEEF ^ f);
                    ok &= p.read_volatile() == 0x5E9_0505_DEAD_BEEF ^ f;
                }
                last = f;
            }
            None => ok = false,
        }
    }
    kprintln!("early-init: frame allocator self-test {} (kernel end {:#x})", if ok { "ok" } else { "FAILED" }, kend);

    if ok {
        kprintln!("{}", BOOT_OK);
    } else {
        kprintln!("SEPHOS-TRACKB-BOOT-FAILED");
    }
    halt();
}

fn halt() -> ! {
    loop {
        unsafe { asm!("cli; hlt", options(nomem, nostack)) };
    }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    kprintln!("KERNEL PANIC: {}", info);
    halt();
}

// The hosted fallback target does not provide the memory intrinsics the bare-metal target's
// compiler_builtins exports; supply them with string instructions (cannot recurse).
#[cfg(target_os = "linux")]
mod mem {
    use core::arch::asm;

    #[no_mangle]
    pub unsafe extern "C" fn memcpy(d: *mut u8, s: *const u8, n: usize) -> *mut u8 {
        asm!("rep movsb", inout("rcx") n => _, inout("rdi") d => _, inout("rsi") s => _, options(nostack, preserves_flags));
        d
    }

    #[no_mangle]
    pub unsafe extern "C" fn memmove(d: *mut u8, s: *const u8, n: usize) -> *mut u8 {
        if (d as usize) <= (s as usize) || (d as usize) >= (s as usize) + n {
            return memcpy(d, s, n);
        }
        asm!("std", "rep movsb", "cld",
             inout("rcx") n => _, inout("rdi") d.add(n - 1) => _, inout("rsi") s.add(n - 1) => _, options(nostack));
        d
    }

    #[no_mangle]
    pub unsafe extern "C" fn memset(d: *mut u8, c: i32, n: usize) -> *mut u8 {
        asm!("rep stosb", inout("rcx") n => _, inout("rdi") d => _, in("al") c as u8, options(nostack, preserves_flags));
        d
    }

    #[no_mangle]
    pub unsafe extern "C" fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32 {
        let mut i = 0;
        while i < n {
            let (x, y) = (core::ptr::read_volatile(a.add(i)), core::ptr::read_volatile(b.add(i)));
            if x != y {
                return x as i32 - y as i32;
            }
            i += 1;
        }
        0
    }

    /// Referenced by the hosted target's precompiled `core`; never called with panic=abort.
    #[no_mangle]
    pub extern "C" fn rust_eh_personality() {}

    #[no_mangle]
    pub unsafe extern "C" fn bcmp(a: *const u8, b: *const u8, n: usize) -> i32 {
        memcmp(a, b, n)
    }
}
