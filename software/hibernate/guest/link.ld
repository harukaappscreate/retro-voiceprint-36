SECTIONS { . = 0x41000000; .text : { *(.text.start) *(.text*) } .rodata : { *(.rodata*) } . = ALIGN(16384); .data : { *(.data*) } _edata = .; . = ALIGN(16384); .bss : { *(.bss*) *(COMMON) } }
