/*
 * SephOS Track B boot stage: Multiboot2 header, 32-bit protected-mode entry from GRUB,
 * identity-map the first 1 GiB with 2 MiB pages, enable PAE + long mode + SSE, load a 64-bit
 * GDT and jump to kmain(mbi, magic). Interrupts stay disabled at this milestone.
 */
    .set MB2_MAGIC, 0xE85250D6
    .set MB2_ARCH, 0

    .section .multiboot_header, "a"
    .balign 8
mb2_start:
    .long MB2_MAGIC
    .long MB2_ARCH
    .long mb2_end - mb2_start
    .long 0x100000000 - (MB2_MAGIC + MB2_ARCH + (mb2_end - mb2_start))
    .balign 8
    .short 0            /* end tag */
    .short 0
    .long 8
mb2_end:

    .section .boot.text, "ax"
    .code32
    .global _start
_start:
    cli
    mov $stack_top, %esp
    mov %ebx, %edi              /* Multiboot2 information pointer */
    mov %eax, %esi              /* loader magic (0x36d76289) */

    /* long mode supported? (CPUID 0x80000001, EDX bit 29) */
    mov $0x80000000, %eax
    cpuid
    cmp $0x80000001, %eax
    jb no_long_mode
    mov $0x80000001, %eax
    cpuid
    test $(1 << 29), %edx
    jz no_long_mode

    /* page tables: PML4[0] -> PDPT, PDPT[0] -> PD, PD = 512 x 2 MiB identity pages */
    mov $pdpt, %eax
    or $0x3, %eax
    mov %eax, pml4
    mov $pd, %eax
    or $0x3, %eax
    mov %eax, pdpt
    xor %ecx, %ecx
4:  mov %ecx, %eax
    shl $21, %eax
    or $0x83, %eax              /* present | writable | huge */
    mov %eax, pd(,%ecx,8)
    movl $0, pd+4(,%ecx,8)
    inc %ecx
    cmp $512, %ecx
    jne 4b

    mov $pml4, %eax
    mov %eax, %cr3
    mov %cr4, %eax
    or $0x620, %eax             /* PAE | OSFXSR | OSXMMEXCPT */
    mov %eax, %cr4
    mov $0xC0000080, %ecx       /* EFER.LME */
    rdmsr
    or $0x100, %eax
    wrmsr
    mov %cr0, %eax
    and $0xFFFFFFFB, %eax       /* clear EM */
    or $0x80000002, %eax        /* PG | MP */
    mov %eax, %cr0

    lgdt gdt64_ptr
    ljmp $0x08, $long_mode_entry

no_long_mode:
    /* "NO LM" in red on the VGA text screen, then halt */
    movl $0x4F4E4F4E, 0xB8000
    movl $0x4F4C4F20, 0xB8004
    movw $0x4F4D, 0xB8008
5:  hlt
    jmp 5b

    .code64
long_mode_entry:
    mov $0x10, %ax
    mov %ax, %ds
    mov %ax, %es
    mov %ax, %ss
    xor %ax, %ax
    mov %ax, %fs
    mov %ax, %gs
    mov $stack_top, %rsp
    mov %edi, %edi              /* zero-extend arguments */
    mov %esi, %esi
    call kmain
6:  hlt
    jmp 6b

    .section .rodata
    .balign 8
gdt64:
    .quad 0
    .quad 0x00209A0000000000     /* 0x08: 64-bit code */
    .quad 0x0000920000000000     /* 0x10: data */
gdt64_ptr:
    .short gdt64_ptr - gdt64 - 1
    .long gdt64

    .section .bss
    .balign 4096
pml4:   .skip 4096
pdpt:   .skip 4096
pd:     .skip 4096
stack_bottom:
    .skip 65536
stack_top:
