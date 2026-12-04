/* SephOS Track B kernel: loaded by a Multiboot2 loader (GRUB) at 1 MiB, identity-mapped. */
ENTRY(_start)

SECTIONS
{
    . = 1M;
    __kernel_start = .;

    .boot : ALIGN(8)
    {
        KEEP(*(.multiboot_header))
        *(.boot.text)
    }

    .text : ALIGN(4K)
    {
        *(.text .text.*)
    }

    .rodata : ALIGN(4K)
    {
        *(.rodata .rodata.*)
    }

    .data : ALIGN(4K)
    {
        *(.data .data.*)
        *(.got .got.*)
    }

    .bss : ALIGN(4K)
    {
        *(.bss .bss.*)
        *(COMMON)
    }

    __kernel_end = ALIGN(4K);

    /DISCARD/ : { *(.eh_frame*) *(.note*) *(.comment) }
}
